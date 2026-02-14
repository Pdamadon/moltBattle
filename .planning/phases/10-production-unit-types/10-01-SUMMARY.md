---
phase: 10-production-unit-types
plan: 01
subsystem: unit-types
tags: [unit-types, armor-class, damage-type, balance-config, unit-stats]

# Dependency graph
requires:
  - phase: 09-buildings-construction
    provides: Production system with fixed 50-tick build times
provides:
  - 8 unit types (Worker, Marine, Marauder, Tank, Firebat, Scout, Disruptor, Sniper)
  - ArmorClass enum (Light/Armored) with armor_class() method
  - DamageType enum (Normal/Concussive/Explosive/Fire/Piercing) with damage_type() method
  - Unit-specific build times in balance.ron (80-300 ticks)
  - Building produces field mapping buildings to unit types
affects: [10-02-supply-management, 10-03-production-validation, 11-abilities, 12-combat-bonuses]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Unit types with armor_class() and damage_type() methods for combat bonuses"
    - "Building produces field for validation of unit production"
    - "Unit-specific build_time in balance.ron"

key-files:
  created: []
  modified:
    - src/components/unit.rs
    - data/balance.ron
    - src/resources/balance.rs
    - src/server/validation.rs
    - src/systems/production.rs
    - src/simulation/setup.rs
    - src/server/orchestrator.rs
    - src/server/observation.rs
    - src/replay/snapshot.rs
    - src/components/building.rs
    - src/simulation/tick.rs
    - src/systems/combat.rs

key-decisions:
  - "Replaced v1.0 Skirmisher with v2.0 Marine (PRD unit type change)"
  - "Worker has attack stats (Atk=5, Range=1) - can fight but weak"
  - "ArmorClass: Light (Worker/Marine/Scout/Disruptor/Sniper), Armored (Marauder/Tank/Firebat)"
  - "DamageType: Normal (Worker/Marine/Scout), Concussive (Marauder), Explosive (Tank/Disruptor), Fire (Firebat), Piercing (Sniper)"
  - "Removed respawn_ticks field (v2.0: no free respawns)"
  - "Scout has best vision (10) among all units"

patterns-established:
  - "UnitType::armor_class() and UnitType::damage_type() methods for combat classification"
  - "balance.ron unit configs include build_time field"
  - "Building configs include produces Vec<String> field"

# Metrics
duration: 7min 32sec
completed: 2026-02-14
---

# Phase 10 Plan 01: Production Unit Types Summary

**8 unit types with armor/damage classification, unit-specific build times in balance.ron, and building-to-unit production mappings**

## Performance

- **Duration:** 7 min 32 sec
- **Started:** 2026-02-14T23:07:27Z
- **Completed:** 2026-02-14T23:15:00Z
- **Tasks:** 2
- **Files modified:** 12

## Accomplishments
- Expanded UnitType enum from 5 to 8 variants (replaced Skirmisher with Marine, added Marauder/Firebat/Sniper)
- Added ArmorClass (Light/Armored) and DamageType (Normal/Concussive/Explosive/Fire/Piercing) enums with classification methods
- Worker now has attack stats (Atk=5, Range=1) - can fight in melee
- All 8 unit types have PRD-accurate stats in balance.ron with unit-specific build times (80-300 ticks)
- Buildings have produces field mapping to unit types they can produce
- Removed respawn system entirely (v2.0: no free respawns)
- All 172 tests pass

## Task Commits

Each task was committed atomically:

1. **Task 1: Expand UnitType enum and add ArmorClass/DamageType** - `cccf223` (feat)
   - Replaced Skirmisher with Marine across entire codebase
   - Added ArmorClass and DamageType enums with methods
   - Updated all unit stats to PRD values
   - Worker gets attack stats (Atk=5, Range=1, Cooldown=10)
   - Removed respawn_ticks field from UnitStats
   - Removed respawn_system from tick schedule
   - Updated 8 source files + tests

