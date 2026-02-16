#!/usr/bin/env python3
"""MoltBots LLM Agent - Uses Claude or OpenAI to play MoltBots matches.

Supports streaming: actions are sent to the server as soon as each one
is parsed from the LLM stream, rather than waiting for the full response.
"""

import argparse
import asyncio
import json
import logging
import re
import time
from dataclasses import dataclass, field

import websockets

log = logging.getLogger("moltbots-agent")

# ---------------------------------------------------------------------------
# Game state tracking
# ---------------------------------------------------------------------------

@dataclass
class UnitState:
    unit_id: dict  # {"team": int, "index": int}
    unit_type: str
    x: int
    y: int
    hp: int
    max_hp: int
    alive: bool


@dataclass
class ControlPointState:
    id: int
    x: int
    y: int
    owner: int | None
    capture_progress: list[int]


@dataclass
class GameState:
    tick: int = 0
    my_team: int = 0
    match_id: str = ""
    map_width: int = 64
    map_height: int = 64
    units: list[UnitState] = field(default_factory=list)
    control_points: list[ControlPointState] = field(default_factory=list)
    vp: list[int] = field(default_factory=lambda: [0, 0])
    energy: int = 0
    events: list[dict] = field(default_factory=list)
    my_unit_ids: list[dict] = field(default_factory=list)
    match_ended: bool = False
    winner: int | None = None
    win_reason: str = ""
    # Track significant changes for decision triggers
    last_decision_tick: int = 0
    prev_alive_count: int = 5
    prev_cp_owners: list[int | None] = field(default_factory=lambda: [None, None, None])
    enemy_spotted_this_cycle: bool = False

    def update_from_observe(self, msg: dict) -> list[str]:
        """Update state from an Observe message. Returns list of trigger reasons."""
        triggers = []
        self.tick = msg["tick"]

        self.units = [
            UnitState(
                unit_id=u["unit_id"],
                unit_type=u["unit_type"],
                x=u["x"],
                y=u["y"],
                hp=u["hp"],
                max_hp=u["max_hp"],
                alive=u["alive"],
            )
            for u in msg.get("units", [])
        ]

        self.control_points = [
            ControlPointState(
                id=cp["id"],
                x=cp["x"],
                y=cp["y"],
                owner=cp.get("owner"),
                capture_progress=cp.get("capture_progress", [0, 0]),
            )
            for cp in msg.get("control_points", [])
        ]

        self.vp = list(msg.get("vp", [0, 0]))
        self.energy = msg.get("energy", 0)
        self.events = msg.get("events", [])

        my_alive = sum(
            1 for u in self.units
            if u.unit_id in self.my_unit_ids and u.alive
        )
        if my_alive < self.prev_alive_count:
            triggers.append("unit_died")
        self.prev_alive_count = my_alive

        cp_owners = [cp.owner for cp in self.control_points]
        if cp_owners != self.prev_cp_owners:
            triggers.append("cp_changed")
        self.prev_cp_owners = cp_owners

        enemies = [
            u for u in self.units
            if u.unit_id not in self.my_unit_ids and u.alive
        ]
        if enemies and not self.enemy_spotted_this_cycle:
            triggers.append("enemy_spotted")
            self.enemy_spotted_this_cycle = True

        return triggers


# ---------------------------------------------------------------------------
# Streaming JSON action parser
# ---------------------------------------------------------------------------

