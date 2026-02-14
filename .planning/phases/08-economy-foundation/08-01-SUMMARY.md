---
phase: 08-economy-foundation
plan: 01
subsystem: balance
tags: [ron, serde, indexmap, data-driven, balance-config]

# Dependency graph
requires:
  - phase: v1.0
    provides: Core ECS infrastructure, fixed-point types, deterministic collections
provides:
  - Data-driven balance configuration system using RON files
  - BalanceConfig Bevy Resource with all unit, building, and economy values
  - Centralized balance.ron file for tuning without recompilation
affects: [08-02, 08-03, 08-04, economy, units, buildings, resources]

# Tech tracking
tech-stack:
  added: [ron 0.8.1]
  patterns: [Data-driven config with RON, IndexMap for deterministic iteration]

key-files:
  created:
    - data/balance.ron
    - src/resources/balance.rs
  modified:
    - Cargo.toml
    - src/resources/mod.rs

key-decisions:
  - "Use IndexMap (not HashMap) for deterministic iteration order in unit/building configs"
  - "Store movement speed as thousandths (u32) for precision without floats"
  - "Separate WorkerBalanceConfig from UnitBalanceConfig due to different stat structures"

patterns-established:
  - "Pattern 1: All balance values in external RON file, loaded at startup"
  - "Pattern 2: BalanceConfig::load() expects data/balance.ron, BalanceConfig::load_from(path) for tests"
  - "Pattern 3: IndexMap preserves insertion order for deterministic iteration"

# Metrics
duration: 2min
completed: 2026-02-14
---

# Phase 8 Plan 1: Balance Configuration Foundation Summary

**Data-driven balance system with RON config: 4 units (Tank, Skirmisher, Disruptor, Scout), 2 buildings, worker harvesting, and starting conditions (100 minerals, 6 workers)**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-14T20:23:25Z
- **Completed:** 2026-02-14T20:25:24Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Added ron crate and created complete BalanceConfig type hierarchy
- Created data/balance.ron with all Phase 8 balance values (units, buildings, resources, starting conditions)
- All numeric values externalized - balance tunable without code changes
- Test suite validates config loading and ECON-03, ECON-04, ECON-06, ECON-07, BAL-01, BAL-02 requirements

## Task Commits

Each task was committed atomically:

1. **Task 1: Add ron crate and create BalanceConfig types** - `9ad5465` (feat)
2. **Task 2: Create balance.ron data file with all Phase 8 values** - `fb65ec9` (feat)

## Files Created/Modified
- `Cargo.toml` - Added ron = "0.8.1" dependency
- `src/resources/balance.rs` - BalanceConfig Resource with all config structs (ResourceCost, UnitStatsConfig, WorkerStatsConfig, UnitBalanceConfig, WorkerBalanceConfig, MineralPatchConfig, GasGeyserConfig, ResourceNodeConfig, BuildingStatsConfig, BuildingBalanceConfig, StartingConditions)
- `src/resources/mod.rs` - Added pub mod balance
- `data/balance.ron` - Central balance configuration with Worker, Tank, Skirmisher, Disruptor, Scout, TownHall, Refinery configs and resource/starting values

## Decisions Made

1. **IndexMap over HashMap:** Used IndexMap for units and buildings maps to ensure deterministic iteration order (critical for replay consistency)
2. **Separate Worker stats:** WorkerStatsConfig is separate from UnitStatsConfig because workers have harvest mechanics (harvest_amount, harvest_duration, deposit_duration, gas_harvest_amount, gas_harvest_duration) instead of combat stats
3. **Movement speed as thousandths:** Stored move_speed as thousandths (u32) to maintain integer precision (500 = 0.5 tiles/sec) without floats
4. **Startup config location:** BalanceConfig::load() expects data/balance.ron by default, load_from(path) available for test flexibility

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for Phase 8 Plan 2 (Economy Resources):**
- BalanceConfig available as Bevy Resource
- Worker harvest rates defined (5 minerals per trip, 10 tick duration)
- Resource node configs defined (1500 minerals per patch, 2 optimal workers)
- Starting conditions defined (100 minerals, 0 gas)

**Ready for Phase 8 Plan 3 (Worker AI):**
- Worker stats available (move_speed_thousandths: 500, harvest_amount: 5, harvest_duration: 10)
- Harvest and deposit durations configured

**Ready for Phase 8 Plan 4 (Unit Production):**
- All unit costs defined in balance.ron (Tank: 150/50/3, Skirmisher: 75/0/1, etc.)
- Building costs defined (TownHall: 400/0/0, Refinery: 75/0/0)

**No blockers.** Balance values are conservative and can be tuned later without code changes.

---
*Phase: 08-economy-foundation*
*Completed: 2026-02-14*
