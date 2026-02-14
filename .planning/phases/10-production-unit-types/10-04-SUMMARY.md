---
phase: 10-production-unit-types
plan: 04
subsystem: production
tags: [rally-point, unit-production, auto-move, bevy-ecs, validation]

# Dependency graph
requires:
  - phase: 10-03
    provides: Supply-gated production with unit-specific build times and CancelProduction
provides:
  - RallyPoint component for production buildings
  - SetRallyPoint action with validation
  - Auto-move to rally point when units spawn
  - Full Phase 10 production system integration
affects: [Phase 11+ gameplay features, agent AI, strategic depth]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - Rally point applies MovementTarget on spawn
    - Single-waypoint path for rally point (units pathfind directly)
    - Building-targeted action validation pattern

key-files:
  created: []
  modified:
    - src/components/building.rs
    - src/server/protocol.rs
    - src/server/validation.rs
    - src/server/orchestrator.rs
    - src/systems/production.rs

key-decisions:
  - "Rally point can be set anywhere on map (not restricted to walkable tiles)"
  - "Single-waypoint path for rally points (units pathfind directly vs A* multi-waypoint)"
  - "Rally point only available on production buildings (TownHall, Barracks, Armory, TechLab)"

patterns-established:
  - "Rally point validation checks: ownership, completion, production capability, bounds"
  - "Production system queries optional RallyPoint, applies MovementTarget post-spawn"

# Metrics
duration: 5min
completed: 2026-02-14
---

# Phase 10 Plan 04: Rally Points Summary

**Rally points on production buildings enable spawned units to auto-move to designated positions, reducing agent micro-management**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-14T23:30:29Z
- **Completed:** 2026-02-14T23:35:14Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- RallyPoint component stores target position on production buildings
- SetRallyPoint action validated and handled in orchestrator
- Production system applies MovementTarget to spawned units when rally point set
- All Phase 10 features working together (supply, unit types, production, rally points)
- 181 tests passing (up from 179)

## Task Commits

Each task was committed atomically:

1. **Task 1: Add RallyPoint component and SetRallyPoint action** - `e773616` (feat)
   - RallyPoint component on production buildings
   - SetRallyPoint action in protocol
   - validate_set_rally_point function with bounds/ownership/building checks
   - SetRallyPoint handler in orchestrator
   - Tests: valid placement, non-production building, out of bounds

2. **Task 2: Production system applies rally point auto-move** - `0f00c69` (feat)
   - Updated production_system to query for RallyPoint
   - Insert MovementTarget on spawned units with single-waypoint path
   - Tests: unit moves to rally point when set, stays when not set

## Files Created/Modified
- `src/components/building.rs` - Added RallyPoint component
- `src/server/protocol.rs` - Added SetRallyPoint action variant
- `src/server/validation.rs` - Added validate_set_rally_point function and 3 tests
- `src/server/orchestrator.rs` - Added SetRallyPoint handler
- `src/systems/production.rs` - Updated to query RallyPoint and apply MovementTarget

## Decisions Made

**1. Rally point can be set anywhere on map (not restricted to walkable tiles)**
- **Rationale:** Units pathfind as close as possible to unreachable targets. This is more flexible than forcing walkable targets (e.g., rally behind mineral line, even if exactly blocked).
- **Implementation:** validate_set_rally_point only checks bounds, not walkable

**2. Single-waypoint path for rally points**
- **Rationale:** MovementTarget uses path Vec. For rally points, we use single-waypoint path [rally_position]. Units pathfind directly toward target. This is simpler than running A* at spawn time.
- **Pattern:** movement_system handles both A* multi-waypoint paths (Move command) and direct single-waypoint paths (rally point)

**3. Rally point only on production buildings**
- **Rationale:** Only production buildings (TownHall, Barracks, Armory, TechLab) spawn units. Non-production buildings (Turret, SupplyDepot, Watchtower, Refinery) cannot have rally points.
- **Validation:** BuildingType::can_produce() check in validate_set_rally_point

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

**Borrow checker issue in orchestrator.rs:**
- **Problem:** Cannot borrow `world` as mutable while holding immutable reference to `map` resource
- **Solution:** Extract map width/height, drop reference, create temporary GameMap for validation
- **Pattern:** For validation that needs both world and resource, either extract data first or create temporary resource instance

## Next Phase Readiness

**Phase 10 complete** - All production and unit type features integrated:
- ✅ 8 unit types with armor classes and damage types
- ✅ Supply system with permanent death
- ✅ Supply-gated production with unit-specific build times
- ✅ Rally points for auto-move after spawn
- ✅ 181 tests passing (all v1.0 + Phase 8-10 features)

**Ready for Phase 11** - Combat balance, unit abilities, and tactical gameplay

**No blockers** - All core production mechanics functional and tested

---
*Phase: 10-production-unit-types*
*Completed: 2026-02-14*
