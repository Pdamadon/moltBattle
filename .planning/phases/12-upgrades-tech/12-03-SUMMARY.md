---
phase: 12-upgrades-tech
plan: 03
subsystem: combat-abilities
tags: [abilities, stim-pack, siege-mode, cloak, components, bevy_ecs]

# Dependency graph
requires:
  - phase: 11-03
    provides: Ability component pattern, spawn_unit attachment approach
  - phase: 12-01
    provides: UpgradeType enum with StimPack/SiegeMode/Cloak variants
provides:
  - StimPack component for Marine (attack speed boost, HP cost, cooldown tracking)
  - SiegeMode component for Tank (transformation state, is_transforming flag)
  - Cloak component for Scout (invisibility duration/cooldown)
  - Cloaked marker component for visibility system integration
  - All three components auto-attached at spawn_unit time in inactive state
affects: [12-04-upgrade-effects, abilities-activation, combat-system]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - Ability components always inserted at spawn (inactive state), unlock checked at activation
    - Marine/Tank/Scout now have their specific ability components alongside existing ones
    - Scout has dual abilities (DetectorPing + Cloak)

key-files:
  created: []
  modified:
    - src/components/abilities.rs
    - src/components/unit.rs

key-decisions:
  - "StimPack has HP cost (10) and attack speed bonus (50%) tracked in component"
  - "SiegeMode transformation requires 20 ticks (2s), is_transforming prevents attack/move"
  - "Cloak duration 80 ticks (8s), cooldown 250 ticks (25s)"
  - "Scout spawns with both DetectorPing and Cloak components"

patterns-established:
  - "Ability components inserted at spawn in inactive state (is_active: false, all timers: 0)"
  - "Tech Lab unlocks checked at activation time, not at spawn time"
  - "Transform-style abilities use is_transforming flag to block actions mid-transition"

# Metrics
duration: 2min
completed: 2026-02-15
---

# Phase 12 Plan 03: Ability Components Summary

**StimPack, SiegeMode, and Cloak components with spawn attachment following Phase 11 ability component pattern**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-15T02:44:27Z
- **Completed:** 2026-02-15T02:46:13Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- StimPack component for Marine with attack speed boost (50%), HP cost (10), and cooldown tracking (300 ticks)
- SiegeMode component for Tank with transformation state (20 tick transform, is_transforming flag)
- Cloak component for Scout with invisibility duration (80 ticks) and cooldown (250 ticks)
- Cloaked marker component for visibility system
- All components auto-attached in spawn_unit following established Phase 11 pattern
- Scout now has dual abilities (DetectorPing from Phase 11 + new Cloak)

## Task Commits

Each task was committed atomically:

1. **Task 1 & 2: Create and attach ability components** - `10efa53` (feat)

## Files Created/Modified
- `src/components/abilities.rs` - Added StimPack, SiegeMode, Cloak, and Cloaked components with 6 new tests
- `src/components/unit.rs` - Updated spawn_unit to attach Marine/Tank/Scout ability components

## Decisions Made

**StimPack design:**
- HP cost of 10 (paid on activation, not over time)
- Attack speed bonus 50% (tracked in component for combat system to read)
- Duration 100 ticks (10s), cooldown 300 ticks (30s)

**SiegeMode transformation:**
- is_transforming flag prevents attack/move during 20-tick transformation
- Allows bidirectional toggle (mobile ↔ siege mode)
- Transform time deterministic at 2 seconds (20 ticks at 10Hz)

**Cloak mechanics:**
- Duration 80 ticks (8s of invisibility)
- Cooldown 250 ticks (25s between uses)
- Separate Cloaked marker component for visibility/detection systems

**Scout dual abilities:**
- Scout spawns with both DetectorPing (from Phase 11) and Cloak (new)
- Two insert() calls in spawn_unit rather than tuple insert for clarity

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - straightforward implementation following Phase 11-03 ability component pattern.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for activation systems:**
- All three ability components exist with correct field types
- Components attached at spawn time in inactive state (is_active: false)
- Timers initialized to 0 (cooldown_remaining, duration_remaining)
- Activation logic can check TeamUpgrades for unlock status (from Phase 12-01)

**Integration points:**
- Combat system needs StimPack.attack_speed_bonus_pct when Marine is_active
- Movement system needs to block Tank movement when SiegeMode.is_transforming
- Visibility system needs Cloaked marker to hide units from enemies without detection
- Activation systems will check TeamUpgrades.unlocked_stim/siege/cloak before toggling is_active

**Test coverage:**
- 233 tests passing (up from 227)
- 6 new tests: 3 component defaults + 3 spawn attachment tests
- All existing ability spawn tests still pass (no regressions)

**Foundation complete:**
- Ability components follow established Phase 11 pattern
- All components ready for activation logic implementation
- Deterministic tick-based timers for multiplayer fairness

---
*Phase: 12-upgrades-tech*
*Completed: 2026-02-15*
