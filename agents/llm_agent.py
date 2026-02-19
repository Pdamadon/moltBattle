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
from collections import deque
import websockets

try:
    from agents.world_model import (
        WorldModel, UnitState, BuildingState,
        ControlPointState, ProductionQueueState,
    )
except ImportError:
    from world_model import (
        WorldModel, UnitState, BuildingState,
        ControlPointState, ProductionQueueState,
    )

try:
    from agents.screen import ScreenRenderer
except ImportError:
    from screen import ScreenRenderer

try:
    from agents.action_translator import ActionTranslator, TranslationResult
except ImportError:
    from action_translator import ActionTranslator, TranslationResult

try:
    from agents.decision_logger import DecisionLogger
except ImportError:
    from decision_logger import DecisionLogger

log = logging.getLogger("moltbots-agent")


class OrderTracker:
    """Tracks the last command issued to each unit, so the LLM knows which
    units are busy vs idle and doesn't re-issue redundant commands."""

    def __init__(self):
        # Key: unit index (int), Value: {"type": str, "tick": int, ...details}
        self._orders: dict[int, dict] = {}

    def record(self, action: dict, tick: int):
        """Record an action we sent to the server."""
        uid = action.get("unit_id")
        if not uid:
            return  # building action, not tracked per-unit
        idx = uid.get("index")
        if idx is None:
            return
        self._orders[idx] = {
            "type": action["type"],
            "tick": tick,
            "details": action,
        }

    def get_status(self, unit_index: int, unit_type: str) -> str:
        """Return a human-readable activity status for a unit."""
        order = self._orders.get(unit_index)
        if not order:
            return "IDLE"

        atype = order["type"]
        details = order["details"]

        if atype == "gather":
            rtype = details.get("resource_type", "minerals")
            return f"HARVESTING {rtype} (auto)"
        elif atype == "build":
            btype = details.get("building_type", "?")
            return f"BUILDING {btype}"
        elif atype == "move":
            tx, ty = details.get("target_x", "?"), details.get("target_y", "?")
            return f"MOVING to ({tx},{ty})"
        elif atype == "attack":
            tid = details.get("target_id", {})
            return f"ATTACKING enemy [{tid.get('index', '?')}]"
        elif atype == "attack_building":
            return f"ATTACKING building [{details.get('building_id', '?')}]"
        elif atype == "hold":
            return "HOLDING"
        else:
            return f"{atype.upper()}"

    def is_busy_worker(self, unit_index: int) -> bool:
        """Returns True if this worker has an ongoing auto-task (gather/build)."""
        order = self._orders.get(unit_index)
        if not order:
            return False
        return order["type"] in ("gather", "build")

    def clear_unit(self, unit_index: int):
        """Clear tracking for a unit (e.g. when it dies or building finishes)."""
        self._orders.pop(unit_index, None)

    def clear_build_orders_for(self, building_type: str):
        """Clear build orders when a building of that type finishes construction."""
        to_clear = []
        for idx, order in self._orders.items():
            if order["type"] == "build" and order["details"].get("building_type") == building_type:
                to_clear.append(idx)
        for idx in to_clear:
            self._orders.pop(idx, None)



# ---------------------------------------------------------------------------
# Command Queue
# ---------------------------------------------------------------------------

