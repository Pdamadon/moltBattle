---
phase: 12-upgrades-tech
plan: 01
subsystem: upgrades
tags: [upgrades, research, balance, protocol, bevy_ecs, ron]

# Dependency graph
requires:
  - phase: 09-buildings-construction
    provides: Building component, BuildingType enum, protocol patterns
  - phase: 10-production-unit-types
    provides: Balance config infrastructure, resource tracking
provides:
  - TeamUpgrades resource tracking weapon/armor levels and ability unlocks per team
  - UpgradeType enum with 9 variants (WeaponLv1-3, ArmorLv1-3, StimPack, SiegeMode, Cloak)
  - Research action in UnitAction protocol enum
  - Upgrade costs and research times in balance.ron
affects: [12-02-research-system, 12-03-upgrade-effects, combat, abilities]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - Sequential upgrade validation (Lv2 requires Lv1 complete)
    - Building-specific upgrade mapping (Armory for weapon/armor, TechLab for abilities)
    - Research action follows Produce/CancelBuild pattern (building-targeted, not unit-targeted)

key-files:
  created:
    - src/resources/upgrades.rs
  modified:
    - data/balance.ron
    - src/resources/balance.rs
    - src/resources/mod.rs
    - src/server/protocol.rs
    - src/server/validation.rs
    - src/server/orchestrator.rs

key-decisions:
  - "UpgradeType enum with 9 variants covers all weapon/armor/ability upgrades"
  - "Sequential ordering enforced: WeaponLv2 requires weapon_level >= 1"
  - "Building-specific upgrades: Armory for weapon/armor, TechLab for abilities"
  - "Research action is building-targeted (no unit_id), follows Produce pattern"

patterns-established:
  - "TeamUpgrades resource: per-team arrays for weapon_level[2], armor_level[2], unlocked_*[2]"
  - "UpgradeState component: attached to buildings during research with ticks_remaining"
  - "can_research() validates sequential ordering and prevents duplicate research"
  - "Balance.ron upgrades section: weapon/armor arrays + abilities map"

# Metrics
duration: 4min
completed: 2026-02-15
---

# Phase 12 Plan 01: Upgrades & Tech Foundation Summary

**TeamUpgrades resource tracks per-team weapon/armor levels (0-3) and ability unlocks, UpgradeType enum with building validation, Research action in protocol, upgrade costs/times in balance.ron**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-15T02:33:53Z
- **Completed:** 2026-02-15T02:38:07Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments
- TeamUpgrades resource with per-team upgrade tracking (weapon_level, armor_level, unlocked abilities)
- UpgradeType enum with 9 variants and validation methods (is_valid_for_building, required_level, from_str)
- Research action added to protocol following Produce/CancelBuild building-targeted pattern
- Upgrade costs and research times data-driven from balance.ron
- Sequential ordering enforced: can't research Lv2 before Lv1

## Task Commits

Each task was committed atomically:

1. **Task 1: Create TeamUpgrades resource and UpgradeType enum with balance.ron data** - `02c6f73` (feat)
2. **Task 2: Add Research action to protocol** - `cdc37c6` (feat)

## Files Created/Modified
- `src/resources/upgrades.rs` - TeamUpgrades resource, UpgradeType enum, UpgradeState component
- `data/balance.ron` - Upgrades section with weapon/armor arrays and abilities map
- `src/resources/balance.rs` - UpgradeLevelConfig, AbilityResearchConfig, UpgradesConfig deserialization
- `src/resources/mod.rs` - Added upgrades module
- `src/server/protocol.rs` - Research action variant, JSON roundtrip test
- `src/server/validation.rs` - Research action validation (building-targeted, no unit_id)
- `src/server/orchestrator.rs` - Research action placeholder handler

## Decisions Made
- **Sequential upgrade ordering:** WeaponLv2 requires weapon_level >= 1, enforced by can_research() method
- **Building-specific upgrades:** Armory for weapon/armor (combat stats), TechLab for abilities (special powers)
- **Research action pattern:** Building-targeted (no unit_id), follows Produce/CancelBuild validation path
- **Balance data structure:** weapon/armor as arrays (3 levels), abilities as map (unique unlocks)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - straightforward implementation with clear requirements.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for Plan 02 (Research System):**
- TeamUpgrades resource tracks upgrade state
- UpgradeType enum defines all upgrade types with validation
- Research action exists in protocol
- Balance.ron contains all cost/time data
- UpgradeState component ready to attach to researching buildings

**Foundation complete:**
- 227 tests passing (up from 218)
- All data structures in place for research system implementation
- Protocol contract established for agents to initiate research

---
*Phase: 12-upgrades-tech*
*Completed: 2026-02-15*