class StreamingActionParser:
    """Incrementally parses a JSON array of action objects from streamed text.

    Tracks brace/bracket depth to detect complete top-level objects within
    the array, then yields each one as soon as it's complete.
    """

    def __init__(self):
        self._buf = ""
        self._in_array = False
        self._obj_start = -1
        self._depth = 0
        self._in_string = False
        self._escape_next = False
        self._emitted = 0

    def feed(self, chunk: str) -> list[dict]:
        """Feed a text chunk, return list of any newly-complete action dicts."""
        results = []
        self._buf += chunk

        i = len(self._buf) - len(chunk)
        if i < 0:
            i = 0

        while i < len(self._buf):
            c = self._buf[i]

            if self._escape_next:
                self._escape_next = False
                i += 1
                continue

            if c == "\\" and self._in_string:
                self._escape_next = True
                i += 1
                continue

            if c == '"':
                self._in_string = not self._in_string
                i += 1
                continue

            if self._in_string:
                i += 1
                continue

            # Outside of strings
            if c == "[" and not self._in_array:
                self._in_array = True
                i += 1
                continue

            if not self._in_array:
                i += 1
                continue

            if c == "{":
                if self._depth == 0:
                    self._obj_start = i
                self._depth += 1
            elif c == "}":
                self._depth -= 1
                if self._depth == 0 and self._obj_start >= 0:
                    obj_text = self._buf[self._obj_start : i + 1]
                    try:
                        obj = json.loads(obj_text)
                        if isinstance(obj, dict):
                            results.append(obj)
                            self._emitted += 1
                    except json.JSONDecodeError:
                        pass
                    self._obj_start = -1

            i += 1

        return results

    @property
    def count(self) -> int:
        return self._emitted


# ---------------------------------------------------------------------------
# LLM providers (streaming)
# ---------------------------------------------------------------------------

class ClaudeProvider:
    def __init__(self, model: str = "claude-sonnet-4-20250514"):
        import anthropic
        self.client = anthropic.AsyncAnthropic()
        self.model = model

    async def generate(self, system_prompt: str, user_prompt: str) -> str:
        """Non-streaming fallback."""
        import anthropic
        try:
            resp = await self.client.messages.create(
                model=self.model,
                max_tokens=1024,
                system=system_prompt,
                messages=[{"role": "user", "content": user_prompt}],
            )
            return resp.content[0].text
        except anthropic.APIError as e:
            log.error("Claude API error: %s", e)
            return "[]"

    async def stream(self, system_prompt: str, user_prompt: str):
        """Async generator yielding text chunks as they arrive."""
        import anthropic
        try:
            async with self.client.messages.stream(
                model=self.model,
                max_tokens=1024,
                system=system_prompt,
                messages=[{"role": "user", "content": user_prompt}],
            ) as stream:
                async for text in stream.text_stream:
                    yield text
        except anthropic.APIError as e:
            log.error("Claude streaming API error: %s", e)


class OpenAIProvider:
    def __init__(self, model: str = "gpt-4o"):
        import openai
        self.client = openai.AsyncOpenAI()
        self.model = model

    async def generate(self, system_prompt: str, user_prompt: str) -> str:
        """Non-streaming fallback."""
        import openai
        try:
            resp = await self.client.chat.completions.create(
                model=self.model,
                max_tokens=1024,
                messages=[
                    {"role": "system", "content": system_prompt},
                    {"role": "user", "content": user_prompt},
                ],
            )
            return resp.choices[0].message.content or "[]"
        except openai.APIError as e:
            log.error("OpenAI API error: %s", e)
            return "[]"

    async def stream(self, system_prompt: str, user_prompt: str):
        """Async generator yielding text chunks as they arrive."""
        import openai
        try:
            stream = await self.client.chat.completions.create(
                model=self.model,
                max_tokens=1024,
                stream=True,
                messages=[
                    {"role": "system", "content": system_prompt},
                    {"role": "user", "content": user_prompt},
                ],
            )
            async for chunk in stream:
                delta = chunk.choices[0].delta if chunk.choices else None
                if delta and delta.content:
                    yield delta.content
        except openai.APIError as e:
            log.error("OpenAI streaming API error: %s", e)


# ---------------------------------------------------------------------------
# Prompt building
# ---------------------------------------------------------------------------

