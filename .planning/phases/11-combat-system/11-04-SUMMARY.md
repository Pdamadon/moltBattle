---
phase: 11-combat-system
plan: 04
subsystem: combat
tags: [sniper, marauder, abilities, movement, slowed, debuff, cooldown]

# Dependency graph
requires:
  - phase: 11-01
    provides: Damage multiplier table and armor reduction system
  - phase: 11-02
    provides: Splash damage and cone attack mechanics
  - phase: 11-03
    provides: Ability components (SniperSetup, ConcussiveShells, Slowed) and cooldown systems
provides:
  - Fully integrated combat system with all unit abilities affecting gameplay
  - Sniper setup gate preventing attacks while moving
  - Sniper headshot bonus vs low HP targets
  - Marauder slow application on hit
  - Slowed debuff reducing movement speed
  - Ability systems running in tick schedule
  - Combat events for replay/viewer
affects: [12-fog, 13-resource-control, future combat features]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Deferred slow application avoids mutable borrow conflicts"
    - "Speed reduction via fixed-point percentage calculation"
    - "Ability systems run between cooldown_tick and worker_ai in schedule"

key-files:
  created: []
  modified:
    - src/systems/combat.rs
    - src/systems/movement.rs
    - src/simulation/tick.rs
    - src/types/event.rs

key-decisions:
  - "Sniper setup gate checked before attack, not during damage calculation"
  - "Headshot bonus added after armor reduction, before ReinforceBuff"
  - "Slowed component insert() overwrites existing, refreshing duration"
  - "Speed reduction calculated per-tick: base_speed * (100 - slow_pct) / 100"
  - "ability_cooldown_system runs after cooldown_tick_system for consistent ordering"
  - "SplashDamage event added as LOD0 for future replay implementation"

patterns-established:
  - "Deferred debuff application pattern: collect during combat loop, apply after"
  - "Percentage-based fixed-point calculations for deterministic slow effects"

# Metrics
duration: 5min
completed: 2026-02-15
---

# Phase 11 Plan 04: Combat Abilities Integration Summary

**Sniper setup gate, headshot bonus, Marauder slow debuff, and movement speed reduction integrated into combat and tick schedule**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-15T00:29:20Z
- **Completed:** 2026-02-15T00:34:42Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Sniper cannot attack until stationary for 1.5s (is_setup gate in combat_system)
- Sniper deals +25 headshot bonus damage to targets below 50% HP
- Marauder applies Slowed component (30% speed reduction, 1.5s duration) on hit
- Slowed units move at 70% normal speed in movement_system
- ability_cooldown_system and sniper_setup_system wired into tick schedule
- SplashDamage event added for replay/viewer compatibility
- All 218 tests passing (8 new tests added)

## Task Commits

Each task was committed atomically:

1. **Task 1: Integrate Sniper and Marauder mechanics into combat_system** - `fbabec1` (feat)
2. **Task 2: Add Slowed effect to movement and wire systems into tick schedule** - `345559e` (feat)

## Files Created/Modified
- `src/systems/combat.rs` - Added SniperSetup gate, headshot bonus, Marauder slow application with deferred list
- `src/systems/movement.rs` - Added Slowed speed reduction: effective_speed = base * (100 - slow_pct) / 100
- `src/simulation/tick.rs` - Added ability_cooldown_system and sniper_setup_system to schedule, full integration test
- `src/types/event.rs` - Added SplashDamage event (LOD0) with attacker_id, epicenter, targets_hit, total_damage

## Decisions Made

1. **Sniper setup gate placement:** Check is_setup at start of combat loop iteration before any damage calculation. Simpler than checking during damage pipeline.

2. **Headshot bonus timing:** Applied after armor reduction but before ReinforceBuff. This means headshot bonus is affected by defensive buffs but not by armor, which is consistent with "precision shot" concept.

3. **Slow refresh semantics:** Marauder slow uses insert() which overwrites existing Slowed component, automatically refreshing duration. No need for explicit refresh logic.

4. **Speed reduction calculation:** Fixed-point arithmetic with percentage: `base_speed * (100 - slow_pct) / 100` ensures deterministic cross-platform behavior.

5. **Ability system ordering:** ability_cooldown_system runs after tactics cooldown_tick_system but before worker_ai_system. This groups all cooldown logic together while ensuring ability state updates before AI decisions.

6. **SplashDamage event added proactively:** Not emitted yet (Tank splash uses DamageDealt events), but added to event enum for future replay viewer enhancement.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - all systems integrated cleanly with existing combat pipeline.

## Next Phase Readiness

**Phase 11 complete.** All combat requirements satisfied:

✅ CMBT-01: Damage type vs armor class multipliers (Plan 11-01)
✅ CMBT-02: Flat armor reduction with 1 damage minimum (Plan 11-01)
✅ CMBT-03: Tank splash damage with 3-tier falloff (Plan 11-02)
✅ CMBT-04: Firebat 90-degree cone attack (Plan 11-02)
✅ CMBT-05: Sniper setup requirement (Plan 11-04)
✅ CMBT-06: Sniper headshot bonus (Plan 11-04)
✅ CMBT-07: Marauder concussive shells slow (Plan 11-04)
✅ CMBT-08: Slowed units move at reduced speed (Plan 11-04)

✅ ABIL-04: DetectorPing component (Plan 11-03, not yet activated)
✅ ABIL-05: DisruptionNova component (Plan 11-03, not yet activated)
✅ ABIL-06: ConcussiveShells passive (Plan 11-04, integrated)
✅ ABIL-07: SniperSetup passive (Plan 11-04, integrated)

**Ready for Phase 12:** Fog of war expansion (detection mechanics will use DetectorPing component).

**Test coverage:** 218 tests passing
- 33 combat tests (including 6 new Sniper/Marauder tests)
- 4 movement tests (including 1 new Slowed test)
- 8 tick simulation tests (including 1 new full integration test)
- All existing tests remain green (no regressions)

---
*Phase: 11-combat-system*
*Completed: 2026-02-15*
