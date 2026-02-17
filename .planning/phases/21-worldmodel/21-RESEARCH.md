# Phase 21: WorldModel - Research

**Researched:** 2026-02-17
**Domain:** Python agent (game client layer), state management, fog-of-war memory, derived metrics
**Confidence:** HIGH

## Summary

Phase 21 replaces the existing `GameState` dataclass in `agents/llm_agent.py` with a stateful `WorldModel` engine that tracks history, object permanence, derived income rates, and a gap log. The WorldModel is Layer 1 of the three-layer architecture defined in `docs/LLM_AGENT_DESIGN.md`. It is purely a state engine -- it does not make decisions, render screens, or translate commands.

The existing `GameState` class (lines 136-252 of `llm_agent.py`) is ~120 lines and does simple snapshot replacement: every Observe message overwrites all state. It tracks basic triggers (unit died, CP changed, enemy spotted) but has no memory, no history, no derived metrics, and no gap log. The WorldModel must be a superset of this functionality.

**Primary recommendation:** Implement `WorldModel` as a new Python class in a separate file (`agents/world_model.py`), then update `llm_agent.py` to use it instead of `GameState`. This keeps the file manageable and the WorldModel independently testable. The existing `OrderTracker` stays separate -- it tracks what the agent sent, while WorldModel tracks what the server reported.

## Standard Stack

### Core
| Library | Status | Used For | Notes |
|---------|--------|----------|-------|
| Python 3.12+ | existing | Runtime | Already used for llm_agent.py |
| dataclasses | existing | State types | Already used for GameState, UnitState, etc. |
| collections.deque | stdlib | Ring buffers for history | For capped event/gap logs |

### Supporting
No new dependencies needed. All features can be built with Python stdlib.

## What Exists Today

### Current GameState (to be replaced)

**File:** `/Users/peteramadon/programming/games/moltBattle/agents/llm_agent.py` (lines 136-252)

```python
@dataclass
class GameState:
    tick: int = 0
    my_team: int = 0
    match_id: str = ""
    map_width: int = 96
    map_height: int = 96
    units: list[UnitState] = field(default_factory=list)
    control_points: list[ControlPointState] = field(default_factory=list)
    buildings: list[BuildingState] = field(default_factory=list)
    production_queues: list[ProductionQueueState] = field(default_factory=list)
    upgrades: list[str] = field(default_factory=list)
    vp: list[int] = field(default_factory=lambda: [0, 0])
    minerals: int = 100
    gas: int = 0
    supply_used: int = 6
    supply_cap: int = 10
    energy: int = 0
    events: list[dict] = field(default_factory=list)
    my_unit_ids: list[dict] = field(default_factory=list)
    match_ended: bool = False
    winner: int | None = None
    win_reason: str = ""
    last_decision_tick: int = 0
    prev_alive_count: int = 6
    prev_cp_owners: list[int | None] = field(default_factory=lambda: [None, None, None])
    enemy_spotted_this_cycle: bool = False
```

**Critical limitations:**
1. **No memory:** `units`, `buildings`, `control_points` are fully overwritten each tick. When an enemy unit leaves vision, it's gone.
2. **No gap log:** Nothing tracks what changed between LLM calls. Events are just the latest tick's events.
3. **No derived metrics:** No income rates, no velocity tracking, no trend calculation.
4. **No failed command history:** The agent has no way to report back what didn't work.
5. **Enriched server fields ignored:** The Phase 19 enrichments (`activity`, `activity_target`, `can_afford`, `ticks_remaining`) are sent by the server but never stored in GameState.

### Current Data Types

```python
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
class BuildingState:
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
    id: int
    x: int
    y: int
    owner: int | None
    capture_progress: list[int]

@dataclass
class ProductionQueueState:
    building_id: int
    queue: list[str]
    current_progress: int  # 0-100
```

**Missing from current types (but sent by server after Phase 19):**
- `UnitSnapshot.activity: str` (idle, moving, attacking, harvesting, constructing, dead)
- `UnitSnapshot.activity_target: dict | None` (position for moving units)
- `ProductionQueueSnapshot.ticks_remaining: int | None` (raw ticks left)
- `Observe.can_afford: list[str]` (affordable items)
- `Observe.resource_nodes: list[dict]` (resource node state)