def build_system_prompt(team: int, units: list[dict]) -> str:
    unit_list = "\n".join(
        f"  - Unit {u['unit_id']['index']} ({u['unit_type']}): starts at ({u['x']}, {u['y']})"
        for u in units
    )
    return f"""You are an AI commander playing MoltBots, a real-time strategy game.

GAME RULES:
- 64x64 grid map, 5v5 units, 10 ticks/second
- Win: reach 500 VP first, or have more VP after 7200 ticks (12 min)
- VP: earned by owning control points (more CPs = faster VP gain)
- 3 Control Points: A (16,32), B (32,32), C (48,32) - center of map
- Teams start on opposite sides: Team 0 on left (~x=5), Team 1 on right (~x=59)

YOUR TEAM: {team}
YOUR UNITS:
{unit_list}

UNIT TYPES:
- Tank: 200 HP, slow (0.3/tick), 25 dmg, range 3, vision 5, respawn 5s
- Skirmisher: 100 HP, medium (0.6/tick), 15 dmg, range 5, vision 6, respawn 4s
- Disruptor: 120 HP, slow-medium (0.4/tick), 35 dmg, range 4, vision 4, respawn 6s
- Scout: 80 HP, fast (0.8/tick), 10 dmg, range 3, vision 8, respawn 3s

ACTIONS (respond with a JSON array):
- Move: {{"type": "move", "unit_id": {{"team": {team}, "index": IDX}}, "target_x": X, "target_y": Y}}
- Attack: {{"type": "attack", "unit_id": {{"team": {team}, "index": IDX}}, "target_id": {{"team": T, "index": I}}}}
- Hold: {{"type": "hold", "unit_id": {{"team": {team}, "index": IDX}}}}

FOG OF WAR: You only see enemy units within your units' vision radius.
ENERGY: Starts at 50, gained from resource nodes. Used for tactical abilities (future).

STRATEGY TIPS:
- CONTROL POINTS ARE EVERYTHING. Move units to capture them immediately.
- B (center, 32,32) is the most valuable - contest it early.
- Spread units: send some to A or C while contesting B.
- Scouts are great for vision and fast capping, but fragile.
- Tanks should lead engagements, Skirmishers kite from range.
- Disruptors deal high burst damage - focus fire with them.
- Dead units respawn at starting positions after a few seconds.
- If you own all 3 CPs, VP accumulates very quickly.

RESPOND WITH ONLY a JSON array of actions. No explanation text.
Example: [{{"type": "move", "unit_id": {{"team": {team}, "index": 0}}, "target_x": 32, "target_y": 32}}]"""


def format_observation(state: GameState) -> str:
    """Format current game state as a concise text prompt for the LLM."""
    lines = [f"Tick {state.tick} | VP: You={state.vp[state.my_team]} Opp={state.vp[1 - state.my_team]} | Energy: {state.energy}"]

    my_units = [u for u in state.units if u.unit_id in state.my_unit_ids]
    enemy_units = [u for u in state.units if u.unit_id not in state.my_unit_ids and u.alive]

    lines.append("MY UNITS:")
    for u in my_units:
        status = f"HP {u.hp}/{u.max_hp}" if u.alive else "DEAD"
        lines.append(f"  [{u.unit_id['index']}] {u.unit_type} ({u.x},{u.y}) {status}")

    if enemy_units:
        lines.append("VISIBLE ENEMIES:")
        for u in enemy_units:
            lines.append(f"  [{u.unit_id['index']}] {u.unit_type} ({u.x},{u.y}) HP {u.hp}/{u.max_hp}")
    else:
        lines.append("NO ENEMIES VISIBLE")

    lines.append("CONTROL POINTS:")
    for cp in state.control_points:
        owner_str = f"Team {cp.owner}" if cp.owner is not None else "Neutral"
        lines.append(f"  CP {cp.id} ({cp.x},{cp.y}): {owner_str}")

    if state.events:
        lines.append("EVENTS:")
        for ev in state.events[-5:]:
            lines.append(f"  {ev.get('event_type', '?')}")

    lines.append("\nIssue commands for your alive units. Respond with JSON array only.")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# Action validation