class CommandQueue:
    """Holds validated actions in LLM-specified priority order.
    Drip-fed to the server one per tick by the queue consumer."""

    def __init__(self):
        self._queue: deque[dict] = deque()
        self._empty_event = asyncio.Event()
        self._empty_event.set()  # starts empty

    def fill(self, actions: list[dict]):
        """Replace queue contents with a new action plan from the LLM."""
        self._queue.clear()
        self._queue.extend(actions)
        if actions:
            self._empty_event.clear()

    def append_one(self, action: dict):
        """Append a single action (used by streaming pipeline)."""
        self._queue.append(action)
        self._empty_event.clear()

    def pop_next(self) -> dict | None:
        """Pop the next action (highest priority = front of queue)."""
        if self._queue:
            action = self._queue.popleft()
            if not self._queue:
                self._empty_event.set()
            return action
        return None

    def flush(self):
        """Discard all queued actions (interrupt scenario)."""
        self._queue.clear()
        self._empty_event.set()

    async def wait_until_empty(self):
        """Block until queue drains."""
        await self._empty_event.wait()

    @property
    def size(self) -> int:
        return len(self._queue)

    @property
    def is_empty(self) -> bool:
        return len(self._queue) == 0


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
                max_tokens=2048,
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
                max_tokens=2048,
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
                max_tokens=2048,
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
                max_tokens=2048,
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
        f"  - Unit {u['unit_id']['index']} ({u['unit_type']}): at ({u['x']}, {u['y']})"
        for u in units
    )
    opp = 1 - team
    # Team-specific base positions
    if team == 0:
        th_pos, minerals_near, gas_pos = "(8,48)", "x=5..6, y=44..50", "(11,46)"
    else:
        th_pos, minerals_near, gas_pos = "(87,48)", "x=89..90, y=44..50", "(84,46)"

    return f"""You are an AI commander playing MoltBots, a real-time strategy game.

MAP: 96x96 grid. Team 0 base left (x~8), Team 1 base right (x~87).
WIN: Destroy ALL enemy buildings to win. If time runs out (tick 12000), team with more buildings+units wins.
ENEMY BASE: Team {opp} TownHall is at approximately ({87 if team == 0 else 8}, 48).
YOUR TEAM: {team} | TownHall at {th_pos} | Minerals near {minerals_near} | Gas geyser at {gas_pos}

YOUR STARTING UNITS:
{unit_list}

=== #1 RULE: MACRO IS KING ===
EVERY decision, check this priority list top-to-bottom:
1. PRODUCE: Is any building IDLE? Produce from it! TownHall->Worker, Barracks->Marine.
   NEVER let a production building sit idle. Unspent minerals = losing.
2. SUPPLY: Is supply nearly full (supply_used >= supply_cap - 2)? Build SupplyDepot.
3. BUILD: Have 150+ minerals and no Barracks? Build one. Have excess minerals? Build more production.
4. SPEND: If minerals > 300, you need MORE production buildings (2nd Barracks, Armory, etc).
5. ARMY: Move combat units toward enemy base ({87 if team == 0 else 8}, 48). Attack enemy buildings!
6. SCOUT: Send one Scout toward enemy base to see their army composition.
7. EXPAND: At 400+ minerals with saturated workers, build 2nd TownHall at natural expansion.

=== OBSERVATION FORMAT ===
The observation shows a structured screen with sections:
- Header: tick number, elapsed time, time since last look
- RESOURCES: current minerals/gas with income rates, supply
- WHAT HAPPENED: events since your last look (gap log)
- YOUR UNITS: grouped by role (Workers/Army) and activity
- YOUR BUILDINGS: with production progress and time remaining
- CAN AFFORD: what you can build/produce right now
- VISIBLE ENEMIES: enemy units and buildings with HP and activity
- ENEMY MEMORY: fog-of-war memories with staleness
- FAILED COMMANDS: any commands that failed last batch

=== ECONOMY ===
Workers auto-continue harvesting after ONE gather command. Only gather IDLE workers.
Gather: {{"type":"gather","unit_id":{{"team":{team},"index":IDX}},"resource_type":"minerals","target_x":X,"target_y":Y}}

=== BUILDINGS (workers build) ===
Build: {{"type":"build","unit_id":{{"team":{team},"index":IDX}},"building_type":"TYPE","position_x":X,"position_y":Y}}
TownHall: 400m, supply+10, produces Workers. SupplyDepot: 100m, supply+10.
Barracks: 150m (needs TownHall), produces Marine/Marauder/Scout.
Armory: 200m+50g (needs Barracks), produces Tank/Firebat.
TechLab: 200m+100g (needs Armory), produces Disruptor/Sniper.
Refinery: 75m (build ON gas geyser at {gas_pos}).
Turret: 100m. Watchtower: 75m.

=== PRODUCTION (from completed buildings) ===
Produce: {{"type":"produce","building_id":BID,"unit_type":"TYPE"}}
Worker: 50m 1sup. Marine: 50m 1sup. Scout: 50m+25g 1sup.
Marauder: 100m+25g 2sup. Firebat: 75m+50g 2sup. Tank: 150m+50g 3sup.
Disruptor: 100m+100g 2sup. Sniper: 75m+75g 2sup.

=== UNIT STATS ===
Marine: 60HP rng5 8dmg. Marauder: 125HP rng5 20dmg slow.
Tank: 200HP rng4 25dmg. Scout: 50HP rng3 6dmg fast vis10.
Firebat: 100HP rng2 15dmg. Disruptor: 100HP rng6 45dmg AoE.
Sniper: 60HP rng9 50dmg. Worker: 40HP rng1 5dmg.

=== OTHER ACTIONS ===
Move: {{"type":"move","unit_id":{{"team":{team},"index":IDX}},"target_x":X,"target_y":Y}}
Attack: {{"type":"attack","unit_id":{{"team":{team},"index":IDX}},"target_id":{{"team":{opp},"index":I}}}}
Hold: {{"type":"hold","unit_id":{{"team":{team},"index":IDX}}}}
Attack bldg: {{"type":"attack_building","unit_id":{{"team":{team},"index":IDX}},"building_id":BID}}
Research: {{"type":"research","building_id":BID,"upgrade_type":"WeaponLv1"}}
Rally: {{"type":"set_rally_point","building_id":BID,"target_x":X,"target_y":Y}}

=== OPENING BUILD ORDER ===
1. Gather all 6 workers to minerals (ONLY time you mass-gather).
2. At 150m: 1 worker builds Barracks near TownHall.
3. At 100m: Build SupplyDepot.
4. Barracks done: Produce Marines nonstop. Also produce Workers from TownHall nonstop.
5. At 75m: Build Refinery on gas geyser ({gas_pos}). Send 2 workers to gather gas.
6. When you have 5+ Marines, send them toward enemy base ({87 if team == 0 else 8}, 48).
7. At 200m+50g: Build Armory for stronger units.
8. Keep spending. If minerals > 300, build a 2nd Barracks. ATTACK enemy buildings to win!

RESPOND WITH ONLY a JSON array of actions. No text."""