### Server Observe Message Shape (from `src/server/protocol.rs`)

```rust
Observe {
    tick: u64,
    units: Vec<UnitSnapshot>,          // fog-filtered
    control_points: Vec<ControlPointSnapshot>,
    resource_nodes: Vec<ResourceNodeSnapshot>,
    vp: [u32; 2],
    energy: u32,
    events: Vec<EventSnapshot>,        // LOD1 filtered
    minerals: i32,
    gas: i32,
    supply_used: u32,
    supply_cap: u32,
    buildings: Vec<BuildingSnapshot>,   // fog-filtered
    upgrades: Vec<String>,
    production_queues: Vec<ProductionQueueSnapshot>,  // own team only
    can_afford: Vec<String>,
}
```

### How GameState Is Currently Used

**Consumers in `llm_agent.py`:**
1. `_ws_listener()` (line 875): Calls `state.update_from_observe(msg)` for every observe message
2. `_decision_loop()` (line 913): Checks `state.tick`, `state.last_decision_tick`, `state.match_ended`
3. `_make_decision()` (line 930): Reads `state.tick`, `state.my_team`, passes `state` to `format_observation()`
4. `format_observation()` (line 515): Reads all unit/building/CP/production/resource fields to build LLM prompt
5. `_handshake()`: Sets `state.my_team`, `state.match_id`, populates `state.my_unit_ids`
6. Various places: `state.match_ended`, `state.winner`, `state.win_reason`

## Architecture

### File Layout

```
agents/
├── llm_agent.py       # MoltBotsAgent class, LLM providers, action parsing (MODIFY)
├── world_model.py     # NEW: WorldModel class + enriched data types
└── (future phases)
    ├── screen.py      # Phase 22: Screen Renderer
    └── translator.py  # Phase 23: Action Translator
```

### WorldModel Responsibilities (from LLM_AGENT_DESIGN.md)

1. **Ingest every Observe message** and maintain full game state locally
2. **Object permanence** -- remember enemy units/buildings that leave vision, tagged with "last seen at tick X"
3. **Derived metrics** -- income rates (minerals/sec, gas/sec) from resource deltas across ticks
4. **Gap log** -- track what changed since the last LLM call (events, state changes, new/lost entities)
5. **Failed command history** -- store failed commands so the LLM sees what didn't work
6. **Does NOT:** Make decisions, issue commands, filter information based on "importance"

### Data Flow

```
Server (10Hz Observe messages)
    │
    ▼
WorldModel.ingest(msg)     ← called every tick by _ws_listener
    │
    ├─ Updates current state (units, buildings, CPs, resources, etc.)
    ├─ Compares with previous state → generates gap log entries
    ├─ Updates fog-of-war memory (entities that left vision)
    ├─ Recalculates income rates from resource deltas
    └─ Accumulates events since last LLM call
    │
    ▼
WorldModel.snapshot_for_llm()  ← called when LLM is invoked
    │
    ├─ Returns current state + gap log + fog memory + rates
    └─ Resets gap log accumulator (starts fresh for next LLM call)
```

## Requirement-by-Requirement Analysis

### WMOD-01: Ingest Observe Messages + Maintain Full State

**What:** WorldModel processes every Observe message and stores the full game state. This is the foundation -- all other requirements depend on this.

**Design:**
- `WorldModel.ingest(msg: dict)` replaces `GameState.update_from_observe(msg)`
- Store enriched unit data: include `activity`, `activity_target` from Phase 19
- Store enriched production data: include `ticks_remaining` from Phase 19
- Store `can_afford` list from Observe message
- Store `resource_nodes` from Observe message
- Track `my_unit_ids` dynamically (same logic as current GameState)

**Key difference from current:** The current code replaces lists wholesale. The new code must diff before replacing so it can feed the gap log (WMOD-04) and fog memory (WMOD-02).

### WMOD-02: Object Permanence (Fog-of-War Memory)

**What:** When an enemy unit/building disappears from Observe (left vision), remember it with its last-known position and tick.

**Design:**
- Maintain `fog_memory: dict[str, FogEntry]` keyed by entity identifier
  - For units: key = `"{team}:{index}"` (from unit_id)
  - For buildings: key = `"bldg:{building_id}"`
