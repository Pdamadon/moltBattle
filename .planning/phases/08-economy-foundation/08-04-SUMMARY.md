---
phase: 08-economy-foundation
plan: 04
subsystem: economy
tags: [bevy_ecs, worker_ai, resource_harvesting, deterministic_systems]

# Dependency graph
requires:
  - phase: 08-01
    provides: BalanceConfig resource with starting conditions and resource node parameters
  - phase: 08-02
    provides: Economy components (Worker, HarvestState, MineralPatch, GasGeyser, TownHall, TeamResources)
  - phase: 08-03
    provides: Economy systems (worker_ai_system, depletion_system, worker_reassignment_system)
provides:
  - Match initialization spawns TownHalls, mineral patches, gas geysers, and workers
  - Economy systems integrated into tick schedule with deterministic ordering
  - Workers auto-harvest minerals from tick 1 without player commands
  - TeamResources loaded with starting conditions (100 minerals, 0 gas, 6 workers, 10 supply)
affects: [08-05-building-placement, 09-production-queue, 10-tech-tree]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Setup functions load BalanceConfig before spawning entities"
    - "Helper functions (spawn_workers) avoid duplication in entity spawning"
    - "Economy systems run after v1.0 systems, before win_check"

key-files:
  created: []
  modified:
    - src/simulation/setup.rs
    - src/simulation/tick.rs
    - src/systems/economy.rs
    - src/replay/snapshot.rs
    - tests/integration_agent.rs

key-decisions:
  - "TownHall positions: Team 0 at (5,32), Team 1 at (59,32)"
  - "Workers start at UnitId index 5 to avoid collisions with 5 combat units"
  - "Economy systems inserted after cooldown_tick_system, before win_check_system"
  - "BuildingId uses single u16 (not team+index like UnitId)"

patterns-established:
  - "Load and insert BalanceConfig as resource before entity spawning"
  - "Flush world after each spawn batch to ensure entity availability"
  - "Integration tests verify economic activity over tick ranges"

# Metrics
duration: 5min
completed: 2026-02-14
---

# Phase 08 Plan 04: Map Initialization Summary

**Workers auto-harvest minerals from tick 1, spawning 12 mineral patches, 2 gas geysers, 2 TownHalls, and 12 workers across both teams**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-14T21:15:24Z
- **Completed:** 2026-02-14T21:20:29Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Match setup spawns complete economy infrastructure (TownHalls, resources, workers)
- Workers begin auto-harvesting from tick 1 without player commands
- All v1.0 systems still function (combat, fog, objectives, tactics)
- Economy systems run in deterministic order each tick (worker_ai → depletion → reassignment)

## Task Commits

Each task was committed atomically:

1. **Task 1: Update match setup to spawn economy entities** - `9e55ee6` (feat)
2. **Task 2: Integrate economy systems into tick schedule** - `80f33d2` (feat)

**Additional fix:** `42399fe` (fix: integration test update for 11 units)

## Files Created/Modified
- `src/simulation/setup.rs` - Loads BalanceConfig, spawns TownHalls/MineralPatches/GasGeysers/Workers, adds spawn_workers() helper
- `src/simulation/tick.rs` - Integrates economy systems into schedule after cooldown_tick_system, adds integration tests
- `src/systems/economy.rs` - Added missing BalanceConfig import in tests
- `src/replay/snapshot.rs` - Updated unit count test (22 units: 10 combat + 12 workers)
- `tests/integration_agent.rs` - Updated MatchStart assertion (11 units per team)

## Decisions Made
- **TownHall positions:** Team 0 at (5,32), Team 1 at (59,32) for symmetry on 64x64 map
- **Mineral patch layout:** 6 patches per team in arc pattern around TownHall
- **Worker UnitId indexing:** Start at index 5 (after 5 combat units) to avoid ID collisions
- **System ordering:** Economy systems run after v1.0 systems (cooldown_tick_system) but before win_check_system
- **BuildingId convention:** Single u16 ID (not team+index pattern), discovered during implementation

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added missing BalanceConfig import in economy.rs tests**
- **Found during:** Task 1 (running cargo test)
- **Issue:** economy.rs test helper setup_test_world() used BalanceConfig without importing it
- **Fix:** Added `use crate::resources::balance::BalanceConfig;` in test module
- **Files modified:** src/systems/economy.rs
- **Verification:** cargo test passes
- **Committed in:** 9e55ee6 (Task 1 commit)

**2. [Rule 1 - Bug] Fixed BuildingId::new() call signature**
- **Found during:** Task 1 (cargo check)
- **Issue:** BuildingId::new() takes 1 arg (u16) not 2 args (team, index)
- **Fix:** Changed BuildingId::new(0, 0) → BuildingId::new(0) and BuildingId::new(1, 0) → BuildingId::new(1)
- **Files modified:** src/simulation/setup.rs
- **Verification:** cargo check passes
- **Committed in:** 9e55ee6 (Task 1 commit)

**3. [Rule 1 - Bug] Fixed test expecting 10 units instead of 22**
- **Found during:** Task 2 (cargo test)
- **Issue:** replay::snapshot::tests::test_unit_serialization expected 10 units (v1.0) but now spawns 22 (10 combat + 12 workers)
- **Fix:** Updated assertion to expect 22 units with explanatory comment
- **Files modified:** src/replay/snapshot.rs
- **Verification:** test passes
- **Committed in:** 80f33d2 (Task 2 commit)

**4. [Rule 1 - Bug] Fixed integration test expecting 5 units instead of 11**
- **Found during:** Task 2 (cargo test full suite)
- **Issue:** test_two_agents_queue_and_match expected 5 units per team (v1.0 combat) but MatchStart now sends 11 (5 combat + 6 workers)
- **Fix:** Updated assertion to expect 11 units with explanatory comment
- **Files modified:** tests/integration_agent.rs
- **Verification:** integration tests pass
- **Committed in:** 42399fe (fix commit)

---

**Total deviations:** 4 auto-fixed (1 missing critical, 3 bugs)
**Impact on plan:** All auto-fixes necessary for compilation and test correctness. No scope creep.

## Issues Encountered
- BuildingId uses single u16 instead of (team, index) tuple like UnitId - discovered during implementation, adjusted spawning code accordingly
- Multiple tests hardcoded v1.0 unit counts (10 combat units) - systematically updated to v2.0 counts (10 combat + 12 workers)

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness

**Ready for Phase 8 completion:**
- All economy foundation requirements met (ECON-01 through ECON-07)
- Workers auto-harvest minerals from tick 1
- Mineral patches deplete over time
- Workers auto-reassign when patches deplete
- Match starts with correct initial conditions (100 minerals, 0 gas, 6 workers, 1 TH)

**Next Phase 9 prerequisites:**
- Building placement will need TownHall entity queries (now available)
- Production queue will need TeamResources for cost checking (now available)
- Refinery construction will need GasGeyser entity references (now available)

**No blockers.**

**Testing coverage:**
- Integration tests verify mineral income over 100 ticks
- Integration tests verify mineral depletion over 1000 ticks
- All 116 lib tests + 5 determinism tests + 3 integration tests pass (124 total)

---
*Phase: 08-economy-foundation*
*Completed: 2026-02-14*
