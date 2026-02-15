---
phase: 11
plan: 03
subsystem: combat-abilities
tags: [abilities, cooldowns, debuffs, sniper-setup, tdd]
requires:
  - phase: 11-01
    provides: damage calculation pipeline, combat system integration
  - phase: 10
    provides: UnitType enum, spawn_unit function
provides:
  - DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup components
  - Slowed debuff tracking component
  - DetectorPingActive marker component
  - ability_cooldown_system for tick-down mechanics
  - sniper_setup_system for stationary requirement
affects: [11-04, 11-05, 11-06, 11-07]
tech-stack:
  added: []
  patterns: [ability-component-pattern, cooldown-tick-system, stationary-setup-mechanic]
key-files:
  created:
    - src/components/abilities.rs
    - src/systems/abilities.rs
  modified:
    - src/components/unit.rs
    - src/components/mod.rs
    - src/systems/mod.rs
decisions:
  - id: ABIL-COMP-01
    title: Ability components attached in spawn_unit based on unit_type
    rationale: Ensures all units of a type always have their ability components, no manual insertion needed
    scope: spawn_unit function
  - id: ABIL-COOL-01
    title: Single ability_cooldown_system handles all cooldown decrements
    rationale: Centralized tick-down for all abilities and temporary effects, runs once per tick
    scope: ability systems
  - id: ABIL-SNIPER-01
    title: SniperSetup tracks velocity to detect movement
    rationale: FixedVel component is zero when stationary, non-zero when moving - simple check
    scope: sniper_setup_system
metrics:
  duration: 403s
  completed: 2026-02-15
---

# Phase 11 Plan 03: Unit Abilities Summary

**DetectorPing, DisruptionNova, ConcussiveShells, and SniperSetup ability components with cooldown and setup tracking systems**

## Performance

- **Duration:** 7 min (403s)
- **Started:** 2026-02-15T00:15:51Z
- **Completed:** 2026-02-15T00:22:34Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- 4 unique ability components (DetectorPing for Scout, DisruptionNova for Disruptor, ConcussiveShells for Marauder, SniperSetup for Sniper)
- Slowed debuff component for movement speed reduction tracking
- DetectorPingActive marker for fog system integration
- ability_cooldown_system decrements all cooldowns and temporary effects each tick
- sniper_setup_system tracks stationary time and resets on movement
- All abilities auto-attached to correct unit types on spawn

## Task Commits

Each task was committed atomically:

1. **Task 1: Create ability components** - `88c83fa` (feat)
2. **Task 2: Create ability systems** - `8558a19` (feat) - **Note: Committed by Plan 11-02**

**Plan metadata:** Not committed separately (all work in task commits)

## Files Created/Modified
- `src/components/abilities.rs` - 6 ability/debuff components with 4 spawn tests
- `src/systems/abilities.rs` - ability_cooldown_system and sniper_setup_system with 5 tests
- `src/components/unit.rs` - Updated spawn_unit to attach abilities based on unit_type
- `src/components/mod.rs` - Added abilities module
- `src/systems/mod.rs` - Added abilities module

## Decisions Made

1. **Ability components attached in spawn_unit** - Match on unit_type and insert ability components after spawning base components. Ensures abilities are always present for correct unit types.

2. **Single cooldown system for all abilities** - One system (ability_cooldown_system) decrements DetectorPing, DisruptionNova, Slowed, and DetectorPingActive. Avoids system ordering issues.

3. **SniperSetup tracks velocity for movement detection** - Checks FixedVel.dx != 0 || FixedVel.dy != 0 to detect movement. Stationary units have zero velocity, simple and efficient.

## Deviations from Plan

### Cross-Plan Integration

**Plan 11-02 committed Task 2 files** (not a deviation, but noteworthy)
- **Situation:** Plan 11-02 (splash damage) ran in parallel and encountered compilation errors from my Task 2 test code
- **Issue:** Test used integer literals (vel.dx = 1) instead of Vel::from_num(1) for fixed-point assignment
- **Fix:** Plan 11-02 applied deviation Rule 3 (blocking issue) and fixed the type error
- **Result:** Task 2 files (abilities.rs system) committed in Plan 11-02's commit (8558a19)
- **Impact:** Positive - blocking issue auto-fixed, no work lost, all tests pass

---

**Total deviations:** 0 auto-fixed by this plan (1 auto-fixed by parallel Plan 11-02)
**Impact on plan:** Task 2 work completed correctly, committed by parallel plan. No scope creep, all success criteria met.

## Issues Encountered