# ---------------------------------------------------------------------------

def validate_action(action: dict, my_team: int, valid_indices: set[int]) -> dict | None:
    """Validate and sanitize a single action dict. Returns None if invalid."""
    if not isinstance(action, dict):
        return None
    action_type = action.get("type")
    if action_type not in ("move", "attack", "hold", "use_tactic"):
        return None

    uid = action.get("unit_id")
    if not isinstance(uid, dict):
        return None
    uid["team"] = my_team
    idx = uid.get("index")
    if idx is None or idx not in valid_indices:
        return None

    if action_type == "move":
        tx = action.get("target_x")
        ty = action.get("target_y")
        if tx is None or ty is None:
            return None
        action["target_x"] = max(0, min(63, int(tx)))
        action["target_y"] = max(0, min(63, int(ty)))

    if action_type == "attack":
        tid = action.get("target_id")
        if not isinstance(tid, dict) or "team" not in tid or "index" not in tid:
            return None
        if tid["team"] == my_team:
            return None

    return action


def parse_llm_response(text: str, my_team: int, valid_indices: set[int]) -> list[dict]:
    """Parse a complete LLM response into validated actions (non-streaming fallback)."""
    text = text.strip()
    text = re.sub(r"^```(?:json)?\s*", "", text)
    text = re.sub(r"\s*```$", "", text)
    text = text.strip()

    actions = None
    try:
        parsed = json.loads(text)
        if isinstance(parsed, list):
            actions = parsed
    except json.JSONDecodeError:
        pass

    if actions is None:
        match = re.search(r"\[.*\]", text, re.DOTALL)
        if match:
            try:
                actions = json.loads(match.group())
            except json.JSONDecodeError:
                pass

    if not actions or not isinstance(actions, list):
        log.warning("Failed to parse LLM response as action list")
        return []

    validated = []
    for action in actions:
        v = validate_action(action, my_team, valid_indices)
        if v:
            validated.append(v)
    return validated


# ---------------------------------------------------------------------------
# Agent
# ---------------------------------------------------------------------------

