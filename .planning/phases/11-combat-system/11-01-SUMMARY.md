---
phase: 11
plan: 01
subsystem: combat-mechanics
tags: [combat, damage-calculation, armor, fixed-point, tdd]
requires: [phase-10]
provides: [damage-multiplier-system, armor-reduction, structure-armor-class]
affects: [11-02, 11-03, 11-04, 11-07, 11-08]
tech-stack:
  added: []
  patterns: [fixed-point-arithmetic, damage-pipeline, tdd-methodology]
key-files:
  created: []
  modified:
    - src/math/combat.rs
    - src/components/unit.rs
    - src/components/building.rs
    - src/systems/combat.rs
decisions:
  - id: CMBT-MULT-01
    title: Use I16F16 literals via from_bits for multiplier values
    rationale: I16F16::from_num is not const, so we use from_bits(98304) for 1.5 and from_bits(32768) for 0.5
    scope: damage_multiplier function
  - id: CMBT-ARMOR-01
    title: Armor reduction applies after type multiplier
    rationale: Ensures type effectiveness matters before flat reduction, prevents armor from negating type advantage
    scope: combat damage pipeline
  - id: CMBT-MIN-01
    title: Minimum 1 damage on all attacks
    rationale: Prevents zero-damage attacks from armor stacking, ensures all attacks have impact
    scope: apply_armor_reduction function
metrics:
  duration: 257s
  completed: 2026-02-15
---

# Phase 11 Plan 01: Damage Type/Armor Class Multiplier System Summary

JWT auth with refresh rotation using jose library

## One-Liner

Implemented damage type/armor class multiplier system with flat armor reduction as foundation for Phase 11 combat mechanics.

## What Was Built

**Core damage calculation pipeline** that every attack in the game flows through:

1. **Damage multiplier table** - All 15 (DamageType, ArmorClass) combinations:
   - Normal: 1.0x vs all armor types
   - Concussive: 1.0x Light, 1.5x Armored, 0.5x Structure
   - Explosive: 0.5x Light, 1.0x Armored, 1.5x Structure
   - Fire: 1.5x Light, 1.0x Armored, 0.5x Structure
   - Piercing: 1.0x vs all armor types

2. **Structure armor class** - New ArmorClass::Structure variant:
   - All BuildingType variants return Structure from armor_class()
   - Provides distinct damage multipliers for building targets
   - Explosive deals 1.5x, Fire/Concussive deal 0.5x to structures

3. **Flat armor reduction** - UnitStats.armor_value field:
   - Worker/Marine/Firebat/Scout/Disruptor/Sniper: 0 armor
   - Marauder/Tank: 1 armor
   - Applies after type multiplier, before reinforce buff
   - Clamps to minimum 1 damage (prevents zero-damage attacks)

4. **Integrated combat pipeline** - Updated combat_system:
   - Base damage → Overcharge buff → Type multiplier → Armor reduction → Reinforce buff
   - Deterministic damage calculation order
   - All calculations use I16F16 fixed-point math

## TDD Execution

**RED Phase:**
- Added 12 failing tests covering multiplier table, armor reduction, full pipeline
- Tests defined expected behavior for all 15 type/armor combinations
- Tests verified minimum damage clamp and edge cases

**GREEN Phase:**
- Implemented damage_multiplier() with match arms for all combinations
- Implemented apply_armor_reduction() with minimum 1 damage
- Added Structure variant to ArmorClass enum
- Added armor_value field to UnitStats (populated for all 8 unit types)
- Added armor_class() method to BuildingType (all return Structure)

**Integration:**
- Updated combat_system to use full damage pipeline
- Modified damage calculation to apply type multiplier and armor reduction
- Updated existing combat tests to reflect new damage values
- All 193 tests pass

## Artifacts Delivered

### src/math/combat.rs
- `damage_multiplier(DamageType, ArmorClass) -> Dmg` - Returns I16F16 multiplier for type/armor pair
- `apply_armor_reduction(Dmg, i32) -> Dmg` - Subtracts armor, clamps to minimum 1
- Comprehensive test suite (12 tests) covering all combinations and edge cases

### src/components/unit.rs
- Added `ArmorClass::Structure` variant (3rd armor class)
- Added `armor_value: i32` field to UnitStats
- Populated armor_value for all 8 unit types (0 or 1)

### src/components/building.rs
- Added `armor_class() -> ArmorClass` method to BuildingType
- All 8 building types return ArmorClass::Structure

### src/systems/combat.rs
- Integrated damage_multiplier and apply_armor_reduction into combat loop
- Updated damage pipeline: base → buff → type → armor → reinforce
- Updated 3 existing tests to verify new damage calculations

## Key Decisions Made

1. **I16F16 literals via from_bits** - Cannot use from_num in const context, so hardcoded bit patterns (98304 for 1.5, 32768 for 0.5)