# ---------------------------------------------------------------------------
# Legacy -- superseded by ActionTranslator (Phase 23)
# These functions are kept as reference but are NOT called by the agent.
# All action parsing/validation now goes through ActionTranslator.
# ---------------------------------------------------------------------------

UNIT_ACTIONS = {"move", "attack", "hold", "use_tactic", "build", "gather", "attack_building", "use_ability"}
BUILDING_ACTIONS = {"produce", "cancel_build", "cancel_production", "set_rally_point", "research"}
VALID_BUILDING_TYPES = {"TownHall", "Barracks", "Armory", "TechLab", "Refinery", "Turret", "SupplyDepot", "Watchtower"}
VALID_UNIT_TYPES = {"Worker", "Marine", "Marauder", "Tank", "Firebat", "Scout", "Disruptor", "Sniper"}


def validate_action(action: dict, my_team: int, valid_indices: set[int]) -> dict | None:
    """Validate and sanitize a single action dict. Returns None if invalid."""
    if not isinstance(action, dict):
        return None
    action_type = action.get("type")
    if action_type not in UNIT_ACTIONS and action_type not in BUILDING_ACTIONS:
        return None

    # Building-targeted actions (no unit_id needed)
    if action_type in BUILDING_ACTIONS:
        bid = action.get("building_id")
        if bid is None:
            return None
        action["building_id"] = int(bid)

        if action_type == "produce":
            ut = action.get("unit_type")
            if ut not in VALID_UNIT_TYPES:
                return None

        if action_type == "research":
            if not action.get("upgrade_type"):
                return None

        if action_type == "set_rally_point":
            tx = action.get("target_x")
            ty = action.get("target_y")
            if tx is None or ty is None:
                return None
            action["target_x"] = max(0, min(95, int(tx)))
            action["target_y"] = max(0, min(95, int(ty)))

        if action_type == "cancel_production":
            qi = action.get("queue_index")
            if qi is None:
                return None
            action["queue_index"] = int(qi)

        return action

    # Unit-targeted actions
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
        action["target_x"] = max(0, min(95, int(tx)))
        action["target_y"] = max(0, min(95, int(ty)))

    elif action_type == "attack":
        tid = action.get("target_id")
        if not isinstance(tid, dict) or "team" not in tid or "index" not in tid:
            return None
        if tid["team"] == my_team:
            return None

    elif action_type == "attack_building":
        bid = action.get("building_id")
        if bid is None:
            return None
        action["building_id"] = int(bid)

    elif action_type == "build":
        bt = action.get("building_type")
        if bt not in VALID_BUILDING_TYPES:
            return None
        px = action.get("position_x")
        py = action.get("position_y")
        if px is None or py is None:
            return None
        action["position_x"] = max(0, min(95, int(px)))
        action["position_y"] = max(0, min(95, int(py)))

    elif action_type == "gather":
        rt = action.get("resource_type")
        if rt not in ("minerals", "gas"):
            return None
        tx = action.get("target_x")
        ty = action.get("target_y")
        if tx is None or ty is None:
            return None
        action["target_x"] = max(0, min(95, int(tx)))
        action["target_y"] = max(0, min(95, int(ty)))

    elif action_type == "use_ability":
        if not action.get("ability"):
            return None

    return action