class MoltBotsAgent:
    def __init__(
        self,
        server_url: str,
        agent_name: str,
        provider,
        decision_interval: int = 50,
        use_streaming: bool = True,
    ):
        self.server_url = server_url
        self.agent_name = agent_name
        self.provider = provider
        self.decision_interval = decision_interval
        self.use_streaming = use_streaming
        self.state = GameState()
        self.system_prompt = ""
        self.agent_id = ""
        self._ws = None
        self._decision_pending = False
        self._running = True

    async def run(self):
        """Main entry point - connect, handshake, run game loop."""
        log.info("Connecting to %s as %s", self.server_url, self.agent_name)
        async with websockets.connect(self.server_url) as ws:
            self._ws = ws
            await self._handshake(ws)
            listener_task = asyncio.create_task(self._ws_listener(ws))
            decision_task = asyncio.create_task(self._decision_loop(ws))
            done, pending = await asyncio.wait(
                [listener_task, decision_task],
                return_when=asyncio.FIRST_COMPLETED,
            )
            for task in pending:
                task.cancel()
            for task in done:
                if task.exception():
                    raise task.exception()

    async def _handshake(self, ws):
        """Register, queue, and wait for MatchStart."""
        await ws.send(json.dumps({
            "type": "register",
            "agent_name": self.agent_name,
            "version": "1.0",
        }))

        msg = json.loads(await asyncio.wait_for(ws.recv(), timeout=30))
        if msg.get("type") != "registered":
            raise RuntimeError(f"Expected 'registered', got: {msg}")
        self.agent_id = msg["agent_id"]
        log.info("Registered as %s (id: %s)", self.agent_name, self.agent_id)

        await ws.send(json.dumps({"type": "queue"}))
        msg = json.loads(await asyncio.wait_for(ws.recv(), timeout=30))
        if msg.get("type") != "queued":
            raise RuntimeError(f"Expected 'queued', got: {msg}")
        log.info("Queued at position %s, waiting for match...", msg.get("position"))

        msg = json.loads(await asyncio.wait_for(ws.recv(), timeout=120))
        if msg.get("type") != "match_start":
            raise RuntimeError(f"Expected 'match_start', got: {msg}")

        self.state.my_team = msg["team"]
        self.state.match_id = msg["match_id"]
        self.state.map_width = msg["map_width"]
        self.state.map_height = msg["map_height"]
        self.state.my_unit_ids = [u["unit_id"] for u in msg["units"]]
        self.system_prompt = build_system_prompt(msg["team"], msg["units"])

        log.info(
            "Match started! Team %d, %d units, match_id=%s",
            self.state.my_team,
            len(self.state.my_unit_ids),
            self.state.match_id,
        )

    async def _ws_listener(self, ws):
        """Listen for all server messages and update game state."""
        async for raw in ws:
            msg = json.loads(raw)
            msg_type = msg.get("type")

            if msg_type == "observe":
                triggers = self.state.update_from_observe(msg)
                if triggers:
                    log.debug("Tick %d triggers: %s", self.state.tick, triggers)

            elif msg_type == "match_end":
                self.state.match_ended = True
                self.state.winner = msg.get("winner")
                self.state.win_reason = msg.get("reason", "")
                final_vp = msg.get("final_vp", [0, 0])
                result = "WON" if self.state.winner == self.state.my_team else "LOST"
                log.info(
                    "Match ended! %s | Winner: Team %d | Reason: %s | VP: %s",
                    result,
                    self.state.winner,
                    self.state.win_reason,
                    final_vp,
                )
                self._running = False
                return

            elif msg_type == "error":
                log.warning(
                    "Server error: [%s] %s (tick=%s)",
                    msg.get("code"),
                    msg.get("message"),
                    msg.get("tick"),
                )

            elif msg_type == "action_ack":
                log.debug("Action ack for tick %s", msg.get("tick"))

    async def _decision_loop(self, ws):
        """Periodically call LLM and send actions."""
        await asyncio.sleep(0.5)

        if not self.state.match_ended:
            await self._make_decision(ws, reason="match_start")

        while self._running and not self.state.match_ended:
            await asyncio.sleep(0.5)

            if self.state.match_ended:
                break

            ticks_since = self.state.tick - self.state.last_decision_tick
            if ticks_since >= self.decision_interval:
                await self._make_decision(ws, reason="interval")

    async def _make_decision(self, ws, reason: str = ""):
        """Call LLM (streaming or batch) and send actions."""
        if self._decision_pending:
            return
        self._decision_pending = True

        try:
            observation = format_observation(self.state)
            log.info(
                "Tick %d: Requesting LLM decision (reason: %s, mode: %s)",
                self.state.tick,
                reason,
                "stream" if self.use_streaming else "batch",
            )

            valid_indices = {uid["index"] for uid in self.state.my_unit_ids}
            t0 = time.monotonic()

            if self.use_streaming:
                await self._stream_decision(ws, observation, valid_indices, t0)
            else:
                await self._batch_decision(ws, observation, valid_indices, t0)

            self.state.last_decision_tick = self.state.tick
            self.state.enemy_spotted_this_cycle = False

        except Exception:
            log.exception("Error during LLM decision")
        finally:
            self._decision_pending = False

    async def _stream_decision(self, ws, observation: str, valid_indices: set[int], t0: float):
        """Stream LLM response, sending each action as soon as it's parsed."""
        parser = StreamingActionParser()
        total_sent = 0
        first_action_time = None

        async for chunk in self.provider.stream(self.system_prompt, observation):
            new_actions = parser.feed(chunk)
            for raw_action in new_actions:
                action = validate_action(raw_action, self.state.my_team, valid_indices)
                if action:
                    if first_action_time is None:
                        first_action_time = time.monotonic() - t0
                    action_msg = json.dumps({
                        "type": "action",
                        "tick": self.state.tick,
                        "actions": [action],
                    })
                    await ws.send(action_msg)
                    total_sent += 1
                    log.info(
                        "  STREAMED action #%d at +%.1fs: %s unit %s",
                        total_sent,
                        time.monotonic() - t0,
                        action["type"],
                        action["unit_id"]["index"],
                    )

        elapsed = time.monotonic() - t0
        if first_action_time is not None:
            log.info(
                "Stream complete: %d actions in %.1fs (first action at +%.1fs, %.1fs faster)",
                total_sent,
                elapsed,
                first_action_time,
                elapsed - first_action_time,
            )
        else:
            log.warning("Stream complete in %.1fs but no valid actions parsed", elapsed)

    async def _batch_decision(self, ws, observation: str, valid_indices: set[int], t0: float):
        """Non-streaming: wait for full response then send all actions at once."""
        response_text = await self.provider.generate(self.system_prompt, observation)
        elapsed = time.monotonic() - t0
        log.info("LLM responded in %.1fs (%d chars)", elapsed, len(response_text))

        actions = parse_llm_response(response_text, self.state.my_team, valid_indices)
        if actions:
            action_msg = json.dumps({
                "type": "action",
                "tick": self.state.tick,
                "actions": actions,
            })
            await ws.send(action_msg)
            log.info(
                "Sent %d actions at tick %d: %s",
                len(actions),
                self.state.tick,
                [a["type"] for a in actions],
            )
        else:
            log.warning("No valid actions parsed from LLM response")


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------

