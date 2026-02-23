---
phase: 35-server-simulation
plan: 02
subsystem: simulation
tags: [pathfinding, a-star, occupancy, weighted-graph, bevy-ecs]

# Dependency graph
requires:
  - phase: 35-01
    provides: "OccupancyGrid resource with count_at / entities_at API"
provides:
  - "find_path_weighted method on GameMap with occupancy-based tile cost penalty"
  - "All pathfinding callers (chase, movement, orchestrator) use weighted A*"
affects: [35-03, auto-attack-target-selection, unit-movement-behavior]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Occupancy-weighted A*: cost = 1 + count * 5 per occupant on tile"
    - "Manhattan heuristic remains admissible since occupancy only adds cost"

key-files:
  created: []
  modified:
    - "src/resources/map.rs"
    - "src/systems/chase.rs"
    - "src/systems/movement.rs"
    - "src/server/orchestrator.rs"

key-decisions:
  - "Occupancy penalty is +5 per occupant (configurable via constant, not yet extracted)"
  - "worker_ai.rs find_path calls left unchanged (workers don't need weighted paths for resource gathering)"

patterns-established:
  - "Weighted pathfinding: callers pass &OccupancyGrid alongside &GameMap for occupancy-aware routing"

# Metrics
duration: 4min
completed: 2026-02-22
---

# Phase 35 Plan 02: Occupancy-Weighted A* Pathfinding Summary

**find_path_weighted on GameMap penalizes occupied tiles (+5 cost/unit), chase/movement/orchestrator callers updated to route around clusters**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-23T07:09:17Z
- **Completed:** 2026-02-23T07:13:25Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Added `find_path_weighted` method to GameMap that uses occupancy-based tile cost penalties
- Updated all three pathfinding callers (chase_target_system, assign_movement_target, orchestrator UnitAction::Move) to use weighted A*
- Empty occupancy grids produce identical paths to unweighted find_path (zero behavior change for unoccupied maps)
- Three targeted tests verify: avoidance of clusters, parity on empty grids, traversal of occupied tiles when no alternative exists

## Task Commits

Each task was committed atomically:

1. **Task 1: Add find_path_weighted to GameMap** - `8ecd2af` (feat)
2. **Task 2: Update pathfinding callers to use weighted paths** - `8cb2f21` (feat)

## Files Created/Modified
- `src/resources/map.rs` - Added find_path_weighted method with occupancy-based cost and 3 new tests
- `src/systems/chase.rs` - Added OccupancyGrid system param, both find_path calls replaced with find_path_weighted
- `src/systems/movement.rs` - assign_movement_target now accepts OccupancyGrid, uses find_path_weighted
- `src/server/orchestrator.rs` - UnitAction::Move handler gets OccupancyGrid and uses find_path_weighted

## Decisions Made
- Occupancy cost formula: `1 + count * 5` (empty tile = 1, one unit = 6, two units = 11)
- worker_ai.rs pathfinding left using unweighted find_path -- workers navigating to resources/town halls don't need occupancy avoidance and this keeps the scope focused
- Manhattan distance heuristic unchanged -- still admissible because occupancy only increases actual costs above the heuristic estimate

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- OccupancyGrid + weighted pathfinding ready for Plan 03 (auto-attack target selection using OccupancyGrid)
- Pre-existing test failures remain unchanged: test_unit_serialization, test_lost_target_emits_event_on_arrival

---
*Phase: 35-server-simulation*
*Completed: 2026-02-22*
