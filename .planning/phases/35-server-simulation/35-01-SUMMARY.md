---
phase: 35-server-simulation
plan: 01
subsystem: simulation
tags: [collision, occupancy-grid, determinism, fixed-point, bevy-ecs]

# Dependency graph
requires:
  - phase: v4.0 (movement, combat, fog systems)
    provides: movement_system, combat_system, fog_system in tick schedule; FixedPos, Unit, Alive components
provides:
  - OccupancyGrid resource (per-tick spatial hash of alive units by tile)
  - collision_separation_system (post-movement deterministic nudge)
  - rebuild_occupancy_grid_system (occupancy grid rebuild each tick)
affects: [35-02 (A* pathfinding will use OccupancyGrid), 35-03 (auto-attack target selection uses OccupancyGrid)]

# Tech tracking
tech-stack:
  added: []
  patterns: [spatial-hash occupancy grid, UnitId-sorted deterministic processing, displacement-capped collision]

key-files:
  created: [src/resources/occupancy.rs, src/systems/collision.rs]
  modified: [src/resources/mod.rs, src/systems/mod.rs, src/simulation/tick.rs, src/simulation/setup.rs]

key-decisions:
  - "collision_separation_system builds its own tile groups from query rather than reading OccupancyGrid (OccupancyGrid reserved for pathfinding/auto-attack)"
  - "Separation radius 0.8 tiles, displacement cap 0.5 tiles/tick"
  - "Exact overlap tiebreak: lower UnitId gets +x nudge, higher gets -x nudge"
  - "HashMap iteration order for tile groups is irrelevant because all entity processing is UnitId-sorted"

patterns-established:
  - "Spatial hash pattern: OccupancyGrid as per-tick rebuild resource for tile-based entity lookup"
  - "Collision nudge pattern: pairwise separation within tile groups, displacement accumulation, magnitude cap, walkability gate"

# Metrics
duration: 6min
completed: 2026-02-22
---

# Phase 35 Plan 01: Collision Separation Summary

**OccupancyGrid spatial hash + deterministic collision_separation_system nudging overlapping units apart post-movement, capped at 0.5 tiles/tick, respecting walkability**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-23T07:01:08Z
- **Completed:** 2026-02-23T07:07:00Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- OccupancyGrid resource with insert/query/clear API for per-tick spatial hashing
- collision_separation_system that deterministically nudges overlapping units apart (sorted by UnitId)
- Full schedule integration: fog -> rebuild_occupancy -> chase -> movement -> collision -> combat
- 6 new tests (1 occupancy, 4 collision, 1 schedule integration) all passing

## Task Commits

Each task was committed atomically:

1. **Task 1: Create OccupancyGrid resource** - `740e4b4` (feat)
2. **Task 2: Create collision_separation_system and integrate into schedule** - `79918b7` (feat)

## Files Created/Modified
- `src/resources/occupancy.rs` - OccupancyGrid resource with HashMap-based spatial hash
- `src/resources/mod.rs` - Added occupancy module registration
- `src/systems/collision.rs` - rebuild_occupancy_grid_system + collision_separation_system with 4 tests
- `src/systems/mod.rs` - Added collision module registration
- `src/simulation/tick.rs` - Integrated both systems into deterministic schedule chain, added schedule integration test
- `src/simulation/setup.rs` - Insert OccupancyGrid resource in setup_match

## Decisions Made
- collision_separation_system builds its own tile groups instead of reading OccupancyGrid -- keeps the two concerns separate (OccupancyGrid is for pathfinding/auto-attack in Plans 02/03)
- Separation radius set to 0.8 tiles (min_dist_sq = 0.64) -- wide enough to prevent visual stacking, tight enough to not interfere with adjacent-tile units
- Displacement cap of 0.5 tiles/tick prevents teleportation artifacts
- Exact-overlap tiebreak uses UnitId comparison (+x for lower, -x for higher) rather than RNG to preserve determinism

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Borrow conflict in walkability test (immutable GameMap borrow + mutable World query) -- resolved by collecting positions into Vec before accessing map resource.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- OccupancyGrid is rebuilt each tick and ready for Plan 02 (A* pathfinding with tile reservation)
- collision_separation_system runs after movement and before combat, maintaining deterministic ordering
- Pre-existing test failures remain unchanged (replay::snapshot::tests::test_unit_serialization, systems::chase::tests::test_lost_target_emits_event_on_arrival)

---
*Phase: 35-server-simulation*
*Completed: 2026-02-22*