2. **Task 2: Expand balance.ron with unit stats and building produces** - `1bb77db` (feat)
   - Added build_time to UnitStatsConfig, WorkerStatsConfig, BuildingStatsConfig
   - Added produces Vec<String> to BuildingStatsConfig
   - Replaced "Skirmisher" with "Marine" in balance.ron
   - Added Marine, Marauder, Firebat, Sniper configs with PRD stats
   - Added produces field to all 8 buildings
   - Fixed combat.rs test SimRng import

## Files Created/Modified
- `src/components/unit.rs` - UnitType enum (8 variants), ArmorClass/DamageType enums, armor_class()/damage_type() methods, updated stats() with PRD values
- `data/balance.ron` - All 8 unit configs with build_time, building produces fields
- `src/resources/balance.rs` - build_time in UnitStatsConfig/WorkerStatsConfig, produces in BuildingStatsConfig
- `src/server/validation.rs` - Updated unit type list for produce validation
- `src/systems/production.rs` - Parse all 8 unit types
- `src/simulation/setup.rs` - Replace Skirmisher with Marine in initial spawns
- `src/server/orchestrator.rs` - Map all 8 unit types to lowercase strings
- `src/server/observation.rs` - Map all 8 unit types to lowercase strings
- `src/replay/snapshot.rs` - Updated unit type ID mapping (0-7 for 8 types)
- `src/components/building.rs` - Updated test data to use Marine
- `src/simulation/tick.rs` - Removed respawn_system from schedule
- `src/systems/combat.rs` - Fixed SimRng import for tests

## Decisions Made

1. **Replaced Skirmisher with Marine** - v1.0 -> v2.0 PRD transition, renamed everywhere
2. **Worker has attack stats** - Atk=5, Range=1, Cooldown=10 per PRD, combat system already handles Workers with Health+AttackState
3. **ArmorClass Light vs Armored** - Light (Worker/Marine/Scout/Disruptor/Sniper), Armored (Marauder/Tank/Firebat)
4. **DamageType classification** - Normal (Worker/Marine/Scout), Concussive (Marauder), Explosive (Tank/Disruptor), Fire (Firebat), Piercing (Sniper)
5. **Removed respawn_ticks** - v2.0 has no free respawns, removed field and system entirely
6. **Scout best vision** - Vision=10 (best of all units) per PRD
7. **Unit-specific build times** - Worker=100, Marine=120, Marauder=180, Tank=250, Firebat=200, Scout=80, Disruptor=300, Sniper=220 (all in ticks at 10Hz)
8. **Building produces field** - TownHall->Worker, Barracks->[Marine,Marauder,Scout], Armory->[Tank,Firebat], TechLab->[Disruptor,Sniper]

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Removed respawn_system from tick schedule**
- **Found during:** Task 1 (cargo build after removing respawn_ticks)
- **Issue:** tick.rs imported and called respawn_system which no longer exists (v2.0 has no respawns)
- **Fix:** Removed respawn_system import and system call from tick schedule, adjusted system ordering (capture_system.after(death_system) instead of after(respawn_system))
- **Files modified:** src/simulation/tick.rs
- **Verification:** cargo build succeeds, all tests pass
- **Committed in:** cccf223 (Task 1 commit)

**2. [Rule 3 - Blocking] Fixed SimRng import in combat.rs tests**
- **Found during:** Task 2 (cargo test after balance.ron changes)
- **Issue:** combat.rs test used SimRng but import was removed/commented out
- **Fix:** Added `use crate::simulation::rng::SimRng;` to combat.rs imports
- **Files modified:** src/systems/combat.rs
- **Verification:** All 172 tests pass
- **Committed in:** 1bb77db (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both auto-fixes necessary to unblock compilation after removing respawn system. No scope creep.

## Issues Encountered
None - plan executed smoothly with only expected blocking issues from removing deprecated respawn system.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All 8 unit types defined with armor/damage classification
- Unit-specific build times ready for production system to use (replacing fixed 50-tick default)
- Building produces field ready for validation refinement (10-03)
- ArmorClass and DamageType ready for combat bonus implementation (Phase 12)
- No blockers

---
*Phase: 10-production-unit-types*
*Completed: 2026-02-14*
