---
phase: 13-map-expansion-terrain
plan: 02
subsystem: map
tags: [map-generation, terrain, pathfinding, expansion-sites, elevation, control-points]

# Dependency graph
requires:
  - phase: 13-01
    provides: Elevation system with get_elevation/set_elevation and ramp validation
provides:
  - 96x96 map with high ground bases, ramps, and cliff walls
  - 3-tier expansion system (main, natural, third) per team
  - Center terrain obstacles creating 3-lane layout
  - Repositioned control points and resource nodes for larger map
  - VP system updated to 1000 threshold with 1 VP/tick generation
affects: [13-03, 13-04, future-map-design, balance-tuning]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Symmetric map layout using mirror_x helper"
    - "Terrain obstacles with strategic gaps for choke points"
    - "High ground/low ground elevation with ramp connectors"

key-files:
  created: []
  modified:
    - src/simulation/setup.rs
    - src/resources/game_state.rs
    - src/systems/objectives.rs
    - src/systems/resources.rs
    - src/simulation/tick.rs

key-decisions:
  - "VP threshold increased to 1000 (from 500) for longer strategic gameplay on larger map"
  - "VP generation changed to 1/tick (from 1/10 ticks) to maintain capture incentive"
  - "3-tier expansion system: main (high ground), natural (low ground forward), third (off-axis)"
  - "2-tile-wide ramps at y=46..48 for main base access"
  - "Center rock formations create 3 lanes with gaps at y=44..52"

patterns-established:
  - "mirror_x helper: |x| 95 - x for symmetric positioning"
  - "Cliff walls surround high ground except at ramp openings"
  - "Town Halls remain walkable for mineral delivery (no obstacle marking)"

# Metrics
duration: 5min
completed: 2026-02-15
---

# Phase 13 Plan 02: Map Expansion & Terrain Summary

**96x96 map with high ground bases, 3-tier expansions, ramps, cliff walls, and 3-lane center layout**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-15T23:26:34Z
- **Completed:** 2026-02-15T23:32:28Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Expanded map from 64x64 to 96x96 with complete terrain system
- Created symmetric high ground main bases with 2-tile ramp access
- Implemented 3-tier expansion system (main, natural, third) for each team
- Repositioned control points to map center and resource nodes symmetrically
- Updated VP system: 1000 threshold, 1 VP/tick generation rate

## Task Commits

Each task was committed atomically:

1. **Task 1: Update VP system and control point/resource node positions** - `62d48fe` (feat)
2. **Task 2: Overhaul setup_match() for 96x96 map with terrain** - `f070f9a` (feat)

## Files Created/Modified
- `src/simulation/setup.rs` - 96x96 map generation with elevation, cliffs, ramps, expansions
- `src/resources/game_state.rs` - VP threshold 1000, updated comments
- `src/systems/objectives.rs` - CPs at (32,48), (48,48), (64,48); 1 VP/tick generation
- `src/systems/resources.rs` - Resource nodes repositioned for 96x96 map
- `src/simulation/tick.rs` - Tests updated for 36 mineral patches (3 expansions per team)

## Decisions Made
- **VP threshold 1000:** Larger map needs longer games for strategic depth
- **1 VP/tick generation:** Faster than old 1/10 ticks to maintain capture incentive
- **3-tier expansions:** Main (high ground, pre-built), natural (forward low ground), third (off-axis)
- **Ramp width 2 tiles:** Narrow choke for defensive advantage
- **Center 3-lane layout:** Rock formations at x=36 and x=60 with gaps create strategic lanes

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Removed Town Hall obstacle marking**
- **Found during:** Task 2 (test_economy_integration failure)
- **Issue:** Town Halls marked as obstacles prevented workers from returning minerals
- **Fix:** Removed set_obstacle calls for Town Hall positions, added comment explaining walkability requirement
- **Files modified:** src/simulation/setup.rs
- **Verification:** test_economy_integration passes, workers harvest successfully
- **Committed in:** f070f9a (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Bug fix essential for worker economy to function. No scope creep.

## Issues Encountered
None - execution was smooth. Initial test failure revealed Town Hall obstacle issue which was immediately fixed.

## Next Phase Readiness
- 96x96 map fully functional with elevation, expansions, and terrain features
- All 271 tests passing
- Ready for fog-of-war system (13-03) which will use elevation for vision blocking
- Ready for pathfinding improvements (13-04) which will leverage terrain choke points
- Control points positioned for strategic center-map contestation
- Expansion timing and balance may need tuning after playtesting

---
*Phase: 13-map-expansion-terrain*
*Completed: 2026-02-15*