- Each `FogEntry` stores: entity data snapshot + `last_seen_tick: int`
- On each `ingest()`:
  1. Build set of currently visible enemy entity keys
  2. For any entity in previous visible set but NOT in current visible set → move to `fog_memory` with `last_seen_tick = current_tick`
  3. For any entity in current visible set that was in `fog_memory` → remove from `fog_memory` (re-sighted)
  4. For entities confirmed dead (via events or `alive=False`) → remove from `fog_memory`

**Edge cases:**
- Enemy buildings don't have an `alive` field in snapshots -- they just disappear when destroyed. Need to distinguish "left vision" from "destroyed." If a `BuildingDestroyed` event is present for a building, it should be removed from fog_memory rather than remembered.
- Units with `alive=False` in the last observation before disappearing should NOT be remembered (they died, not fogged).
- The fog memory should have a staleness threshold (e.g., 600 ticks = 60s) after which entries could be marked as "stale" but NOT removed -- the Screen Renderer can decide how to display them.

### WMOD-03: Income Rate Calculation

**What:** Calculate minerals/sec and gas/sec from resource deltas across ticks.

**Design:**
- Track `(tick, minerals, gas)` tuples in a sliding window (ring buffer)
- Window size: ~30-50 ticks (3-5 seconds) for smooth rates
- On each `ingest()`: append `(tick, minerals, gas)` to the ring buffer
- Rate calculation: `(current_value - oldest_value) / (current_tick - oldest_tick) * 10` (10 ticks/sec)
- Expose `minerals_per_sec: float` and `gas_per_sec: float`

**Nuance:** Income rates should be calculated from the GROSS income, not net. If the player spends 200 minerals on a building, the rate shouldn't suddenly go negative. However, we only have the net balance from the server. Two approaches:
1. **Simple (recommended for now):** Just use net deltas. Accept that spending causes temporary rate dips. The rate averages out over the 3-5 second window. This is what most RTS overlay tools do.
2. **Complex (future):** Track spending separately by watching commands sent and inferring costs from `can_afford` / balance data. Overkill for Phase 21.

### WMOD-04: Gap Log

**What:** Track everything that changed since the last LLM call: events, state diffs, new/lost entities, and failed commands.

**Design:**
- `gap_log: list[GapEntry]` accumulates entries between LLM calls
- `GapEntry` is a tagged union (dataclass with `type` field):
  - `event`: Server event forwarded (from `events` in Observe)
  - `unit_spawned`: New friendly/enemy unit appeared
  - `unit_died`: Unit confirmed dead
  - `unit_fogged`: Enemy entity left vision
  - `unit_returned`: Entity re-appeared from fog
  - `building_started`: New building construction detected
  - `building_completed`: Building finished construction
  - `building_destroyed`: Building removed from game
  - `cp_changed`: Control point owner changed
  - `resource_change`: Significant resource delta (spending/earning threshold)
  - `command_failed`: Failed command logged (from WMOD-06)
- On `ingest()`: compare current state with previous state to generate diffs
- On LLM call: `consume_gap_log()` returns the list and clears it

**Size management:**
- Cap at ~100 entries per LLM call window (older entries dropped)
- Use `collections.deque(maxlen=100)` for automatic cap
- In practice, 50 ticks (5s) between calls with 10Hz ticks = ~50 ingestions, each producing 0-5 gap entries = manageable

### WMOD-05: Replace GameState

**What:** WorldModel replaces GameState as the single source of game state in the Python agent.

**Design:**
- `MoltBotsAgent.state: GameState` becomes `MoltBotsAgent.world: WorldModel`
- `format_observation(state, tracker)` signature changes to accept `WorldModel` (or WorldModel exposes the same attributes)
- Match metadata (`my_team`, `match_id`, `map_width`, `map_height`) moves into WorldModel
- Match lifecycle state (`match_ended`, `winner`, `win_reason`) stays on WorldModel
- Decision tracking (`last_decision_tick`, trigger logic) moves into WorldModel

