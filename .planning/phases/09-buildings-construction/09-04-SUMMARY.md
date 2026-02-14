---
phase: 09
plan: 04
subsystem: production-systems
completed: 2026-02-14
duration: 13min
requires: ["09-03"]
provides: ["unit-production", "construction-cancellation", "phase9-integration"]
affects: ["10-unit-roles", "11-advanced-units"]
tech-stack:
  added: []
  patterns: ["per-team-unit-id-tracking", "adjacent-spawning-algorithm", "clockwise-spiral-search"]
key-files:
  created: ["src/systems/production.rs"]
  modified: ["src/systems/mod.rs", "src/types/event.rs", "src/server/validation.rs", "src/server/orchestrator.rs", "src/simulation/tick.rs", "src/simulation/setup.rs"]
decisions:
  - decision: "Use fixed 50-tick default for all unit production"
    rationale: "Unit-specific build times not yet in balance.ron, can be added later"
    alternatives: ["Add build_time to UnitBalanceConfig immediately"]
  - decision: "Clockwise spiral search for adjacent spawning"
    rationale: "Deterministic scan order (top→right→bottom→left) ensures reproducibility"
    alternatives: ["Random adjacent cell", "Nearest to rally point"]
  - decision: "NextUnitId resource with per-team counters starting at 11"
    rationale: "Avoids collision with initial 11 units (5 combat + 6 workers) per team"
    alternatives: ["Global counter", "Building-specific counters"]
  - decision: "Build action handler in orchestrator extracts config data before spawning"
    rationale: "Avoids borrow checker issues by dropping balance/map references before mutating world"
    alternatives: ["Clone entire balance config", "Two-pass approach"]
tags: ["production", "construction", "bevy-ecs", "systems-integration", "unit-spawning"]
---

# Phase 09 Plan 04: Production System & Phase 9 Integration Summary

**One-liner:** Unit production queues with 50-tick timer, adjacent spawning in clockwise spiral, 75% construction cancellation refund, all Phase 9 systems wired into deterministic tick schedule

## What Was Built

### Core Systems

**production_system** (`src/systems/production.rs`)
- Query completed buildings (no ConstructionState) with ProductionQueue
- Deterministic processing: sort by BuildingId before iteration
- Timer state machine: None→Some(50)→countdown→Some(0)→spawn unit
- Adjacent cell spawning with clockwise spiral search (top→right→bottom→left)
- Blocked spawning retry: keeps timer at 0 if no walkable adjacent cell
- FIFO queue processing (max 5 units)
- UnitProduced event emission (LOD1)

**NextUnitId resource** (`src/systems/production.rs`)
- Per-team unit ID counters (next_index: [u16; 2])
- Initialized at [11, 11] to avoid collision with setup units
- `allocate()` method returns next ID and increments counter

**validate_produce_action** (`src/server/validation.rs`)
- Building exists, owned, completed (no ConstructionState)
- Building can produce (can_produce() == true)
- Queue not full (< 5)
- Unit type valid for building (TownHall→Worker, Barracks/Armory/TechLab→combat units)
- Resources sufficient (from balance config)
- Deducts resources on success

**validate_cancel_build** (`src/server/validation.rs`)
- Building exists, owned, under construction (has ConstructionState)
- Refunds 75% of minerals and gas
- Sets constructor worker to Idle
- Deregisters footprint from GameMap
- Emits BuildingDestroyed event
- Despawns building entity

### Orchestrator Action Handlers

**Build handler** (`src/server/orchestrator.rs`)
- Extracts building config data (build_time, max_hp, footprint, vision, costs) to avoid borrow issues
- Deducts resources
- Allocates building ID (simple counter = existing building count)
- Spawns building entity with ConstructionState, Health (10% HP), FixedPos
- Adds ProductionQueue if can_produce()
- Sets worker HarvestState to Building
- Registers footprint on GameMap
- Emits BuildingStarted event

**Produce handler** (`src/server/orchestrator.rs`)
- Extracts unit cost (handles Worker vs combat units)
- Deducts resources
- Finds building by ID and appends unit_type to ProductionQueue

**CancelBuild handler** (`src/server/orchestrator.rs`)
- Finds building and extracts needed data (type, team, position, footprint, constructor)
- Refunds 75% of costs
- Sets worker to Idle
- Deregisters footprint
- Emits BuildingDestroyed event
- Despawns building entity

### Systems Integration

**Tick schedule** (`src/simulation/tick.rs`)
- Added Phase 9 systems after economy systems:
  - worker_reassignment_system
  - **→ construction_system** (progress construction)
  - **→ building_destruction_system** (remove destroyed buildings)
  - **→ turret_attack_system** (turrets auto-attack)
  - **→ production_system** (produce queued units)
  - → win_check_system (always last)
- All systems have explicit ordering (.after() chains)
- No scheduling ambiguities

**Integration tests** (`src/simulation/tick.rs`)
- `test_building_construction_end_to_end`: Spawns building under construction, runs 10 ticks, verifies ConstructionState removed, Health at max, worker returned to Idle
- `test_building_destruction_clears_map`: Spawns building with 0 HP, runs 1 tick, verifies footprint cells walkable
- `test_production_spawns_unit`: Spawns Barracks with Tank queued (timer=2), runs 3 ticks, verifies new unit spawned

### Events

**UnitProduced** (`src/types/event.rs`)
- LOD1 event
- Fields: unit_id, unit_type (String), building_id, team, position

## Decisions Made

