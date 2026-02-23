---
phase: 36-protocol-extensions
plan: 01
subsystem: protocol
tags: [serde, f32, visibility-grid, observation, FixedVel, backward-compat]

# Dependency graph
requires:
  - phase: 35-server-simulation
    provides: "FixedVel component on all units, VisibilityGrid resource per team"
provides:
  - "vx/vy f32 fields on UnitSnapshot (derived from FixedVel)"
  - "visibility_grid flat u8 array on Observe (derived from VisibilityGrid)"
  - "as_u8_vec() accessor on VisibilityGrid"
  - "Backward-compatible serde(default) on all new fields"
affects:
  - 37-viewer (needs vx/vy for unit rotation/facing)
  - 38-fog-of-war (needs visibility_grid for fog rendering)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "serde(default) for backward-compatible protocol extension"
    - "FixedVel-to-f32 conversion in observation builder"
    - "Bool-grid-to-u8-vec accessor pattern"

key-files:
  created: []
  modified:
    - src/resources/visibility.rs
    - src/server/protocol.rs
    - src/server/observation.rs

key-decisions:
  - "vx/vy represent actual movement velocity (0.0 when stationary); facing direction is viewer logic (Phase 37)"
  - "Dead units report vx=0.0, vy=0.0 to prevent stale velocity data"
  - "Full-view (team=255) returns empty visibility_grid vec"
  - "Reused existing team_grid clone for as_u8_vec() call (no extra clone)"

patterns-established:
  - "Protocol extension via serde(default): add fields with defaults, old clients unaffected"

# Metrics
duration: 4min
completed: 2026-02-23
---

# Phase 36 Plan 01: Protocol Extensions Summary

**Added vx/vy velocity fields to UnitSnapshot and visibility_grid flat u8 array to Observe, with serde(default) backward compatibility**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-23T16:33:50Z
- **Completed:** 2026-02-23T16:38:09Z
- **Tasks:** 3
- **Files modified:** 3

## Accomplishments
- UnitSnapshot now includes vx/vy f32 fields derived from FixedVel component (zeroed for dead units)
- Observe message now includes visibility_grid as flat Vec<u8> (0=hidden, 1=visible, empty for full-view)
- VisibilityGrid has new as_u8_vec() public accessor for bool-to-u8 conversion
- All new fields use #[serde(default)] for full backward compatibility
- 5 new tests covering velocity, dead-unit zeroing, visibility grid, full-view empty grid, and backward compat deserialization

## Task Commits

Each task was committed atomically:

1. **Task 1: Add velocity fields to UnitSnapshot and visibility_grid to Observe** - `5a745bd` (feat)
2. **Task 2: Wire FixedVel and visibility grid into build_observation** - `a8a0d12` (feat)
3. **Task 3: Add tests for new protocol fields** - `31445c6` (test)

## Files Created/Modified
- `src/resources/visibility.rs` - Added as_u8_vec() accessor to VisibilityGrid
- `src/server/protocol.rs` - Added vx, vy to UnitSnapshot; visibility_grid to Observe; backward compat test
- `src/server/observation.rs` - Wired FixedVel reading and visibility grid extraction into build_observation; 4 new tests

## Decisions Made
- vx/vy represent actual movement velocity (0.0 when stationary) -- facing direction is viewer logic for Phase 37
- Dead units always report vx=0.0, vy=0.0 regardless of last FixedVel value
- Full-view (team=255) returns empty visibility_grid vec (spectator treats empty as "everything visible")
- Reused the already-cloned team_grid for as_u8_vec() (no second clone of VisibilityGrid)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Protocol now carries velocity and visibility data for downstream consumers
- Phase 37 (viewer) can use vx/vy for unit rotation and facing direction
- Phase 38 (fog-of-war) can use visibility_grid for fog rendering
- All pre-existing test failures remain unchanged (replay::snapshot, systems::chase)

---
*Phase: 36-protocol-extensions*
*Completed: 2026-02-23*
