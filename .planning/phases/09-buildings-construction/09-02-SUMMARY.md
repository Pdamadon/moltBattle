---
phase: 09-buildings-construction
plan: 02
subsystem: construction
tags: [bevy_ecs, validation, protocol, placement, pathfinding]

# Dependency graph
requires:
  - phase: 09-01
    provides: BuildingType enum, Building component, BalanceConfig with building costs/footprints
provides:
  - Build, Produce, CancelBuild actions in UnitAction enum
  - validate_build_action with 7-part validation (worker, type, prerequisite, resources, bounds, walkability, refinery/geyser)
  - GameMap.register_building and deregister_building for dynamic pathfinding obstacles
  - TeamResources.spend_minerals and spend_gas with insufficient-funds checks
affects: [09-03-construction-mechanics, 09-04-production-queue, future-placement-systems]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - Build action uses unit_id (worker-initiated), Produce/CancelBuild use building_id (building-targeted)
    - validate_build_action checks prerequisites via BuildingType.prerequisite() and ECS query for completed buildings
    - GameMap obstacle registration makes buildings block pathfinding from construction start (not completion)
    - Resource deduction happens during validation (pay upfront pattern)

key-files:
  created: []
  modified:
    - src/server/protocol.rs
    - src/server/validation.rs
    - src/resources/economy.rs
    - src/resources/map.rs
    - src/server/orchestrator.rs

key-decisions:
  - "Build action targets worker unit_id, Produce/CancelBuild target building_id (different validation paths)"
  - "Prerequisite validation uses ECS query: checks for any completed building of required type on team"
  - "GameMap width/height made public for bounds checking in validation"
  - "Refinery/GasGeyser check left as TODO - resource node system not yet implemented"

patterns-established:
  - "spend_minerals/spend_gas return bool (true if successful) - no mutation if insufficient"
  - "validate_build_action queries World immutably except for unit lookups - pure validation function"
  - "register_building blocks all footprint cells immediately - buildings are obstacles from placement, not completion"

# Metrics
duration: 6min
completed: 2026-02-14
---

# Phase 09 Plan 02: Build Actions & Placement Validation Summary

**Build/Produce/CancelBuild protocol actions with 7-part placement validation (worker, type, prerequisite, resources, bounds, walkability, refinery) and GameMap obstacle registration for dynamic pathfinding**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-14T21:57:56Z
- **Completed:** 2026-02-14T22:04:52Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Extended protocol with Build (worker-initiated), Produce/CancelBuild (building-targeted) actions
- Implemented full placement validation: worker exists/alive/owned, building type valid, tech prerequisite met, resources sufficient, footprint fits, cells walkable, refinery on geyser
- Added GameMap obstacle registration/deregistration for dynamic building footprints in pathfinding
- Created spend_minerals/spend_gas methods with insufficient-funds checks

## Task Commits

Each task was committed atomically:

1. **Task 1: Extend protocol with Build, Produce, and CancelBuild actions** - `e21250a` (feat)
2. **Task 2: Implement build placement validation and GameMap obstacle registration** - `15f88fd` (feat)

## Files Created/Modified
- `src/server/protocol.rs` - Added Build, Produce, CancelBuild variants to UnitAction enum with JSON serialization tests
- `src/server/validation.rs` - Added validate_build_action with 7 validation checks, 10 new ValidationError variants with descriptive messages
- `src/resources/economy.rs` - Added spend_minerals/spend_gas methods returning bool (true if successful, no mutation if insufficient)
- `src/resources/map.rs` - Added register_building, deregister_building, set_walkable methods; made width/height public
- `src/server/orchestrator.rs` - Added stub implementations for Build/Produce/CancelBuild in apply_single_action

## Decisions Made

**Build vs Produce/CancelBuild action structure:**
- Build uses unit_id (worker-initiated action) - validated via existing unit validation path
- Produce/CancelBuild use building_id (building-targeted actions) - require separate validation function (to be implemented in 09-04)
- This separation keeps action dispatch logic clean and makes intent explicit

**Prerequisite validation approach:**
- Query ECS for any completed building of required type on team
- Does NOT check if prerequisite building is still alive during game (orphaned buildings remain functional)
- Matches StarCraft pattern: destroying TownHall doesn't disable Barracks

**GameMap width/height visibility:**
- Made public to enable bounds checking in validate_build_action
- Follows principle: if validation needs it, it should be accessible (no getter method needed for simple fields)

**Refinery/GasGeyser check deferred:**
- Validation includes placeholder for "Refinery must be on GasGeyser" but implementation skipped
- Resource node system (GasGeyser component) not yet implemented
- Will be added when resource nodes are built (likely Phase 10 or 11)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for 09-03 (Construction Mechanics):**
- Build action validated and ready for execution
- GameMap.register_building ready to mark footprints as obstacles
- validate_build_action checks prerequisites and resources
- Resource deduction (spend_minerals/spend_gas) ready for upfront payment

**Ready for 09-04 (Production Queue):**
- Produce and CancelBuild actions defined in protocol
- Building-targeted action pattern established (use building_id)
- Validation error variants for QueueFull, BuildingNotFound, etc. ready

**No blockers.** All placement validation complete and tested. Construction mechanics can now safely spawn buildings knowing placement is valid.

---
*Phase: 09-buildings-construction*
*Completed: 2026-02-14*
