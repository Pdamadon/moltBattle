"""WorldModel -- stateful game engine that ingests server Observe messages.

This is Layer 1 of the three-layer LLM game client architecture:
  Layer 1: WorldModel (state tracking)  <-- this file
  Layer 2: Screen Renderer (LLM-readable output)  -- Phase 22
  Layer 3: Action Translator (command expansion)  -- Phase 23

The WorldModel replaces the old GameState class. It stores the full game
state including Phase 19 enrichments (activity, activity_target, can_afford,
ticks_remaining, resource_nodes), fog-of-war memory, gap log, income rate
calculation, and failed command tracking.
"""

from __future__ import annotations

from collections import deque
from dataclasses import dataclass, field


# ---------------------------------------------------------------------------
# Enriched data types
# ---------------------------------------------------------------------------

@dataclass
class UnitState:
    """Unit snapshot with Phase 19 enrichments (activity, activity_target)."""
    unit_id: dict  # {"team": int, "index": int}
    unit_type: str
    x: int
    y: int
    hp: int
    max_hp: int
    alive: bool
    activity: str = ""
    activity_target: dict | None = None


@dataclass
class BuildingState:
    """Building snapshot -- unchanged from original but defined here to own types."""
    building_id: int
    building_type: str
    x: int
    y: int
    hp: int
    max_hp: int
    team: int
    is_constructing: bool
    construction_progress: int  # 0-100


@dataclass
class ControlPointState:
    """Control point snapshot."""
    id: int
    x: int
    y: int
    owner: int | None
    capture_progress: list[int]


@dataclass
class ProductionQueueState:
    """Production queue with Phase 19 enrichment (ticks_remaining)."""
    building_id: int
    queue: list[str]
    current_progress: int  # 0-100
    ticks_remaining: int | None = None


@dataclass
class ResourceNodeState:
    """Resource node snapshot -- new type for Phase 19 resource_nodes field."""
    id: int
    x: int
    y: int
    active: bool
    respawn_ticks_remaining: int
    channeling_team: int | None


@dataclass
class FogEntry:
    """Remembers an enemy entity that left vision."""
    entity_type: str        # "unit" or "building"
    data: dict              # Last-seen snapshot as dict (unit_type, x, y, hp, max_hp, etc.)
    last_seen_tick: int     # Tick when entity was last visible


@dataclass
class ResourceSnapshot:
    """A single resource reading for income rate calculation."""
    tick: int
    minerals: int
    gas: int


@dataclass
class GapEntry:
    """A single change tracked in the gap log between LLM calls."""
    tick: int
    entry_type: str  # "event", "unit_spawned", "unit_died", "unit_fogged", "unit_returned",
                     # "building_started", "building_completed", "building_destroyed",
                     # "cp_changed", "command_failed"
    data: dict       # Type-specific data (unit_id, building_id, event details, etc.)


@dataclass
class FailedCommand:
    """A command that failed validation or server rejection."""
    tick: int
    command: dict
    reason: str


# ---------------------------------------------------------------------------
# WorldModel
# ---------------------------------------------------------------------------