**Migration surface:**
- `_ws_listener()`: `state.update_from_observe(msg)` → `world.ingest(msg)`
- `_decision_loop()`: `state.tick`, `state.last_decision_tick`, `state.match_ended` → `world.tick`, etc.
- `_make_decision()`: `format_observation(self.state, ...)` → `format_observation(self.world, ...)`
- `_handshake()`: `state.my_team = ...` → `world.my_team = ...`
- `format_observation()`: Reads from `world` instead of `state`

**Backward compatibility:** The existing `format_observation()` and all decision logic must work identically after migration. Phase 22 (Screen Renderer) will replace `format_observation()`, but Phase 21 must not break the current LLM gameplay.

### WMOD-06: Failed Command History

**What:** Store failed commands so the LLM sees what didn't work.

**Design:**
- `failed_commands: list[FailedCommand]` on WorldModel
- `FailedCommand` stores: `tick: int`, `command: dict`, `reason: str`
- The agent calls `world.record_failed_command(tick, cmd, reason)` when:
  - `validate_action()` rejects an action (invalid coordinates, non-existent unit, etc.)
  - Server returns an error for an action
  - Action Translator rejects a command (future Phase 23)
- Failed commands are also added to the gap log as `command_failed` entries
- `consume_failed_commands()` returns and clears the list (called at LLM prompt time)

**Integration point:** Currently, `validate_action()` in `llm_agent.py` (line 656) returns `None` for invalid actions and logs a warning. After Phase 21, it should also call `world.record_failed_command()`.

## Patterns

### Pattern 1: Diff-and-Store on Ingest

Every call to `ingest()` follows this pattern:
1. **Parse** the Observe message into typed objects
2. **Diff** against the previous state to detect changes
3. **Update** current state with new data
4. **Move** disappeared entities to fog memory
5. **Append** gap log entries for all detected changes
6. **Update** sliding windows for rate calculation

This is the core pattern. The diff step is what makes WorldModel fundamentally different from GameState's simple overwrite.

### Pattern 2: Entity Keying

Entities need stable keys for diffing across ticks:
- **Units:** `(team, index)` tuple -- already provided as `unit_id` dict
- **Buildings:** `building_id` integer -- stable across ticks
- **Control Points:** `id` integer -- stable, always visible (not fog-filtered)

### Pattern 3: Consume-and-Reset

Accumulated data (gap log, failed commands) follows a consume-and-reset pattern:
- Data accumulates across multiple ticks
- When the LLM is called, data is consumed (returned + cleared)
- This ensures the LLM sees exactly what happened since its last look

## Anti-Patterns to Avoid

1. **Don't store full history of every tick.** The WorldModel only needs current state + fog memory + gap log since last LLM call + a small sliding window for rates. Storing every tick's full state would consume unbounded memory in a 5-15 minute match (3000-9000 ticks).

2. **Don't make decisions in the WorldModel.** Alerts like "supply blocked" or "idle production" belong in the Screen Renderer (Phase 22), not the WorldModel. The WorldModel's gap log says "supply changed from 18 to 20" -- the Screen Renderer interprets that as a problem.

3. **Don't filter or prioritize information.** The WorldModel stores everything. The Screen Renderer decides what to show. This separation is explicit in the design doc: WorldModel "does not filter information based on importance."

4. **Don't track OrderTracker data in WorldModel.** OrderTracker tracks what the agent SENT to the server (client-side command tracking). WorldModel tracks what the server REPORTED. These are separate concerns. The Action Translator (Phase 23) will eventually own OrderTracker-like functionality.

5. **Don't break existing `format_observation()`.** Phase 22 replaces it, but Phase 21 must keep it working. The WorldModel must expose enough state that `format_observation()` can be trivially updated to read from WorldModel instead of GameState.

## Pitfalls

### Pitfall 1: Unit Identity Across Ticks

**What goes wrong:** Units are identified by `{"team": int, "index": int}`. If a unit dies and a new unit is produced with the same index, the WorldModel could confuse them.
**Why it happens:** The server reuses indices. Unit index 5 dies; a new Marine is produced and gets index 5.
**How to avoid:** When a unit with a known index appears with a different `unit_type` or appears after being confirmed dead, treat it as a new entity. Clear any fog memory or gap log state associated with the old identity.
**Warning signs:** Fog memory says "Marine[5] last seen at (50,50)" but the current Marine[5] is a Tank.

### Pitfall 2: Gap Log Explosion During Combat