1. **Fixed 50-tick default for all unit production**
   - Unit-specific build times not yet in balance.ron
   - Can be added later without breaking changes
   - Alternative considered: Add build_time to UnitBalanceConfig immediately (deferred for simplicity)

2. **Clockwise spiral search for adjacent spawning**
   - Deterministic scan order: top row (L→R), right column (T→B), bottom row (R→L), left column (B→T)
   - Ensures reproducibility across platforms
   - Alternative considered: Random adjacent cell (non-deterministic)

3. **NextUnitId resource with per-team counters starting at 11**
   - Avoids collision with initial 11 units (5 combat + 6 workers) per team
   - Simple per-team increment
   - Alternative considered: Global counter (would cause team-dependent IDs)

4. **Build action handler extracts config data before spawning**
   - Avoids borrow checker issues by dropping balance/map references before mutating world
   - Pattern: extract needed data in scope, drop immutable borrows, then mutate
   - Alternative considered: Clone entire balance config (wasteful)

## Test Coverage

**Unit tests** (src/systems/production.rs)
- `test_production_timer_decrements`: Timer counts down correctly
- `test_production_starts_when_timer_none`: Timer initialized from balance config
- `test_unit_spawns_when_timer_reaches_zero`: Unit spawned adjacent to building
- `test_production_blocked_if_no_adjacent_walkable`: Retries next tick if blocked
- `test_queue_is_fifo`: First queued = first produced
- `test_find_adjacent_walkable_cell_clockwise_order`: Returns top-left corner first

**Integration tests** (src/simulation/tick.rs)
- `test_building_construction_end_to_end`: Full construction cycle
- `test_building_destruction_clears_map`: Footprint cleanup
- `test_production_spawns_unit`: End-to-end production

**Test results:** 158 tests passing (up from 149, added 9 tests)

## Technical Implementation

### Adjacent Spawning Algorithm

```
find_adjacent_walkable_cell(map, building_x, building_y, footprint_width, footprint_height):
  1. Top row: scan y=building_y-1, x from (building_x-1) to (building_x+footprint_width)
  2. Right column: scan x=building_x+footprint_width, y from (building_y-1) to (building_y+footprint_height)
  3. Bottom row: scan y=building_y+footprint_height, x from (building_x+footprint_width) to (building_x-1) in reverse
  4. Left column: scan x=building_x-1, y from (building_y+footprint_height) to (building_y-1) in reverse
  Return first walkable cell, or None if all blocked
```

### Production Timer State Machine

```
None → Some(50)  // Start production (50 ticks default)
Some(n) → Some(n-1)  // Countdown each tick
Some(0) → spawn unit, remove from queue, reset to None  // Complete production
Some(0) → Some(0)  // If no adjacent walkable cell, stay at 0 and retry next tick
```

### Borrow Checker Pattern (orchestrator)

```rust
// BEFORE (borrow error):
let balance = world.get_resource::<BalanceConfig>().unwrap().clone();
validate_build_action(..., world, &balance, ...)?;  // ERROR: world borrowed mutably while balance immutable borrow exists

// AFTER (correct):
let (build_time, max_hp, ...) = {
    let balance = world.get_resource::<BalanceConfig>().unwrap();
    (config.stats.build_time, config.stats.max_health, ...)
};  // Drop immutable borrow here
// Now can mutate world freely
world.spawn(...);
```

## Deviations from Plan

None - plan executed exactly as written.

## Known Issues & Future Work

**Limitations:**
- Fixed 50-tick production time for all units (not unit-specific yet)
- Simple building ID allocation (count of existing buildings) - no ID reuse after despawn
- Worker/combat unit distinction hardcoded in validate_produce_action - should use balance config

**Phase 10 readiness:**
- Production system ready for unit-specific build times (just add to balance.ron)
- Unit-to-building production mapping ready for refinement (currently: TownHall→Worker, others→any combat)
- NextUnitId counters ready for dynamic unit spawning

**No blockers for Phase 10**

## Artifacts

### Created
- `src/systems/production.rs` (545 lines) - production_system, NextUnitId resource, adjacent spawning algorithm, 6 unit tests

### Modified
- `src/systems/mod.rs` - added `pub mod production;`
- `src/types/event.rs` - added UnitProduced event (LOD1)
- `src/server/validation.rs` - added validate_produce_action and validate_cancel_build
- `src/server/orchestrator.rs` - added Build/Produce/CancelBuild action handlers in apply_single_action
- `src/simulation/tick.rs` - added Phase 9 systems to schedule, added 3 integration tests
- `src/simulation/setup.rs` - added NextUnitId resource initialization

### Commits
- `dbe74aa` feat(09-04): implement production system and action handlers
- `85888d4` feat(09-04): wire Phase 9 systems into tick schedule

## Performance Notes

- Production system uses sorted iteration (BTreeMap by BuildingId) for determinism - O(n log n) overhead acceptable for small building counts
- Adjacent spawning is O(perimeter) = O(width + height), typically 10-20 cells - negligible
- NextUnitId allocation is O(1)

## Backward Compatibility

✅ All v1.0 systems still functional
✅ All Phase 8 economy systems still functional
✅ All existing 149 tests still pass
✅ Phase 9 systems integrate cleanly without conflicts

---

**Status:** ✅ COMPLETE
**Next:** Phase 10 (Unit Roles & Abilities)
**Builds on:** Phase 9 Plans 01-03 (buildings, validation, construction)
**Enables:** Phase 10 unit production, Phase 11 advanced unit types