class WorldModel:
    """Stateful game engine that ingests every Observe message and maintains
    full local game state.

    Replaces the old GameState class. The ingest() method processes an Observe
    message and returns a list of trigger strings (unit_died, cp_changed,
    enemy_spotted) with identical behavior to the old update_from_observe().

    Features:
    - Fog-of-war memory (WMOD-02): object permanence for entities leaving vision
    - Income rate calculation (WMOD-03): minerals/sec, gas/sec from sliding window
    - Gap log (WMOD-04): tracks state transitions between LLM calls
    - Failed command history (WMOD-06): records validation failures and server errors
    """

    def __init__(self):
        # Match metadata
        self.tick: int = 0
        self.my_team: int = 0
        self.match_id: str = ""
        self.map_width: int = 96
        self.map_height: int = 96

        # Current state (updated every ingest)
        self.units: list[UnitState] = []
        self.control_points: list[ControlPointState] = []
        self.buildings: list[BuildingState] = []
        self.production_queues: list[ProductionQueueState] = []
        self.resource_nodes: list[ResourceNodeState] = []
        self.upgrades: list[str] = []
        self.vp: list[int] = [0, 0]
        self.minerals: int = 100
        self.gas: int = 0
        self.supply_used: int = 6
        self.supply_cap: int = 10
        self.energy: int = 0
        self.events: list[dict] = []
        self.can_afford: list[str] = []

        # Unit tracking
        self.my_unit_ids: list[dict] = []

        # Match lifecycle
        self.match_ended: bool = False
        self.winner: int | None = None
        self.win_reason: str = ""

        # Fog-of-war memory (WMOD-02)
        self.fog_memory: dict[str, FogEntry] = {}  # key: "u:{team}:{index}" or "b:{building_id}"
        # Track previous visible enemies for diff
        self._prev_visible_enemy_units: set[str] = set()     # keys of enemy units seen last tick
        self._prev_visible_enemy_buildings: set[str] = set()  # keys of enemy buildings seen last tick
        # Track last-known alive status to detect deaths at fog boundary
        self._prev_enemy_unit_alive: dict[str, bool] = {}    # key -> alive status from last tick
        # Store previous enemy data snapshots for fog entry creation
        self._prev_enemy_unit_data: dict[str, dict] = {}     # key -> snapshot dict from last tick
        self._prev_enemy_building_data: dict[str, dict] = {} # key -> snapshot dict from last tick

        # Income rate tracking (WMOD-03)
        self._resource_history: deque[ResourceSnapshot] = deque(maxlen=50)  # ~5 seconds of ticks
        self.minerals_per_sec: float = 0.0
        self.gas_per_sec: float = 0.0

        # Gap log (WMOD-04) - accumulates between LLM calls
        self.gap_log: deque[GapEntry] = deque(maxlen=200)
        # Previous state for diffing (gap log generation)
        self._prev_my_unit_keys: set[str] = set()         # "u:{team}:{index}" for my alive units
        self._prev_enemy_unit_keys: set[str] = set()       # "u:{team}:{index}" for enemy alive units
        self._prev_building_keys: dict[str, dict] = {}     # "b:{id}" -> {"constructing": bool, "team": int}
        self._prev_cp_owners_gap: dict[int, int | None] = {}  # cp_id -> owner (for gap log)

        # Failed command history (WMOD-06)
        self.failed_commands: list[FailedCommand] = []

        # Decision tracking (same as old GameState)
        self.last_decision_tick: int = 0
        self.prev_alive_count: int = 6
        self.prev_cp_owners: list[int | None] = [None, None, None]
        self.enemy_spotted_this_cycle: bool = False

    def ingest(self, msg: dict) -> list[str]:
        """Process an Observe message and update all state.

        Returns a list of trigger strings for decision-making:
        - "unit_died": one of our units died since last ingest
        - "cp_changed": control point ownership changed
        - "enemy_spotted": first enemy sighted this decision cycle

        Trigger logic is identical to the old GameState.update_from_observe().
        """
        triggers: list[str] = []
        self.tick = msg["tick"]

        # --- Units (with Phase 19 enrichments) ---
        self.units = [
            UnitState(
                unit_id=u["unit_id"],
                unit_type=u["unit_type"],
                x=u["x"],
                y=u["y"],
                hp=u["hp"],
                max_hp=u["max_hp"],
                alive=u["alive"],
                activity=u.get("activity", ""),
                activity_target=u.get("activity_target"),
            )
            for u in msg.get("units", [])
        ]

        # --- Control Points ---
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

        # --- Buildings ---
        self.buildings = [
            BuildingState(
                building_id=b["building_id"],
                building_type=b["building_type"],
                x=b["x"],
                y=b["y"],
                hp=b["hp"],
                max_hp=b["max_hp"],
                team=b["team"],
                is_constructing=b.get("is_constructing", False),
                construction_progress=b.get("construction_progress", 100),
            )
            for b in msg.get("buildings", [])
        ]

        # --- Production Queues (with Phase 19 ticks_remaining) ---
        self.production_queues = [
            ProductionQueueState(
                building_id=pq["building_id"],
                queue=pq.get("queue", []),
                current_progress=pq.get("current_progress", 0),
                ticks_remaining=pq.get("ticks_remaining"),
            )
            for pq in msg.get("production_queues", [])
        ]

        # --- Resource Nodes (Phase 19 new field) ---
        self.resource_nodes = [
            ResourceNodeState(
                id=rn["id"],
                x=rn["x"],
                y=rn["y"],
                active=rn["active"],
                respawn_ticks_remaining=rn.get("respawn_ticks_remaining", 0),
                channeling_team=rn.get("channeling_team"),
            )
            for rn in msg.get("resource_nodes", [])
        ]

        # --- Scalar fields ---
        self.upgrades = msg.get("upgrades", [])
        self.vp = list(msg.get("vp", [0, 0]))
        self.minerals = msg.get("minerals", 0)
        self.gas = msg.get("gas", 0)
        self.supply_used = msg.get("supply_used", 0)
        self.supply_cap = msg.get("supply_cap", 0)
        self.energy = msg.get("energy", 0)
        self.events = msg.get("events", [])
        self.can_afford = msg.get("can_afford", [])

        # --- Income rate calculation (WMOD-03) ---
        self._resource_history.append(ResourceSnapshot(
            tick=self.tick, minerals=self.minerals, gas=self.gas,
        ))
        if len(self._resource_history) >= 2:
            oldest = self._resource_history[0]
            tick_delta = self.tick - oldest.tick
            if tick_delta > 0:
                # 10 ticks per second
                self.minerals_per_sec = (self.minerals - oldest.minerals) / tick_delta * 10
                self.gas_per_sec = (self.gas - oldest.gas) / tick_delta * 10

        # --- Track my unit IDs dynamically (new units from production) ---
        for u in self.units:
            if u.unit_id.get("team") == self.my_team and u.unit_id not in self.my_unit_ids:
                self.my_unit_ids.append(u.unit_id)

        # --- Trigger: unit_died ---
        my_alive = sum(
            1 for u in self.units
            if u.unit_id in self.my_unit_ids and u.alive
        )
        if my_alive < self.prev_alive_count:
            triggers.append("unit_died")
        self.prev_alive_count = my_alive

        # --- Trigger: cp_changed ---
        cp_owners = [cp.owner for cp in self.control_points]
        if cp_owners != self.prev_cp_owners:
            triggers.append("cp_changed")
        self.prev_cp_owners = cp_owners

        # --- Trigger: enemy_spotted ---
        enemies = [
            u for u in self.units
            if u.unit_id not in self.my_unit_ids and u.alive
        ]
        if enemies and not self.enemy_spotted_this_cycle:
            triggers.append("enemy_spotted")
            self.enemy_spotted_this_cycle = True

        # --- Fog-of-war memory update (WMOD-02) ---
        # Snapshot fog keys BEFORE update, so gap log can detect returning units
        _fog_keys_before_update = set(self.fog_memory.keys())
        self._update_fog_memory()

        # --- Gap log generation (WMOD-04) ---
        # Forward server events to gap log
        for event in self.events:
            self.gap_log.append(GapEntry(
                tick=self.tick,
                entry_type="event",
                data=event,
            ))

        # Detect new/lost MY units (alive only)
        current_my_unit_keys = {
            f"u:{u.unit_id['team']}:{u.unit_id['index']}"
            for u in self.units
            if u.unit_id.get("team") == self.my_team and u.alive
        }
        new_my_units = current_my_unit_keys - self._prev_my_unit_keys
        lost_my_units = self._prev_my_unit_keys - current_my_unit_keys
        for key in sorted(new_my_units):
            self.gap_log.append(GapEntry(
                tick=self.tick, entry_type="unit_spawned",
                data={"key": key, "team": "mine"},
            ))
        for key in sorted(lost_my_units):
            self.gap_log.append(GapEntry(
                tick=self.tick, entry_type="unit_died",
                data={"key": key, "team": "mine"},
            ))

        # Detect new/lost ENEMY units (visible alive ones)
        current_enemy_unit_keys = {
            f"u:{u.unit_id['team']}:{u.unit_id['index']}"
            for u in self.units
            if u.unit_id.get("team") != self.my_team and u.alive
        }
        new_enemy = current_enemy_unit_keys - self._prev_enemy_unit_keys
        lost_enemy = self._prev_enemy_unit_keys - current_enemy_unit_keys
        for key in sorted(new_enemy):
            # Check if this unit was in fog_memory BEFORE fog update (returning from fog)
            if key in _fog_keys_before_update:
                self.gap_log.append(GapEntry(
                    tick=self.tick, entry_type="unit_returned",
                    data={"key": key},
                ))
            else:
                self.gap_log.append(GapEntry(
                    tick=self.tick, entry_type="unit_spawned",
                    data={"key": key, "team": "enemy"},
                ))
        for key in sorted(lost_enemy):
            # Fog memory has already been updated: if key is now in fog_memory,
            # the unit was fogged (left vision alive). If the unit appears dead
            # in the observation, it died. Otherwise conservatively treat as fogged.
            if key in self.fog_memory:
                self.gap_log.append(GapEntry(
                    tick=self.tick, entry_type="unit_fogged",
                    data={"key": key},
                ))
            else:
                dead_in_obs = any(
                    f"u:{u.unit_id['team']}:{u.unit_id['index']}" == key
                    and not u.alive
                    for u in self.units
                )
                if dead_in_obs:
                    self.gap_log.append(GapEntry(
                        tick=self.tick, entry_type="unit_died",
                        data={"key": key, "team": "enemy"},
                    ))
                else:
                    # Unit disappeared and not in fog (possibly died off-screen
                    # or was dead last tick). Treat as died.
                    self.gap_log.append(GapEntry(
                        tick=self.tick, entry_type="unit_died",
                        data={"key": key, "team": "enemy"},
                    ))

        # Detect building changes
        current_buildings_map: dict[str, dict] = {}
        for b in self.buildings:
            key = f"b:{b.building_id}"
            current_buildings_map[key] = {
                "constructing": b.is_constructing,
                "team": b.team,
                "building_type": b.building_type,
            }
        for key, info in current_buildings_map.items():
            prev = self._prev_building_keys.get(key)
            if prev is None:
                self.gap_log.append(GapEntry(
                    tick=self.tick, entry_type="building_started",
                    data={"key": key, "building_type": info["building_type"], "team": info["team"]},
                ))
            elif prev["constructing"] and not info["constructing"]:
                self.gap_log.append(GapEntry(
                    tick=self.tick, entry_type="building_completed",
                    data={"key": key, "building_type": info["building_type"], "team": info["team"]},
                ))
        for key in set(self._prev_building_keys) - set(current_buildings_map):
            prev_info = self._prev_building_keys[key]
            self.gap_log.append(GapEntry(
                tick=self.tick, entry_type="building_destroyed",
                data={"key": key, "building_type": prev_info.get("building_type", "?"), "team": prev_info.get("team")},
            ))

        # Detect CP owner changes
        for cp in self.control_points:
            prev_owner = self._prev_cp_owners_gap.get(cp.id)
            if cp.owner != prev_owner:
                self.gap_log.append(GapEntry(
                    tick=self.tick, entry_type="cp_changed",
                    data={"cp_id": cp.id, "from": prev_owner, "to": cp.owner},
                ))

        # Update prev state for next tick (gap log diffing)
        self._prev_my_unit_keys = current_my_unit_keys
        self._prev_enemy_unit_keys = current_enemy_unit_keys
        self._prev_building_keys = current_buildings_map
        self._prev_cp_owners_gap = {cp.id: cp.owner for cp in self.control_points}

        return triggers

    # --- Consume methods (WMOD-04, WMOD-06) ---

    def consume_gap_log(self) -> list[GapEntry]:
        """Return all gap log entries since last consumption and clear the log."""
        entries = list(self.gap_log)
        self.gap_log.clear()
        return entries

    def record_failed_command(self, tick: int, command: dict, reason: str):
        """Record a command that failed validation or server rejection."""
        fc = FailedCommand(tick=tick, command=command, reason=reason)
        self.failed_commands.append(fc)
        # Also add to gap log
        self.gap_log.append(GapEntry(
            tick=tick,
            entry_type="command_failed",
            data={"command": command, "reason": reason},
        ))

    def consume_failed_commands(self) -> list[FailedCommand]:
        """Return failed commands since last consumption and clear."""
        cmds = list(self.failed_commands)
        self.failed_commands.clear()
        return cmds

    # ------------------------------------------------------------------
    # Fog-of-war memory (WMOD-02)
    # ------------------------------------------------------------------

    def _update_fog_memory(self) -> None:
        """Diff current vs previous visible enemies and update fog memory.

        Called at the end of each ingest(), before gap log generation.
        Only tracks ENEMY entities -- own team is always visible.
        """
        # --- Enemy units ---
        current_enemy_unit_keys: set[str] = set()
        current_enemy_unit_data: dict[str, dict] = {}
        current_enemy_unit_alive: dict[str, bool] = {}

        for u in self.units:
            team = u.unit_id.get("team")
            index = u.unit_id.get("index")
            if team == self.my_team:
                continue
            key = f"u:{team}:{index}"
            current_enemy_unit_keys.add(key)
            current_enemy_unit_data[key] = {
                "unit_type": u.unit_type,
                "x": u.x,
                "y": u.y,
                "hp": u.hp,
                "max_hp": u.max_hp,
                "alive": u.alive,
                "activity": u.activity,
            }
            current_enemy_unit_alive[key] = u.alive

        # Units that disappeared from vision
        disappeared_units = self._prev_visible_enemy_units - current_enemy_unit_keys
        for key in disappeared_units:
            was_alive = self._prev_enemy_unit_alive.get(key, True)
            if was_alive and key in self._prev_enemy_unit_data:
                # Unit left vision alive -> remember in fog
                self.fog_memory[key] = FogEntry(
                    entity_type="unit",
                    data=self._prev_enemy_unit_data[key],
                    last_seen_tick=self.tick,
                )
            # else: unit was dead last time we saw it -> don't remember

        # Units that reappeared from fog
        reappeared_units = current_enemy_unit_keys & set(self.fog_memory.keys())
        for key in reappeared_units:
            del self.fog_memory[key]

        # Handle unit identity reuse: if a unit appears with a known key
        # but different type, clear any stale fog entry for that key
        for key in current_enemy_unit_keys:
            if key in self.fog_memory:
                current_type = current_enemy_unit_data[key].get("unit_type")
                fog_type = self.fog_memory[key].data.get("unit_type")
                if current_type != fog_type:
                    del self.fog_memory[key]

        # Update prev state for next tick
        self._prev_visible_enemy_units = current_enemy_unit_keys
        self._prev_enemy_unit_alive = current_enemy_unit_alive
        self._prev_enemy_unit_data = current_enemy_unit_data

        # --- Enemy buildings ---
        current_enemy_bldg_keys: set[str] = set()
        current_enemy_bldg_data: dict[str, dict] = {}

        for b in self.buildings:
            if b.team == self.my_team:
                continue
            key = f"b:{b.building_id}"
            current_enemy_bldg_keys.add(key)
            current_enemy_bldg_data[key] = {
                "building_type": b.building_type,
                "x": b.x,
                "y": b.y,
                "hp": b.hp,
                "max_hp": b.max_hp,
                "team": b.team,
            }

        # Check events for BuildingDestroyed
        destroyed_building_ids: set[str] = set()
        for event in self.events:
            if event.get("event_type") == "building_destroyed":
                bid = event.get("data", {}).get("building_id")
                if bid is not None:
                    destroyed_building_ids.add(f"b:{bid}")

        # Buildings that disappeared from vision
        disappeared_bldgs = self._prev_visible_enemy_buildings - current_enemy_bldg_keys
        for key in disappeared_bldgs:
            if key in destroyed_building_ids:
                # Building was destroyed -- remove from fog if it was there
                self.fog_memory.pop(key, None)
            else:
                # Building left vision -- remember it
                if key in self._prev_enemy_building_data:
                    self.fog_memory[key] = FogEntry(
                        entity_type="building",
                        data=self._prev_enemy_building_data[key],
                        last_seen_tick=self.tick,
                    )

        # Buildings that reappeared from fog
        reappeared_bldgs = current_enemy_bldg_keys & {
            k for k in self.fog_memory if k.startswith("b:")
        }
        for key in reappeared_bldgs:
            del self.fog_memory[key]

        # Also remove destroyed buildings from fog even if not in prev visible
        for key in destroyed_building_ids:
            self.fog_memory.pop(key, None)

        # Update prev state for next tick
        self._prev_visible_enemy_buildings = current_enemy_bldg_keys
        self._prev_enemy_building_data = current_enemy_bldg_data

    def get_fog_entries(self, entity_type: str | None = None) -> list[tuple[str, FogEntry]]:
        """Return fog memory entries, optionally filtered by entity_type ('unit' or 'building')."""
        entries = list(self.fog_memory.items())
        if entity_type:
            entries = [(k, v) for k, v in entries if v.entity_type == entity_type]
        return sorted(entries, key=lambda x: x[1].last_seen_tick, reverse=True)