**What goes wrong:** During intense combat, dozens of units take damage, die, and spawn every second. The gap log accumulates hundreds of entries.
**Why it happens:** Every HP change, every death, every event generates a gap entry.
**How to avoid:** Don't track HP deltas as individual gap entries. Track state transitions: alive→dead, visible→fogged, idle→attacking. The gap log should capture events (which are already debounced by the server) and entity lifecycle changes, not continuous value changes. Resource rate changes are derived metrics, not gap entries.
**Warning signs:** Gap log has 500+ entries for a 5-second window.

### Pitfall 3: Fog Memory for Buildings That Were Destroyed vs. Fogged

**What goes wrong:** An enemy building disappears from observation. Was it destroyed or did it leave vision? The WorldModel remembers it in fog when it should be gone.
**Why it happens:** Buildings don't have an `alive` field. They're present or absent.
**How to avoid:** Check the events list for `BuildingDestroyed` events. If a building disappeared AND there's a destruction event, remove it entirely. If it disappeared without a destruction event, add it to fog memory. Also: if our units are still in the area (we have vision there), and the building disappeared, it was destroyed (not fogged).
**Warning signs:** Fog memory shows enemy buildings at locations where we have current vision.

### Pitfall 4: Income Rate Spikes on Large Purchases

**What goes wrong:** Player spends 400 minerals on a building. Income rate drops to -80/sec for 5 seconds.
**Why it happens:** Rate is calculated from net balance deltas.
**How to avoid:** Use a longer averaging window (5 seconds rather than 1 second). Accept that rates will dip on purchases. The Screen Renderer can annotate: "Minerals +45/sec (after -400 building purchase)." Alternatively, only compute rates during ticks where the delta is non-negative (ignoring spending ticks), but this is more complex and less accurate.
**Warning signs:** Income rate shows wildly negative values.

### Pitfall 5: Thread Safety Between Listener and Decision Loop

**What goes wrong:** `_ws_listener` calls `world.ingest()` from one coroutine while `_decision_loop` reads `world` state from another.
**Why it happens:** Both are async tasks running concurrently on the same event loop.
**How to avoid:** In asyncio, coroutines on the same event loop never truly run in parallel (no threads). They yield at `await` points. Since `ingest()` is synchronous (no awaits), it runs atomically. The decision loop reads state at an `await` boundary, which is always between `ingest()` calls. No lock needed.
**Warning signs:** If `ingest()` becomes async in the future, race conditions could emerge.

## Requirements Cross-Reference

| Requirement | Key Design Element | Complexity | Notes |
|-------------|-------------------|------------|-------|
| WMOD-01 | `ingest()` method, enriched data types | Medium | Foundation for everything else. Must handle all server fields including Phase 19 enrichments. |
| WMOD-02 | `fog_memory` dict, diff-on-ingest | Medium | Need to distinguish "fogged" from "destroyed." Key design challenge. |
| WMOD-03 | Sliding window ring buffer, rate calc | Low | Straightforward math. Net vs. gross income is the only design question. |
| WMOD-04 | `gap_log` deque, diff-on-ingest | Medium | Many gap entry types. Must not explode during combat. |
| WMOD-05 | Replace GameState in llm_agent.py | Low-Medium | Mechanical replacement. Must keep `format_observation()` working. |
| WMOD-06 | `failed_commands` list, `record_failed_command()` | Low | Simple append. Integration with `validate_action()` is straightforward. |

## Suggested Plan Decomposition

### Plan 21-01: Core WorldModel + Ingest (WMOD-01, WMOD-05)

Build the WorldModel class with `ingest()` method. Create enriched data types that include Phase 19 fields. Replace GameState in llm_agent.py. Verify existing `format_observation()` still works.

**Files:** NEW `agents/world_model.py`, MODIFY `agents/llm_agent.py`
**Tests:** Unit tests for WorldModel.ingest() with sample Observe messages

### Plan 21-02: Object Permanence + Fog Memory (WMOD-02)

Add fog-of-war memory. On ingest, detect entities that left vision and store them. Handle building destroyed vs. fogged distinction using events.

**Files:** MODIFY `agents/world_model.py`
**Tests:** Test entity disappearance → fog entry; test entity reappearance → fog removal; test destruction event → no fog entry

