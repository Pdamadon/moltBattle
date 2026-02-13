---
phase: 01-deterministic-simulation-core
plan: 02
subsystem: core-data-structures
completed: 2026-02-13
duration: 3.1min
tags: [map, pathfinding, units, stats, ecs]

requires:
  - 01-01: Fixed-point math types (Pos, Vel, Hp, Dmg)
  - 01-01: UnitId and TeamId types

provides:
  - GameMap resource with A* pathfinding
  - UnitType enum with 4 balanced unit types
  - Unit stat table system
  - ECS components for unit lifecycle (Health, Alive, Dead, etc.)
  - spawn_unit() entity factory

affects:
  - 01-03: Movement system will use GameMap pathfinding
  - 01-04: Combat system will use unit stats and Health components
  - 01-05: Command execution will spawn units via spawn_unit()

tech-stack:
  added:
    - pathfinding: "4.14.0"
  patterns:
    - A* pathfinding with Manhattan distance heuristic
    - Stat lookup tables (not ECS components)
    - Marker components for state (Alive/Dead)

key-files:
  created:
    - src/resources/map.rs: GameMap with A* pathfinding
    - src/resources/mod.rs: Resources module
    - src/components/unit.rs: Unit types and components
    - src/components/mod.rs: Components module
  modified:
    - src/lib.rs: Added resources and components modules
    - src/math/position.rs: Added FixedVel::zero()

decisions:
  map-design:
    choice: "64x64 default grid, 4-directional movement, usize coordinates"
    rationale: "Integer grid coordinates separate from fixed-point world positions. 4-directional simplifies pathfinding and balancing."
    alternatives: "8-directional movement (rejected - too complex for initial balance)"

  unit-balance:
    choice: "Tank (slow/tanky), Skirmisher (ranged), Disruptor (burst), Scout (fast/vision)"
    rationale: "Classic RTS archetypes with clear tactical tradeoffs. Speed ranges 0.3-0.8 cells/tick create meaningful positioning decisions."
    alternatives: "More unit types (rejected - start simple, expand later)"

  stats-vs-components:
    choice: "Stats in lookup table, not ECS components"
    rationale: "Stats are immutable per type, not per entity. Reduces entity memory footprint and query overhead."
    alternatives: "Stats as components (rejected - unnecessary memory waste)"
---

# Phase 1 Plan 2: Game World and Unit Definitions Summary

**One-liner:** Grid-based map with A* pathfinding and 4 unit types (Tank, Skirmisher, Disruptor, Scout) with fixed-point stat tables.

## What Was Built

### GameMap Resource (src/resources/map.rs)
- 64x64 default grid with dynamic sizing support
- Flat Vec<bool> for walkable cells (y * width + x indexing)
- A* pathfinding via `pathfinding` crate
- 4-directional movement (no diagonals)
- Manhattan distance heuristic
- Obstacle support with `set_obstacle()`
- Helper methods: `neighbors()`, `is_walkable()`, `in_bounds()`

**Key design decision:** Grid uses `usize` coordinates (integers), separate from `FixedPos` world coordinates. This allows units to interpolate between grid cells using fixed-point positions while pathfinding operates on discrete tiles.

### Unit Type System (src/components/unit.rs)
Four balanced unit types with distinct tactical roles:

| Unit | HP | Speed | Damage | Range | Cooldown | Vision | Respawn |
|------|-----|-------|--------|-------|----------|--------|---------|
| **Tank** | 200 | 0.3 | 25 | 3 | 10t (1s) | 5 | 50t (5s) |
| **Skirmisher** | 100 | 0.6 | 15 | 5 | 7t (0.7s) | 6 | 40t (4s) |
| **Disruptor** | 120 | 0.4 | 35 | 4 | 15t (1.5s) | 4 | 60t (6s) |
| **Scout** | 80 | 0.8 | 10 | 3 | 5t (0.5s) | 8 | 30t (3s) |

Speed values are cells per tick at 10Hz. Tank moves 3 cells/second, Scout moves 8 cells/second.

**Balance philosophy:**
- Tank: Frontline anchor, absorbs damage, slow but persistent
- Skirmisher: Ranged harassment, kiting potential with 5-cell range
- Disruptor: Burst damage dealer, high cooldown creates timing windows
- Scout: Map control, vision dominance, fragile but fast respawn

