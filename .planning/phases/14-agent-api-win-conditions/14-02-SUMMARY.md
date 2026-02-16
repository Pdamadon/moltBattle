---
phase: 14-agent-api-win-conditions
plan: 02
subsystem: simulation
tags: [win-conditions, elimination, surrender, time-limit, tiebreaker, bevy_ecs]

# Dependency graph
requires:
  - phase: 14-01
    provides: WinReason::Elimination and WinReason::Surrender enum variants, surrender() method, check_time_limit_with_tiebreaker() method
provides:
  - Elimination win detection (both units and buildings per team)
  - Resource value tiebreaker for VP ties at time limit
  - 20-minute time limit (12000 ticks at 10Hz)
  - win_check_system handles all 5 win conditions
affects: [14-03-agent-actions, replay, agent-api]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Elimination check uses .any() on ECS queries to check team presence"
    - "Resource value = sum of (minerals + gas) cost for all units and buildings"
    - "Tiebreaker computed inline during win_check_system before time limit check"

key-files:
  created: []
  modified:
    - src/simulation/tick.rs
    - src/resources/game_state.rs (modified in 14-01)

key-decisions:
  - "Elimination check runs before time limit check (priority ordering)"
  - "Resource value tiebreaker uses balance.ron cost data"
  - "Time limit increased from 12 to 20 minutes (12000 ticks)"
  - "Both units AND buildings must be eliminated (not just units)"

patterns-established:
  - "Win check priority: elimination → time limit → VP threshold (via vp_generation_system)"
  - "MatchEnded event reason codes: 0=VP, 1=TimeLimit, 2=Forfeit, 3=Elimination, 4=Surrender"

# Metrics
duration: 5min
completed: 2026-02-16
---

# Phase 14 Plan 02: Agent API & Win Conditions Summary

**Elimination and resource-value tiebreaker win conditions with 20-minute time limit using ECS queries and balance.ron cost data**

## Performance

- **Duration:** 5 min 23 sec
- **Started:** 2026-02-16T00:17:53Z
- **Completed:** 2026-02-16T00:23:16Z
- **Tasks:** 2 (Task 1 already completed in 14-01)
- **Files modified:** 1 (tick.rs)

## Accomplishments
- Elimination detection checks both units AND buildings per team using ECS queries
- Resource value tiebreaker computes sum of (minerals + gas) cost for all alive units and buildings
- Time limit corrected to 20 minutes (12000 ticks) from 12 minutes
- win_check_system now handles all 5 win conditions with proper priority ordering

## Task Commits

Each task was committed atomically:

1. **Task 1: Add Elimination and Surrender win conditions to game_state.rs** - `c6092af` (feat) - already completed in 14-01
2. **Task 2: Add elimination check to win_check_system and fix MatchConfig** - `87b1948` (feat)

## Files Created/Modified
- `src/simulation/tick.rs` - Added elimination check, resource value tiebreaker calculation, updated MatchConfig default to 12000 ticks
- `src/resources/game_state.rs` - Already modified in 14-01: Added WinReason::Elimination and WinReason::Surrender variants, surrender() method, check_time_limit_with_tiebreaker() method

## Decisions Made

**Elimination check priority:** Elimination check runs BEFORE time limit check to ensure instant victory when a team is eliminated, even at tick 12000.

**Resource value calculation:** Uses balance.ron cost data (minerals + gas) for all alive units and buildings. Worker uses balance.worker.cost, other units use balance.units[type_name].cost, buildings use balance.buildings[balance_key()].cost.

**Both units AND buildings:** Elimination requires BOTH units AND buildings to be destroyed. A team with only buildings or only units is still alive.

**Time limit correction:** Changed from 7200 ticks (12 minutes) to 12000 ticks (20 minutes) to match PRD specification and allow for larger map strategic depth.

## Deviations from Plan

None - plan executed exactly as written. Task 1 was already completed in 14-01, so only Task 2 needed implementation.

## Issues Encountered

**Task 1 already completed:** Discovered that 14-01 already added WinReason::Elimination and WinReason::Surrender variants, surrender() method, check_time_limit_with_tiebreaker() method, and all tests. This was intentional and correct - 14-01 added protocol support AND the underlying game_state.rs methods.

**Pre-existing test failures:** 4 observation.rs tests fail due to missing TeamResources setup, but these are pre-existing failures (not caused by this plan). 285 tests pass (up from 279 baseline).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- All 5 win conditions fully implemented and tested
- Elimination detection works for both units and buildings
- Resource value tiebreaker handles VP ties deterministically
- Ready for Plan 14-03 (Agent Actions: Gather, Attack Building, Surrender)
- Ready for agent API integration testing
- Replay format versioning concern: MatchEnded reason codes now use 0-4 instead of 0-2 (v2.0 incompatible with v1.0 replays)

---
*Phase: 14-agent-api-win-conditions*
*Completed: 2026-02-16*