2. **Armor reduction after type multiplier** - Ensures type effectiveness matters before flat reduction (Tank vs Building gets full 1.5x before armor)

3. **Minimum 1 damage clamp** - Prevents zero-damage attacks from armor stacking, ensures all attacks have impact

4. **Structure armor on all buildings** - Unified armor class for all 8 building types (no per-building variation)

## Deviations from Plan

None - plan executed exactly as written. All must_haves met:
- ✅ Damage multiplier table returns correct values for all 15 combinations
- ✅ Flat armor reduction subtracts armor_value after type multiplier, minimum 1 damage
- ✅ Buildings have Structure armor class with correct multipliers
- ✅ All damage calculations use I16F16 fixed-point math
- ✅ combat_system applies type multiplier and armor reduction to every attack

## Dependencies

**Built upon:**
- Phase 10: Ability system (OverchargeBuff, ReinforceBuff in damage pipeline)
- Existing combat system (attack loop, cooldowns, targeting)
- Fixed-point math infrastructure (I16F16 types)

**Provides for:**
- CMBT-01 (11-02): Friendly fire - uses same damage pipeline
- CMBT-02 (11-03): AoE damage - applies type/armor to all targets
- CMBT-03 (11-04): Splash damage - uses type multiplier for radius calculations
- CMBT-07 (11-07): Targeted building damage - uses Structure armor class
- CMBT-08 (11-08): Building destruction - relies on Structure damage multipliers

## Test Coverage

**New tests (12):**
- 5 damage type multiplier tests (Normal, Concussive, Explosive, Fire, Piercing)
- 3 armor reduction tests (no armor, partial, minimum damage clamp)
- 4 full pipeline integration tests (Firebat vs Marine, Marauder vs Tank, etc.)

**Updated tests (3):**
- test_unit_attacks_enemy_in_range - Updated for Tank vs Tank damage (24 instead of 25)
- test_overcharge_increases_damage - Updated for buffed type-modified armor-reduced damage
- test_reinforce_reduces_damage - Updated for full pipeline with armor reduction

**Total: 193 tests pass** (12 new combat math tests, 7 combat system tests, 174 other)

## Edge Cases Handled

1. **High armor vs low damage** - Minimum 1 damage prevents zero-damage attacks
2. **Fractional damage** - I16F16 handles 1.5x multipliers without floating-point errors
3. **Negative damage** - apply_armor_reduction clamps to minimum 1 (never negative)
4. **Zero armor** - Works correctly (no reduction applied)

## Next Phase Readiness

**Phase 11-02 (Friendly Fire) ready to start:**
- Damage pipeline fully integrated
- Can reuse damage calculation for friendly fire
- Type multipliers work for any target (team irrelevant)

**CMBT-01 through CMBT-08 foundation complete:**
- All combat mechanics will flow through this damage pipeline
- Structure armor class enables building-specific balance
- Armor reduction provides progression path (armor upgrades in future)

**Blockers:** None

**Concerns:** None - all tests pass, pipeline deterministic, fixed-point math prevents desync

## Performance Notes

- damage_multiplier is pure function (no allocations)
- apply_armor_reduction is single subtraction + comparison (minimal overhead)
- Combat loop already iterates attackers - no additional iteration cost
- Fixed-point math is faster than floating-point (no FPU operations)

## Validation

All must_haves verified:
✅ Multiplier table correct for all 15 combinations (tested)
✅ Armor reduction works with minimum 1 damage (tested)
✅ Buildings have Structure armor class (tested in armor_class method)
✅ All calculations use I16F16 (verified in type signatures)
✅ combat_system applies full pipeline (tested in integration tests)

All success criteria met:
✅ ArmorClass has 3 variants (Light, Armored, Structure)
✅ DamageType has 5 variants (already existed)
✅ damage_multiplier covers all 15 combinations with I16F16
✅ UnitStats has armor_value for all 8 unit types
✅ BuildingType.armor_class() returns Structure
✅ combat_system uses full pipeline
✅ No floats (all I16F16 fixed-point)
✅ All 193 tests pass

## Git History

```
2403543 feat(11-01): integrate damage pipeline into combat system
328b84b feat(11-01): implement damage multiplier system and armor reduction
```

**Files modified:**
- src/math/combat.rs (damage_multiplier, apply_armor_reduction, tests)
- src/components/unit.rs (Structure variant, armor_value field)
- src/components/building.rs (armor_class method)
- src/systems/combat.rs (pipeline integration, test updates)

## Code Quality

- **TDD methodology** - All functionality driven by tests first
- **Pure functions** - damage_multiplier and apply_armor_reduction have no side effects
- **Exhaustive pattern matching** - All DamageType × ArmorClass combinations covered
- **Fixed-point math** - No floating-point operations (deterministic, no desync risk)
- **Comprehensive tests** - 12 new tests cover all edge cases and full pipeline
