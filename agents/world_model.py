"""WorldModel -- stateful game engine that ingests server Observe messages.

This is Layer 1 of the three-layer LLM game client architecture:
  Layer 1: WorldModel (state tracking)  <-- this file
  Layer 2: Screen Renderer (LLM-readable output)  -- Phase 22
  Layer 3: Action Translator (command expansion)  -- Phase 23

The WorldModel replaces the old GameState class. It stores the full game
state including Phase 19 enrichments (activity, activity_target, can_afford,
ticks_remaining, resource_nodes). Future plans add fog memory, gap log,
and income rate calculation.
"""

from __future__ import annotations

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


# ---------------------------------------------------------------------------
# WorldModel
# ---------------------------------------------------------------------------

class WorldModel:
    """Stateful game engine that ingests every Observe message and maintains
    full local game state.

    Replaces the old GameState class. The ingest() method processes an Observe
    message and returns a list of trigger strings (unit_died, cp_changed,
    enemy_spotted) with identical behavior to the old update_from_observe().

    Future plans (21-02, 21-03) will add:
    - Fog-of-war memory (object permanence)
    - Gap log (changes since last LLM call)
    - Income rate calculation (minerals/sec, gas/sec)
    - Failed command history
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

        return triggers