### Plan 21-03: Income Rates + Gap Log + Failed Commands (WMOD-03, WMOD-04, WMOD-06)

Add sliding window for income rate calculation. Add gap log that tracks all changes between LLM calls. Add failed command recording.

**Files:** MODIFY `agents/world_model.py`, MODIFY `agents/llm_agent.py` (integrate failed command recording)
**Tests:** Test rate calculation accuracy; test gap log entries for various state changes; test gap log consume-and-reset; test failed command recording

## Dependencies

### What Phase 21 Depends On

- **Phase 19 (COMPLETE):** Server sends enriched UnitSnapshot (activity, activity_target), ProductionQueueSnapshot (ticks_remaining), and Observe (can_afford). WorldModel must store these.
- **Phase 20 (IN PROGRESS, 2/3 plans done):** Balance tuning (done) and entity targeting (done). Plan 20-03 (group/type-selector expansion) still pending. WorldModel does NOT depend on 20-03 -- group expansion is a command-processing feature, not an observation feature.

### What Depends on Phase 21

- **Phase 22 (Screen Renderer):** Renders the WorldModel into text. Needs WorldModel.fog_memory, WorldModel.gap_log, WorldModel income rates, etc.
- **Phase 23 (Action Translator):** Reports failed actions back to WorldModel. Needs `WorldModel.record_failed_command()`.
- **Phase 24 (Call Cycle):** Uses WorldModel.tick, WorldModel.match_ended, and triggers from WorldModel for interrupt decisions.

## Open Questions

1. **Should WorldModel be in its own file or stay in llm_agent.py?**
   - **Recommendation:** Own file (`agents/world_model.py`). The WorldModel class alone will be 200-400 lines. Combined with enriched data types, fog memory logic, rate calculation, and gap log, it would make llm_agent.py (already 1100+ lines) unwieldy.
   - **Confidence:** HIGH.

2. **How should fog memory entries age?**
   - The design doc says "last seen at tick X" with staleness display. Should there be a hard cap on memory entries?
   - **Recommendation:** No hard cap. In a 5-15 minute match with ~20 enemy entities, fog memory is bounded naturally. Add `last_seen_tick` to each entry and let the Screen Renderer decide display (e.g., "~20s ago" for recent, "~2min ago, possibly outdated" for stale).
   - **Confidence:** HIGH.

3. **Should the WorldModel track my own units in fog memory too, or only enemies?**
   - Friendly units are always visible (no fog-of-war for own team). Only enemy units/buildings need fog memory.
   - **Confidence:** HIGH -- confirmed by server protocol. Own units are always in the Observe message.

4. **What unit_type information should be stored for fogged enemy units?**
   - Store the full last-seen snapshot (type, position, HP, activity). This gives the LLM maximum context: "6 enemy Marines were last seen at (82,50), 200 ticks ago, moving east."
   - **Confidence:** HIGH.

## Files Requiring Modification

| File | Changes | Scope |
|------|---------|-------|
| `agents/world_model.py` | **NEW FILE.** WorldModel class, enriched data types, fog memory, rate calculator, gap log | Large -- 300-500 lines |
| `agents/llm_agent.py` | Replace GameState usage with WorldModel. Update imports. Adapt format_observation() to read from WorldModel. Wire failed command recording. | Medium -- ~50 lines changed, existing data types may move to world_model.py |

## References

- Architecture spec: `docs/LLM_AGENT_DESIGN.md` (Sections 2, 3, 4 -- WorldModel, Call Cycle, Screen Format)
- Requirements: `.planning/REQUIREMENTS.md` (WMOD-01 through WMOD-06)
- Existing code: `agents/llm_agent.py` (GameState class, lines 136-252; format_observation, lines 515-635)
- Phase 19 research: `.planning/phases/19-server-observation-enrichment/19-RESEARCH.md`
- Phase 19 summaries: `.planning/phases/19-server-observation-enrichment/19-01-SUMMARY.md`, `19-02-SUMMARY.md`
- Phase 20 research: `.planning/phases/20-server-command-enrichment-balance/20-RESEARCH.md`
- Server protocol: `src/server/protocol.rs` (Observe message shape, all snapshot structs)