def parse_llm_response(text: str, my_team: int, valid_indices: set[int],
                       on_reject=None) -> list[dict]:
    """Parse a complete LLM response into validated actions (non-streaming fallback).

    Args:
        on_reject: Optional callback(action_dict) called for each action that
                   fails validation. Used by the agent to record failed commands.
    """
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
        elif on_reject is not None:
            on_reject(action)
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
        log_dir: str = "./decisions",
    ):
        self.server_url = server_url
        self.agent_name = agent_name
        self.provider = provider
        self.decision_interval = decision_interval
        self.use_streaming = use_streaming
        self.log_dir = log_dir
        self.world = WorldModel()
        self.tracker = OrderTracker()
        self.renderer = ScreenRenderer()
        self.translator = ActionTranslator()
        self.decision_logger = DecisionLogger(agent_name=agent_name)
        self.system_prompt = ""
        self.agent_id = ""
        self._ws = None
        self._running = True
        self.command_queue = CommandQueue()
        self._observation_received = asyncio.Event()
        self._interrupt_event = asyncio.Event()
        self._interrupt_reason: str = ""
        self._interrupt_cooldowns: dict[str, int] = {}  # category -> remaining cooldown ticks

    async def run(self):
        """Main entry point - connect, handshake, run game loop."""
        log.info("Connecting to %s as %s", self.server_url, self.agent_name)
        async with websockets.connect(self.server_url) as ws:
            self._ws = ws
            await self._handshake(ws)
            listener_task = asyncio.create_task(self._ws_listener(ws))
            consumer_task = asyncio.create_task(self._queue_consumer(ws))
            cycle_task = asyncio.create_task(self._call_cycle())
            done, pending = await asyncio.wait(
                [listener_task, consumer_task, cycle_task],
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

        # Wait for match_start, skipping intermediate messages (e.g. match_lifecycle)
        while True:
            msg = json.loads(await asyncio.wait_for(ws.recv(), timeout=120))
            if msg.get("type") == "match_start":
                break
            log.info("Skipping pre-match message: %s", msg.get("type"))

        self.world.my_team = msg["team"]
        self.world.match_id = msg["match_id"]
        self.decision_logger.match_id = self.world.match_id
        self.decision_logger.model_name = getattr(self.provider, 'model', '')
        self.world.map_width = msg["map_width"]
        self.world.map_height = msg["map_height"]
        self.world.my_unit_ids = [u["unit_id"] for u in msg["units"]]
        self.system_prompt = build_system_prompt(msg["team"], msg["units"])

        log.info(
            "Match started! Team %d, %d units, match_id=%s",
            self.world.my_team,
            len(self.world.my_unit_ids),
            self.world.match_id,
        )

    def _should_interrupt(self, triggers: list[str]) -> tuple[bool, str]:
        """Check if current game state warrants an interrupt.

        Decrements all active cooldowns each call.  Returns (True, reason)
        if an interrupt should fire, (False, "") otherwise.  Each category
        has an independent cooldown to prevent infinite emergency loops.
        """
        # Decrement all active cooldowns
        expired = []
        for cat, remaining in self._interrupt_cooldowns.items():
            remaining -= 1
            if remaining <= 0:
                expired.append(cat)
            else:
                self._interrupt_cooldowns[cat] = remaining
        for cat in expired:
            del self._interrupt_cooldowns[cat]

        # 1. Base attacked: building_under_attack event where building is a TownHall
        if "base_attacked" not in self._interrupt_cooldowns:
            for event in self.world.events:
                if event.get("event_type") == "building_under_attack":
                    # Unwrap serde externally-tagged envelope
                    raw_data = event.get("data", {})
                    inner = raw_data.get("BuildingUnderAttack", raw_data)
                    bid = inner.get("building_id") if isinstance(inner, dict) else None
                    # Look up building_type from WorldModel
                    if bid is not None:
                        btype = None
                        for b in self.world.buildings:
                            if b.building_id == bid:
                                btype = b.building_type
                                break
                        if btype == "TownHall":
                            self._interrupt_cooldowns["base_attacked"] = 30
                            return True, "Your TownHall is under attack!"

        # 2. Key unit died: unit_died trigger AND dead unit was not a Worker
        if "unit_lost" not in self._interrupt_cooldowns:
            if "unit_died" in triggers:
                # Check recent gap log for the dead unit's type
                for entry in reversed(list(self.world.gap_log)):
                    if entry.entry_type == "unit_died" and entry.data.get("team") == "mine":
                        key = entry.data.get("key", "")
                        # Look up the unit to get its type
                        unit = self._lookup_dead_unit(key)
                        if unit and unit.unit_type != "worker":
                            self._interrupt_cooldowns["unit_lost"] = 20
                            return True, f"Your {unit.unit_type} was killed!"
                        elif unit is None:
                            # Could not find unit, still interrupt conservatively
                            self._interrupt_cooldowns["unit_lost"] = 20
                            return True, "Your unit was killed!"

        # 3. Building destroyed: gap log has building_destroyed for our team
        if "building_destroyed" not in self._interrupt_cooldowns:
            for entry in self.world.gap_log:
                if entry.entry_type == "building_destroyed":
                    if entry.data.get("team") == self.world.my_team:
                        btype = entry.data.get("building_type", "building")
                        self._interrupt_cooldowns["building_destroyed"] = 30
                        return True, f"Your {btype} was destroyed!"

        return False, ""

    def _lookup_dead_unit(self, key: str):
        """Look up a dead unit by gap-log key 'u:{team}:{index}'."""
        parts = key.split(":")
        if len(parts) != 3 or parts[0] != "u":
            return None
        try:
            team = int(parts[1])
            index = int(parts[2])
        except (ValueError, IndexError):
            return None
        for u in self.world.units:
            if u.unit_id.get("team") == team and u.unit_id.get("index") == index:
                return u
        return None

    def _housekeeping(self):
        """Clear stale order tracking for dead units and completed buildings."""
        for u in self.world.units:
            if u.unit_id.get("team") == self.world.my_team and not u.alive:
                self.tracker.clear_unit(u.unit_id["index"])
        for b in self.world.buildings:
            if b.team == self.world.my_team and not b.is_constructing:
                self.tracker.clear_build_orders_for(b.building_type)

    def _assess_urgency(self) -> str:
        """Assess current game urgency for adaptive cadence.

        Returns one of three urgency levels:
        - "combat": under attack or actively fighting (immediate re-call)
        - "alert": visible enemies or active interrupt cooldowns (short delay)
        - "economy": peaceful, no enemies visible (longer delay)
        """
        # Check for active combat
        under_attack = any(
            entry.entry_type == "event"
            and entry.data.get("event_type") in ("unit_under_attack", "building_under_attack")
            and (self.world.tick - entry.tick) <= 30
            for entry in self.world.gap_log
        )
        our_units_attacking = any(
            u.unit_id.get("team") == self.world.my_team
            and u.alive
            and (u.activity or "").lower() == "attacking"
            for u in self.world.units
        )
        if under_attack or our_units_attacking:
            return "combat"

        # Check for visible enemies or active interrupt cooldowns
        visible_enemies = any(
            u.unit_id.get("team") != self.world.my_team and u.alive
            for u in self.world.units
        )
        has_active_cooldown = any(v > 0 for v in self._interrupt_cooldowns.values())
        if visible_enemies or has_active_cooldown:
            return "alert"

        return "economy"

    async def _adaptive_wait(self) -> bool:
        """Wait after queue drains before re-calling LLM, based on urgency.

        Returns True if interrupted during wait, False otherwise.
        Delays: combat=0s, alert=0.5s, economy=1.5s.
        The wait is interruptible -- breaks immediately if interrupt fires.
        """
        urgency = self._assess_urgency()

        if urgency == "combat":
            # No wait -- re-call immediately
            log.debug("Urgency: combat -- immediate re-call")
            return False
        elif urgency == "alert":
            delay = 0.5  # 500ms = 5 ticks
            log.debug("Urgency: alert -- waiting %.1fs", delay)
        else:
            delay = 1.5  # 1.5s = 15 ticks
            log.debug("Urgency: economy -- waiting %.1fs", delay)

        # Interruptible wait: race sleep against interrupt event
        sleep_task = asyncio.create_task(asyncio.sleep(delay))
        interrupt_task = asyncio.create_task(self._interrupt_event.wait())

        done, pending = await asyncio.wait(
            [sleep_task, interrupt_task],
            return_when=asyncio.FIRST_COMPLETED,
        )
        for task in pending:
            task.cancel()
            try:
                await task
            except asyncio.CancelledError:
                pass

        return interrupt_task in done

    async def _ws_listener(self, ws):
        """Listen for all server messages and update game state."""
        async for raw in ws:
            msg = json.loads(raw)
            msg_type = msg.get("type")

            if msg_type == "observe":
                triggers = self.world.ingest(msg)
                self._observation_received.set()
                if triggers:
                    log.debug("Tick %d triggers: %s", self.world.tick, triggers)

                # Check for interrupt conditions
                should, reason = self._should_interrupt(triggers)
                if should:
                    self._interrupt_reason = reason
                    self._interrupt_event.set()

            elif msg_type == "match_end":
                self.world.match_ended = True
                self.world.winner = msg.get("winner")
                self.world.win_reason = msg.get("reason", "")
                final_vp = msg.get("final_vp", [0, 0])
                result = "WON" if self.world.winner == self.world.my_team else "LOST"
                log.info(
                    "Match ended! %s | Winner: Team %d | Reason: %s | VP: %s",
                    result,
                    self.world.winner,
                    self.world.win_reason,
                    final_vp,
                )

                # Save decision log before shutting down
                try:
                    filepath = self.decision_logger.save(self.log_dir)
                    log.info("Decision log saved: %s", filepath)
                except Exception:
                    log.exception("Failed to save decision log")

                self._running = False
                return

            elif msg_type == "error":
                log.warning(
                    "Server error: [%s] %s (tick=%s)",
                    msg.get("code"),
                    msg.get("message"),
                    msg.get("tick"),
                )
                # Record server error as failed command
                self.world.record_failed_command(
                    msg.get("tick", self.world.tick),
                    {"server_error": msg.get("code")},
                    msg.get("message", "unknown server error"),
                )

            elif msg_type == "action_ack":
                log.debug("Action ack for tick %s", msg.get("tick"))

    async def _queue_consumer(self, ws):
        """Drip-feed queued actions to the server, one per tick."""
        while self._running and not self.world.match_ended:
            await self._observation_received.wait()
            self._observation_received.clear()
            if self.world.match_ended:
                break

            action = self.command_queue.pop_next()
            if action:
                # Pop _decision_id BEFORE json.dumps to prevent metadata leaking to server
                decision_id = action.pop("_decision_id", None)

                msg = json.dumps({
                    "type": "action",
                    "tick": self.world.tick,
                    "actions": [action],
                })
                await ws.send(msg)
                self.tracker.record(action, self.world.tick)

                # Record command traceability
                if decision_id is not None:
                    action_type = action.get("type", "unknown")
                    unit_index = action.get("unit_id", {}).get("index", -1)
                    self.decision_logger.record_command_sent(
                        decision_id=decision_id,
                        action_type=action_type,
                        unit_index=unit_index,
                        tick=self.world.tick,
                    )

                log.debug("Queue sent: %s (remaining: %d)",
                          action.get("type", "?"), self.command_queue.size)
            else:
                # Send empty action to prevent timeout accumulation
                msg = json.dumps({
                    "type": "action",
                    "tick": self.world.tick,
                    "actions": [],
                })
                await ws.send(msg)

    async def _call_cycle(self):
        """Continuous LLM call cycle with interrupt support.

        Races the LLM call against the interrupt event.  On interrupt:
        cancels the in-flight LLM task, flushes the command queue, and
        re-calls the LLM with a focused emergency prompt.
        """
        # Initial sleep to let first observations arrive
        await asyncio.sleep(0.5)

        while self._running and not self.world.match_ended:
            try:
                # Housekeeping (clear dead unit orders, etc.)
                self._housekeeping()

                # Render screen
                observation = self.renderer.render(self.world, self.tracker)
                log.info(
                    "Tick %d: Starting LLM call (queue: %d)",
                    self.world.tick, self.command_queue.size,
                )

                # Clear interrupt event before starting LLM call
                self._interrupt_event.clear()

                t0 = time.monotonic()

                # Begin decision logging (normal path)
                urgency = self._assess_urgency()
                decision_id = self.decision_logger.begin_decision(
                    tick=self.world.tick,
                    is_emergency=False,
                    urgency=urgency,
                    prompt_length=len(observation),
                )

                # Launch LLM call as a task
                if self.use_streaming:
                    llm_task = asyncio.create_task(self._stream_into_queue(observation, t0))
                else:
                    llm_task = asyncio.create_task(self._batch_into_queue(observation, t0))

                # Create a waiter for the interrupt event
                interrupt_waiter = asyncio.create_task(self._interrupt_event.wait())

                # Race: LLM completes vs interrupt fires
                done, pending = await asyncio.wait(
                    [llm_task, interrupt_waiter],
                    return_when=asyncio.FIRST_COMPLETED,
                )

                # Cancel pending tasks
                for task in pending:
                    task.cancel()
                    try:
                        await task
                    except asyncio.CancelledError:
                        pass

                if interrupt_waiter in done:
                    # INTERRUPT PATH: LLM cancelled, flush queue, emergency re-call

                    # End the interrupted decision (cancelled mid-flight)
                    elapsed_interrupted = time.monotonic() - t0
                    self.decision_logger.end_decision(
                        reasoning="",
                        actions_issued=[],
                        actions_failed=[],
                        latency_total=elapsed_interrupted,
                        latency_first_action=None,
                        response_length=0,
                    )

                    log.warning(
                        "INTERRUPT: %s -- cancelling LLM call, flushing queue",
                        self._interrupt_reason,
                    )
                    self.command_queue.flush()

                    # Emergency re-call with focused prompt
                    emergency_screen = self.renderer.render_emergency(
                        self.world, self.tracker, self._interrupt_reason
                    )
                    log.info("Emergency LLM call (prompt ~%d chars)", len(emergency_screen))

                    t0_emergency = time.monotonic()

                    # Begin emergency decision logging
                    emergency_decision_id = self.decision_logger.begin_decision(
                        tick=self.world.tick,
                        is_emergency=True,
                        urgency="combat",
                        prompt_length=len(emergency_screen),
                    )

                    if self.use_streaming:
                        emergency_result = await self._stream_into_queue(emergency_screen, t0_emergency)
                    else:
                        emergency_result = await self._batch_into_queue(emergency_screen, t0_emergency)

                    # End emergency decision logging
                    elapsed_emergency = time.monotonic() - t0_emergency
                    self.decision_logger.end_decision(
                        reasoning=emergency_result.get("reasoning", ""),
                        actions_issued=emergency_result.get("actions_issued", []),
                        actions_failed=emergency_result.get("actions_failed", []),
                        latency_total=elapsed_emergency,
                        latency_first_action=emergency_result.get("first_action_time"),
                        response_length=emergency_result.get("response_length", 0),
                    )

                    self.world.last_decision_tick = self.world.tick
                    self.world.enemy_spotted_this_cycle = False
                    self._interrupt_event.clear()
                else:
                    # NORMAL PATH: LLM completed, update state
                    elapsed = time.monotonic() - t0

                    # Retrieve LLM result dict
                    try:
                        llm_result = llm_task.result()
                    except (asyncio.CancelledError, Exception):
                        llm_result = {}

                    self.decision_logger.end_decision(
                        reasoning=llm_result.get("reasoning", ""),
                        actions_issued=llm_result.get("actions_issued", []),
                        actions_failed=llm_result.get("actions_failed", []),
                        latency_total=elapsed,
                        latency_first_action=llm_result.get("first_action_time"),
                        response_length=llm_result.get("response_length", 0),
                    )

                    self.world.last_decision_tick = self.world.tick
                    self.world.enemy_spotted_this_cycle = False

                # Wait for queue to drain before next cycle
                await self.command_queue.wait_until_empty()

                # Adaptive cadence: wait based on urgency (interruptible)
                interrupted = await self._adaptive_wait()
                if interrupted:
                    # Interrupt fired during wait -- the interrupt handler in the
                    # next loop iteration will handle it
                    continue

            except asyncio.CancelledError:
                raise
            except Exception:
                log.exception("Error in call cycle")
                await asyncio.sleep(1.0)  # back off on error

    async def _stream_into_queue(self, observation: str, t0: float) -> dict:
        """Stream LLM response, validate actions, and queue them for drip-feed.

        Returns a result dict with reasoning, actions_issued, actions_failed,
        first_action_time, and response_length for decision logging.
        """
        parser = StreamingActionParser()
        total_queued = 0
        first_action_time = None
        all_issued: list[dict] = []
        all_failed: list[dict] = []
        total_chars = 0

        async for chunk in self.provider.stream(self.system_prompt, observation):
            total_chars += len(chunk)
            new_actions = parser.feed(chunk)
            for raw_action in new_actions:
                validated, reason = self.translator.validate_single(raw_action, self.world)
                if validated:
                    if first_action_time is None:
                        first_action_time = time.monotonic() - t0
                    validated["_decision_id"] = self.decision_logger.current_decision_id
                    self.command_queue.append_one(validated)
                    all_issued.append(validated)
                    total_queued += 1
                    uid_info = validated.get("unit_id", {}).get("index", validated.get("building_id", "?"))
                    log.info(
                        "  QUEUED action #%d at +%.1fs: %s %s",
                        total_queued,
                        time.monotonic() - t0,
                        validated["type"],
                        uid_info,
                    )
                else:
                    all_failed.append({"action": raw_action, "reason": reason or "validation_failed"})
                    self.world.record_failed_command(
                        self.world.tick, raw_action, reason or "validation_failed"
                    )

        elapsed = time.monotonic() - t0
        if first_action_time is not None:
            log.info(
                "Stream complete: %d actions queued in %.1fs (first at +%.1fs)",
                total_queued,
                elapsed,
                first_action_time,
            )
        else:
            log.warning("Stream complete in %.1fs but no valid actions parsed", elapsed)

        return {
            "reasoning": "",  # Streaming mode doesn't capture reasoning
            "actions_issued": all_issued,
            "actions_failed": all_failed,
            "first_action_time": first_action_time,
            "response_length": total_chars,
        }

    async def _batch_into_queue(self, observation: str, t0: float) -> dict:
        """Non-streaming: wait for full response, validate, and fill queue at once.

        Returns a result dict with reasoning, actions_issued, actions_failed,
        first_action_time, and response_length for decision logging.
        """
        response_text = await self.provider.generate(self.system_prompt, observation)
        elapsed = time.monotonic() - t0
        log.info("LLM responded in %.1fs (%d chars)", elapsed, len(response_text))

        result = self.translator.translate(response_text, self.world)

        # Log reasoning text if present (ACTN-07)
        if result.reasoning:
            log.info("LLM reasoning: %s", result.reasoning[:200])

        # Record failed commands in WorldModel (ACTN-06)
        for cmd, reason in result.failed:
            self.world.record_failed_command(self.world.tick, cmd, reason)

        if result.actions:
            current_did = self.decision_logger.current_decision_id
            for act in result.actions:
                act["_decision_id"] = current_did
            self.command_queue.fill(result.actions)
            log.info(
                "Queued %d actions at tick %d: %s",
                len(result.actions),
                self.world.tick,
                [a["type"] for a in result.actions],
            )
        else:
            log.warning("No valid actions parsed from LLM response")

        return {
            "reasoning": result.reasoning or "",
            "actions_issued": result.actions,
            "actions_failed": [{"action": cmd, "reason": reason} for cmd, reason in result.failed],
            "first_action_time": None,  # Batch mode has no incremental timing
            "response_length": len(response_text),
        }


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
    parser.add_argument(
        "--log-dir",
        default="./decisions",
        help="Directory for decision log JSONL files (default: ./decisions)",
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
        log_dir=args.log_dir,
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