def main():
    parser = argparse.ArgumentParser(description="MoltBots LLM Agent")
    parser.add_argument(
        "--server",
        default="ws://localhost:3030/ws",
        help="WebSocket server URL (default: ws://localhost:3030/ws)",
    )
    parser.add_argument(
        "--name",
        default="llm_agent",
        help="Agent name for registration (default: llm_agent)",
    )
    parser.add_argument(
        "--provider",
        choices=["claude", "openai"],
        default="claude",
        help="LLM provider (default: claude)",
    )
    parser.add_argument(
        "--model",
        default=None,
        help="Model name (default: claude-sonnet-4-20250514 for claude, gpt-4o for openai)",
    )
    parser.add_argument(
        "--decision-interval",
        type=int,
        default=50,
        help="Min ticks between LLM calls (default: 50 = 5 seconds)",
    )
    parser.add_argument(
        "--no-stream",
        action="store_true",
        help="Disable streaming (wait for full LLM response before sending actions)",
    )
    parser.add_argument(
        "--log-level",
        default="INFO",
        choices=["DEBUG", "INFO", "WARNING", "ERROR"],
        help="Log level (default: INFO)",
    )

    args = parser.parse_args()

    logging.basicConfig(
        level=getattr(logging, args.log_level),
        format="%(asctime)s [%(name)s] %(levelname)s: %(message)s",
        datefmt="%H:%M:%S",
    )

    if args.provider == "claude":
        model = args.model or "claude-sonnet-4-20250514"
        provider = ClaudeProvider(model=model)
        log.info("Using Claude provider with model %s", model)
    else:
        model = args.model or "gpt-4o"
        provider = OpenAIProvider(model=model)
        log.info("Using OpenAI provider with model %s", model)

    agent = MoltBotsAgent(
        server_url=args.server,
        agent_name=args.name,
        provider=provider,
        decision_interval=args.decision_interval,
        use_streaming=not args.no_stream,
    )

    mode = "batch" if args.no_stream else "streaming"
    log.info("Action delivery mode: %s", mode)

    try:
        asyncio.run(agent.run())
    except KeyboardInterrupt:
        log.info("Agent interrupted by user")
    except Exception:
        log.exception("Agent crashed")
        raise


if __name__ == "__main__":
    main()
