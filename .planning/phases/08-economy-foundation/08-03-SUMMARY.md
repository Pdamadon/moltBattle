---
phase: 08-economy-foundation
plan: 03
subsystem: economy
tags: [bevy_ecs, worker_ai, state_machine, pathfinding, resource_harvesting]

# Dependency graph
requires:
  - phase: 08-01
    provides: BalanceConfig with worker stats, harvest durations, resource node configs
  - phase: 08-02
    provides: Worker, HarvestState, CarriedCargo, MineralPatch, GasGeyser, TownHall, TeamResources, EventLog
provides:
  - Worker AI state machine handling full harvest loop (Idle -> MoveToResource -> Harvesting -> MoveToTownHall -> Depositing -> Idle)
  - Depletion system for mineral patches with event emission
  - Worker reassignment system for depleted resource handling
  - Saturation-aware resource assignment (prefers under-saturated patches)
  - Gas geyser refinery requirement enforcement
affects: [09-base-building, map-initialization]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - State machine pattern for worker AI (all transitions in single system)
    - Manhattan distance for resource selection
    - Entity-based targeting with runtime validation
    - Saturation-aware resource assignment (optimal vs max workers)
    - Event emission for LOD0 (harvest/deposit) and LOD1 (depletion/reassignment)

key-files:
  created:
    - src/systems/worker_ai.rs
    - src/systems/economy.rs
  modified:
    - src/systems/mod.rs
    - src/components/economy.rs

key-decisions:
  - "Single monolithic system for worker AI (all 5 state transitions) avoids ordering issues"
  - "Saturation preference via two-tier sorting: under-optimal patches first, then by distance"
  - "depleted flag on MineralPatch prevents duplicate depletion events"
  - "Workers lose cargo if TownHall destroyed (no orphaned resources)"
  - "Gas geysers filterable via refinery_built boolean (not separate component query)"

patterns-established:
  - "State machines in ECS: match on current state, mutate to next state, use Commands for component changes"
  - "Resource selection: collect candidates, filter by availability, sort by saturation tier + distance"
  - "Event emission: LOD0 for fine-grained (harvest/deposit), LOD1 for notable (depletion/reassignment)"

# Metrics
duration: 5.5min
completed: 2026-02-14
---

# Phase 08 Plan 03: Worker AI and Economy Systems Summary

**Worker AI state machine with saturation-aware resource assignment, mineral depletion detection, and automatic worker reassignment**

## Performance

- **Duration:** 5.5 min
- **Started:** 2026-02-14T20:33:38Z
- **Completed:** 2026-02-14T20:39:07Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments

- Full worker harvest loop implemented: Idle -> find resource -> move -> harvest -> return -> deposit -> loop
- Saturation-aware mineral patch assignment (prefers patches with assigned_workers < optimal_workers)
- Gas geyser refinery requirement enforced (workers skip geysers without refinery_built)
- Mineral depletion detection with MineralPatchDepleted event emission (LOD1)
- Worker reassignment from depleted patches to Idle state with WorkerReassigned events
- 7 comprehensive tests verifying state transitions, saturation logic, refinery gates, depletion, and reassignment

## Task Commits

Each task was committed atomically:

1. **Task 1: Implement worker AI state machine system** - `490f410` (feat)
   - Worker AI system with 5 state transitions
   - Saturation-aware resource assignment
   - Helper functions for resource selection and pathfinding
   - 3 tests: idle worker finds patch, gas requires refinery, harvest and deposit loop

2. **Task 2: Implement depletion and reassignment systems** - `cd98a13` (feat)
   - Depletion system detecting and marking depleted patches
   - Worker reassignment system for depleted resource handling
   - 4 tests: depletion event emission, no duplicates, reassignment from MoveToResource/Harvesting, non-depleted patches unchanged

**Warning fixes:** `644a4a0` (style)

## Files Created/Modified

- `src/systems/worker_ai.rs` - Worker AI state machine with 5 state handlers, resource selection helpers, Manhattan distance calculation
- `src/systems/economy.rs` - Depletion detection and worker reassignment systems
- `src/systems/mod.rs` - Added worker_ai and economy module exports
- `src/components/economy.rs` - Added depleted field to MineralPatch for event tracking

## Decisions Made

1. **Single monolithic worker_ai_system** - All 5 state transitions in one system to avoid complex scheduling and state consistency issues between multiple systems
2. **Two-tier saturation sorting** - Sort by (1) saturation tier (under-optimal first), (2) distance to ensure workers prefer unsaturated patches regardless of proximity
3. **depleted flag prevents duplicate events** - Set depleted=true when emitting MineralPatchDepleted to prevent re-emitting on subsequent ticks
4. **Workers lose cargo if TownHall destroyed** - Prevents orphaned resources, forces players to maintain base infrastructure
5. **Gas geysers use refinery_built boolean** - Simpler than separate component query for refinery presence, enables easy filtering in resource selection

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - implementation followed plan specification precisely.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for base building (Phase 9):**
- Worker AI complete and tested
- Resource income loop functional
- Depletion and reassignment working correctly

**Ready for map initialization (Phase 8 Plan 4):**
- Systems expect MineralPatch and GasGeyser entities with FixedPos components
- TownHall entities required for worker deposit targets
- Worker entities need Worker marker, HarvestState, CarriedCargo components

**Blockers/Concerns:**
- None - worker AI systems are self-contained and fully tested

---
*Phase: 08-economy-foundation*
*Completed: 2026-02-14*
