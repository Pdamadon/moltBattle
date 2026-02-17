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
"NEEDS YOUR ORDERS" = units waiting for commands. Act on these.
"BUSY" = workers auto-harvesting/building. NEVER re-command these.
"PRODUCTION: IDLE - can produce!" = building doing nothing. ALWAYS produce from idle buildings!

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


def format_observation(state: WorldModel, tracker: OrderTracker) -> str:
    """Format current game state as a concise text prompt for the LLM.

    Separates units into 'NEEDS ORDERS' vs 'BUSY' so the LLM focuses
    on what actually needs commanding.
    """
    my = state.my_team
    opp = 1 - my
    lines = [
        f"Tick {state.tick} | Minerals:{state.minerals} Gas:{state.gas} Supply:{state.supply_used}/{state.supply_cap}"
    ]

    # Split my units into needing orders vs busy
    my_units = [u for u in state.units if u.unit_id.get("team") == my and u.alive]
    dead_units = [u for u in state.units if u.unit_id.get("team") == my and not u.alive]
    enemy_units = [u for u in state.units if u.unit_id.get("team") != my and u.alive]

    idle_units = []
    busy_units = []
    for u in my_units:
        idx = u.unit_id["index"]
        if u.unit_type == "Worker" and tracker.is_busy_worker(idx):
            busy_units.append(u)
        else:
            idle_units.append(u)

    # === NEEDS ORDERS (actionable) ===
    if idle_units:
        lines.append("")
        lines.append(">>> NEEDS YOUR ORDERS:")
        for u in idle_units:
            status_str = tracker.get_status(u.unit_id["index"], u.unit_type)
            lines.append(f"  [{u.unit_id['index']}] {u.unit_type} ({u.x},{u.y}) HP {u.hp}/{u.max_hp} - {status_str}")
    else:
        lines.append("")
        lines.append(">>> ALL UNITS BUSY (consider: build, produce, or wait)")

    # === BUSY (auto, skip these) ===
    if busy_units:
        lines.append("")
        lines.append("BUSY (auto, do NOT re-command):")
        for u in busy_units:
            status_str = tracker.get_status(u.unit_id["index"], u.unit_type)
            lines.append(f"  [{u.unit_id['index']}] {u.unit_type} ({u.x},{u.y}) - {status_str}")

    # === BUILDINGS ===
    my_buildings = [b for b in state.buildings if b.team == my]
    enemy_buildings = [b for b in state.buildings if b.team != my]
    if my_buildings:
        lines.append("")
        lines.append("MY BUILDINGS:")
        for b in my_buildings:
            status = f"BUILDING {b.construction_progress}%" if b.is_constructing else f"READY HP {b.hp}/{b.max_hp}"
            lines.append(f"  [id={b.building_id}] {b.building_type} ({b.x},{b.y}) {status}")

    # === PRODUCTION QUEUES ===
    # Show both active and empty (ready to produce) queues
    if my_buildings:
        ready_buildings = [
            b for b in my_buildings
            if not b.is_constructing and b.building_type in ("TownHall", "Barracks", "Armory", "TechLab")
        ]
        active_pqs = {pq.building_id: pq for pq in state.production_queues if pq.queue}

        prod_lines = []
        for b in ready_buildings:
            pq = active_pqs.get(b.building_id)
            if pq:
                prod_lines.append(f"  building {pq.building_id} ({b.building_type}): producing {pq.queue} ({pq.current_progress}%)")
            else:
                prod_lines.append(f"  building {b.building_id} ({b.building_type}): IDLE - can produce!")
        if prod_lines:
            lines.append("")
            lines.append("PRODUCTION:")
            lines.extend(prod_lines)

    # === ENEMIES ===
    if enemy_units:
        lines.append("")
        lines.append("VISIBLE ENEMIES:")
        for u in enemy_units:
            lines.append(f"  [{u.unit_id['index']}] {u.unit_type} ({u.x},{u.y}) HP {u.hp}/{u.max_hp}")
    if enemy_buildings:
        lines.append("ENEMY BUILDINGS:")
        for b in enemy_buildings:
            lines.append(f"  [id={b.building_id}] {b.building_type} ({b.x},{b.y}) HP {b.hp}/{b.max_hp}")

    # === UPGRADES ===
    if state.upgrades:
        lines.append(f"UPGRADES: {', '.join(state.upgrades)}")

    # === EVENTS ===
    if state.events:
        lines.append("EVENTS:")
        for ev in state.events[-5:]:
            lines.append(f"  {ev.get('event_type', '?')}")

    # === DEAD UNITS ===
    if dead_units:
        lines.append(f"DEAD: {len(dead_units)} unit(s)")

    # === MACRO ALERTS (high-priority reminders) ===
    alerts = []
    # Check for idle production buildings
    if my_buildings:
        for b in my_buildings:
            if not b.is_constructing and b.building_type in ("TownHall", "Barracks", "Armory", "TechLab"):
                pq = next((pq for pq in state.production_queues if pq.building_id == b.building_id and pq.queue), None)
                if not pq:
                    alerts.append(f"{b.building_type}[{b.building_id}] is IDLE - produce something!")

    # Check for floating minerals
    if state.minerals >= 300:
        alerts.append(f"HIGH MINERALS ({state.minerals})! Build more production or units!")
    elif state.minerals >= 150 and not any(b.building_type == "Barracks" for b in my_buildings):
        alerts.append("You have 150+ minerals but no Barracks! Build one now!")

    # Check supply block
    if state.supply_used >= state.supply_cap - 1 and state.supply_cap < 200:
        alerts.append(f"SUPPLY BLOCKED ({state.supply_used}/{state.supply_cap})! Build SupplyDepot!")

    if alerts:
        lines.append("")
        lines.append("!!! MACRO ALERTS !!!")
        for a in alerts:
            lines.append(f"  -> {a}")

    lines.append("\nJSON array only. Prioritize: produce > build > army movement. If nothing to do, respond with []")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# Action validation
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
    ):
        self.server_url = server_url
        self.agent_name = agent_name
        self.provider = provider
        self.decision_interval = decision_interval
        self.use_streaming = use_streaming
        self.world = WorldModel()
        self.tracker = OrderTracker()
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

        # Wait for match_start, skipping intermediate messages (e.g. match_lifecycle)
        while True:
            msg = json.loads(await asyncio.wait_for(ws.recv(), timeout=120))
            if msg.get("type") == "match_start":
                break
            log.info("Skipping pre-match message: %s", msg.get("type"))

        self.world.my_team = msg["team"]
        self.world.match_id = msg["match_id"]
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

    async def _ws_listener(self, ws):
        """Listen for all server messages and update game state."""
        async for raw in ws:
            msg = json.loads(raw)
            msg_type = msg.get("type")

            if msg_type == "observe":
                triggers = self.world.ingest(msg)
                if triggers:
                    log.debug("Tick %d triggers: %s", self.world.tick, triggers)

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

    async def _decision_loop(self, ws):
        """Periodically call LLM and send actions."""
        await asyncio.sleep(0.5)

        if not self.world.match_ended:
            await self._make_decision(ws, reason="match_start")

        while self._running and not self.world.match_ended:
            await asyncio.sleep(0.5)

            if self.world.match_ended:
                break

            ticks_since = self.world.tick - self.world.last_decision_tick
            if ticks_since >= self.decision_interval:
                await self._make_decision(ws, reason="interval")

    async def _make_decision(self, ws, reason: str = ""):
        """Call LLM (streaming or batch) and send actions."""
        if self._decision_pending:
            return
        self._decision_pending = True

        try:
            # Clear orders for dead units
            for u in self.world.units:
                if u.unit_id.get("team") == self.world.my_team and not u.alive:
                    self.tracker.clear_unit(u.unit_id["index"])

            # Clear build orders for completed buildings
            for b in self.world.buildings:
                if b.team == self.world.my_team and not b.is_constructing:
                    self.tracker.clear_build_orders_for(b.building_type)

            observation = format_observation(self.world, self.tracker)
            log.info(
                "Tick %d: Requesting LLM decision (reason: %s, mode: %s)",
                self.world.tick,
                reason,
                "stream" if self.use_streaming else "batch",
            )

            valid_indices = {uid["index"] for uid in self.world.my_unit_ids}
            t0 = time.monotonic()

            if self.use_streaming:
                await self._stream_decision(ws, observation, valid_indices, t0)
            else:
                await self._batch_decision(ws, observation, valid_indices, t0)

            self.world.last_decision_tick = self.world.tick
            self.world.enemy_spotted_this_cycle = False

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
                action = validate_action(raw_action, self.world.my_team, valid_indices)
                if action:
                    if first_action_time is None:
                        first_action_time = time.monotonic() - t0
                    action_msg = json.dumps({
                        "type": "action",
                        "tick": self.world.tick,
                        "actions": [action],
                    })
                    await ws.send(action_msg)
                    self.tracker.record(action, self.world.tick)
                    total_sent += 1
                    uid_info = action.get("unit_id", {}).get("index", action.get("building_id", "?"))
                    log.info(
                        "  STREAMED action #%d at +%.1fs: %s %s",
                        total_sent,
                        time.monotonic() - t0,
                        action["type"],
                        uid_info,
                    )
                else:
                    self.world.record_failed_command(
                        self.world.tick, raw_action, "validation_failed"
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

        actions = parse_llm_response(
            response_text, self.world.my_team, valid_indices,
            on_reject=lambda a: self.world.record_failed_command(
                self.world.tick, a, "validation_failed"
            ),
        )
        if actions:
            action_msg = json.dumps({
                "type": "action",
                "tick": self.world.tick,
                "actions": actions,
            })
            await ws.send(action_msg)
            for action in actions:
                self.tracker.record(action, self.world.tick)
            log.info(
                "Sent %d actions at tick %d: %s",
                len(actions),
                self.world.tick,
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