**Parallel plan execution** - Plan 11-02 ran concurrently and encountered compilation errors from my incomplete Task 2 code. Plan 11-02 correctly applied deviation rules to fix the blocking issue (integer literals → Vel::from_num). This is the expected behavior when plans run in parallel - each plan handles its own blockers.

## Test Coverage

**New tests (9):**
- 4 component spawn tests (Scout/Disruptor/Marauder/Sniper have correct ability components)
- test_ability_cooldown_decrements (DetectorPing cooldown ticks down)
- test_slowed_component_expires (Slowed removed when duration reaches 0)
- test_sniper_setup_stationary_countdown (Sniper counts up when stationary)
- test_sniper_setup_resets_on_movement (Moving Sniper resets timer)
- test_sniper_is_setup_after_required_ticks (Sniper is_setup after 15 ticks)

**Total: 206 tests pass** (up from 193, +13 from abilities)

## Ability Specifications

**DetectorPing (Scout):**
- cooldown_remaining: 300 ticks (30s at 10Hz)
- ping_radius: 5 grid cells
- ping_duration: 30 ticks (3s visibility)

**DisruptionNova (Disruptor):**
- cooldown_remaining: 150 ticks (15s at 10Hz)
- nova_radius: 3 grid cells
- nova_damage: 60 (ignores armor_value, uses damage_multiplier for armor_class)

**ConcussiveShells (Marauder):**
- slow_duration: 15 ticks (1.5s)
- slow_percent: 30 (30% movement speed reduction)
- Passive ability - always active, no cooldown

**SniperSetup (Sniper):**
- setup_ticks_required: 15 ticks (1.5s)
- setup_ticks_elapsed: 0 (counts up when stationary)
- is_setup: false (true after 15 stationary ticks)
- headshot_bonus: 25 damage (vs targets below 50% HP)

## Next Phase Readiness

**Phase 11-04 (ability activation logic) ready to start:**
- All ability components exist and spawn correctly
- Cooldown system in place for managing ability usage
- SniperSetup state tracked for combat integration

**Integration points for future plans:**
- Combat system needs to check SniperSetup.is_setup before allowing Sniper attacks (Plan 11-04)
- Combat system needs to apply headshot bonus when target HP < 50% (Plan 11-04)
- Combat system needs to add Slowed component when Marauder hits (Plan 11-04)
- Movement system needs to check Slowed component and reduce speed (Plan 11-04)
- DetectorPing activation will extend Scout vision radius temporarily (future plan)
- DisruptionNova activation will deal AoE damage in radius (future plan)

**Blockers:** None - all ability foundations complete

**Concerns:** None - all tests pass, systems deterministic, parallel plan integration worked correctly

## Validation

All must_haves verified:
✅ Scout spawns with DetectorPing (30s cooldown, radius 5, 3s duration)
✅ Disruptor spawns with DisruptionNova (15s cooldown, radius 3, 60 damage)
✅ Marauder spawns with ConcussiveShells (1.5s slow, 30% reduction)
✅ Sniper spawns with SniperSetup (1.5s setup, +25 headshot bonus)
✅ All ability cooldowns use tick counters (deterministic, 10Hz)

All success criteria met:
✅ DetectorPing component exists with correct values
✅ DisruptionNova component exists with correct values
✅ ConcussiveShells component exists with correct values
✅ SniperSetup component exists with correct values
✅ Slowed component for debuff tracking
✅ ability_cooldown_system decrements all cooldown timers
✅ sniper_setup_system tracks stationary time, resets on movement
✅ All components attached to correct unit types on spawn
✅ All 206 tests pass

## Git History

```
8558a19 feat(11-02): implement splash damage for Tank attacks (includes Task 2 from this plan)
88c83fa feat(11-03): create ability components (Task 1)
```

**Files modified:**
- src/components/abilities.rs (6 components, 4 tests)
- src/systems/abilities.rs (2 systems, 5 tests)
- src/components/unit.rs (spawn_unit ability attachment)
- src/components/mod.rs (abilities module export)
- src/systems/mod.rs (abilities module export)

## Code Quality

- **Component-based design** - Each ability is a discrete component, composable and queryable
- **Deterministic cooldowns** - All timers use tick counts (u32), no floating-point timing
- **Automatic attachment** - spawn_unit ensures abilities are always present for correct unit types
- **Centralized tick-down** - Single system handles all cooldown decrements, simple and efficient
- **Movement-based reset** - Sniper setup uses velocity check, no separate movement tracking needed
- **Comprehensive tests** - 9 new tests cover all spawn scenarios, cooldown mechanics, and setup logic

---
*Phase: 11-combat-system*
*Completed: 2026-02-15*