### ECS Component Architecture
**Stat Lookup (not components):**
- `UnitStats` struct: Immutable stats per type (max_health, move_speed, attack_damage, etc.)
- `UnitType::stats()`: Returns stats for each type

**Entity Components:**
- `Unit`: Identifies unit type, ID, team
- `Health`: Tracks current and max HP
- `AttackState`: Cooldown timer
- `MovementTarget`: A* path and progress (optional, added when moving)
- `Alive`: Marker component (removed on death)
- `Dead`: Respawn timer (added on death)

**Entity factory:**
- `spawn_unit()`: Creates entity with all required components
- Units spawn at full health, zero velocity, no movement target (idle)

## Tests Written

### Map Tests (4 tests)
1. ✅ **test_path_open_grid**: Verifies A* finds optimal 18-step path on empty 10x10 grid
2. ✅ **test_path_around_obstacle**: Wall across middle forces path to go around
3. ✅ **test_path_blocked**: Fully enclosed destination returns None
4. ✅ **test_neighbors_corners**: Corner (2 neighbors), edge (3), center (4) validated

### Unit Tests (4 tests)
1. ✅ **test_unit_stats_exist**: All 4 types return non-zero stats
2. ✅ **test_tank_is_slowest**: Tank speed < all others
3. ✅ **test_scout_has_best_vision**: Scout vision > all others
4. ✅ **test_spawn_unit**: Full entity spawn with all components verified

**All 15 tests in codebase pass** (including tests from 01-01).

## Technical Constraints Maintained

✅ **Zero floats:** All stats use fixed-point types (Hp, Dmg, Vel, Pos)
- Speed: `Vel::from_num(0.3)` for fractional cells per tick
- Range: `Pos::from_num(3)` for fixed-point precision
- Health/Damage: `Hp::from_num(200)`, `Dmg::from_num(25)`

✅ **Zero HashMaps:** Verified with grep, no HashMap usage

✅ **Deterministic pathfinding:** `pathfinding` crate with stable iteration order

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added FixedVel::zero() method**
- **Found during:** Task 2 implementation
- **Issue:** spawn_unit() requires zero velocity initialization, but FixedVel lacked zero() constructor
- **Fix:** Added `FixedVel::zero()` method to `src/math/position.rs`
- **Files modified:** src/math/position.rs
- **Commit:** 9befa77 (included with Task 1)

**2. [Rule 3 - Blocking] Fixed Resource import path**
- **Found during:** Task 1 compilation
- **Issue:** `use bevy_ecs::system::Resource` incorrect, should be `bevy_ecs::prelude::Resource`
- **Fix:** Updated import to use prelude
- **Files modified:** src/resources/map.rs
- **Commit:** 9befa77 (fixed before first test run)

No other deviations. Plan executed as written.

## Integration Points

### Depends On (from 01-01)
- `Pos`, `Vel` types for unit speeds and attack ranges
- `Hp`, `Dmg` types for health and damage stats
- `FixedPos`, `FixedVel` components for unit positions
- `UnitId`, `TeamId` for unit identification

### Provides To Future Plans
- **01-03 (Movement):** Uses `GameMap::find_path()` for pathfinding, `MovementTarget` component
- **01-04 (Combat):** Uses `UnitStats` for damage/range, `Health` component, `AttackState` cooldown
- **01-05 (Commands):** Uses `spawn_unit()` to create units
- **01-06 (Objectives):** Uses unit positions and vision radius for control point logic
- **01-07 (Integration):** GameMap resource initialized at match start

## Next Phase Readiness

**Ready to proceed with 01-03 (Movement Systems).**

Movement implementation can immediately:
1. Query `GameMap` resource for pathfinding
2. Read `MovementTarget` component for current path
3. Update `FixedPos` based on `UnitStats.move_speed`
4. Use 4-directional neighbors for grid snapping

**No blockers.** Map and unit definitions are complete and tested.

## Commits

| Task | Commit | Message |
|------|--------|---------|
| 1 | 9befa77 | feat(01-02): build grid-based game map with A* pathfinding |
| 2 | 41f049b | feat(01-02): define 4 unit types with stat tables and ECS components |

**Files changed:** 7 files, 409 insertions
**Test coverage:** 8 new tests (4 map, 4 unit)
**Duration:** 3.1 minutes
