---
phase: 34-game-balance-map-agent-prompt
plan: 01
subsystem: balance
tags: [game-balance, unit-stats, move-speed, attack-cooldown, economy, production]

# Dependency graph
requires:
  - phase: 33-hud-overlays-spectator-polish
    provides: completed simulation with original speed values
provides:
  - Halved move_speed for all 8 unit types in unit.rs
  - ~50% increased attack_cooldown for all 8 unit types
  - Synced balance.ron with halved move_speed_thousandths
  - +50% harvest/deposit/gas durations for workers
  - +50% build_time for all units and buildings
  - +50% research_time for all upgrades
affects: [34-02, 34-03, agent-prompt-tuning, replay-viewer-timing]

# Tech tracking
tech-stack:
  added: []
  patterns: [dual-source-of-truth speed sync between unit.rs and balance.ron]

key-files:
  created: []
  modified:
    - src/components/unit.rs
    - data/balance.ron
    - src/resources/balance.rs
    - src/simulation/tick.rs
    - src/systems/combat.rs
    - src/systems/production.rs

key-decisions:
  - "All move_speed values exactly halved (no rounding) for precise proportional slowdown"
  - "attack_cooldown increased ~50% with integer rounding (e.g. 7->11, 5->8, 15->23, 20->30)"
  - "build_time rounded to nearest 10 for clean values (e.g. 250*1.5=375 rounded to 380)"
  - "research_time exactly 50% increase (all original values divisible, no rounding needed)"

patterns-established:
  - "Balance change pattern: update unit.rs stats, sync balance.ron, update all test assertions"

# Metrics
duration: 5min
completed: 2026-02-20
---

# Phase 34 Plan 01: Game Balance Slowdown Summary

**Halved all unit move_speed values and increased attack/economy/production timers by ~50% for LLM-friendly game pacing**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-21T03:03:28Z
- **Completed:** 2026-02-21T03:08:25Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- All 8 unit types have exactly halved move_speed in unit.rs (Worker 0.2, Marine 0.2, Tank 0.125, Scout 0.375, etc.)
- All 8 unit types have ~50% increased attack_cooldown (Marine 7->11, Scout 5->8, Sniper 20->30, etc.)
- balance.ron fully synced: move_speed_thousandths match unit.rs*1000, attack_cooldown values match
- Worker economy slowed: harvest 10->15, deposit 4->6, gas harvest 12->18
- All unit build_times +50%: Marine 180, Tank 380, Disruptor 450, etc.
- All building build_times +50%: TownHall 150, Barracks 90, Armory 120, etc.
- All upgrade research_times +50%: weapon/armor [600,750,900], StimPack 450, Cloak 600

## Task Commits

Each task was committed atomically:

1. **Task 1: Halve move_speed and increase attack_cooldown in unit.rs** - `0e05388` (feat)
2. **Task 2: Update balance.ron speeds, harvest/build/research timers** - `001acef` (feat)

## Files Created/Modified
- `src/components/unit.rs` - Halved move_speed, +50% attack_cooldown for all 8 unit types
- `data/balance.ron` - Synced move_speed_thousandths, slower harvest/deposit/build/research times
- `src/resources/balance.rs` - Updated test assertions for new harvest_duration (15), build_time (150/180)
- `src/simulation/tick.rs` - Updated StimPack cooldown assertions (11*50/100=5), fixed mineral patch count (42)
- `src/systems/combat.rs` - Updated StimPack cooldown test assertion (7->11, 3->5)
- `src/systems/production.rs` - Updated Tank build_time test assertion (250->380)

## Decisions Made
- All move_speed values exactly halved (no rounding) for precise proportional slowdown
- attack_cooldown increased ~50% with integer rounding matching plan spec
- build_time values rounded to nearest 10 as specified in plan
- research_time values exactly 50% increase (clean multiples)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed mineral depletion test incorrect patch count**
- **Found during:** Task 2 (full test suite verification)
- **Issue:** test_mineral_depletion_integration expected 36 patches (54000 minerals) but setup.rs creates 42 patches (63000 minerals) due to mid-map contested mineral nodes
- **Fix:** Updated assertion from `36 * 1500` to `42 * 1500` with corrected comment
- **Files modified:** src/simulation/tick.rs
- **Verification:** Test passes with correct 63000 total
- **Committed in:** 001acef (Task 2 commit)

**2. [Rule 1 - Bug] Updated StimPack cooldown test assertions**
- **Found during:** Task 2 (full test suite verification)
- **Issue:** Two tests expected Marine cooldown=7, StimPack result=3. With new cooldown=11, StimPack 50% reduction = 5
- **Fix:** Updated assertions in tick.rs (3->5, 7->11) and combat.rs (3->5)
- **Files modified:** src/simulation/tick.rs, src/systems/combat.rs
- **Verification:** Both tests pass
- **Committed in:** 001acef (Task 2 commit)

**3. [Rule 1 - Bug] Updated production timer test assertion**
- **Found during:** Task 2 (full test suite verification)
- **Issue:** test_production_starts_when_timer_none expected Tank build_time=250, now 380
- **Fix:** Updated assertion from 250 to 380
- **Files modified:** src/systems/production.rs
- **Verification:** Test passes
- **Committed in:** 001acef (Task 2 commit)

**4. [Rule 1 - Bug] Updated balance config upgrade research_time test assertions**
- **Found during:** Task 2 (balance.ron test verification)
- **Issue:** test_balance_config_loads_upgrades expected weapon[0].research_time=400, now 600; weapon[2].research_time=600, now 900; StimPack=300, now 450; Cloak=400, now 600
- **Fix:** Updated all research_time assertions to match new values
- **Files modified:** src/resources/balance.rs
- **Verification:** Both balance config tests pass
- **Committed in:** 001acef (Task 2 commit)

---

**Total deviations:** 4 auto-fixed (4 bug fixes - test assertions needing update for new balance values)
**Impact on plan:** All auto-fixes were necessary test assertion updates. No scope creep.

## Issues Encountered
- Pre-existing test failure `replay::snapshot::tests::test_unit_serialization` remains (documented in STATE.md, unrelated to balance changes)

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Balance slowdown complete, ready for Phase 34-02 (map layout) and 34-03 (agent prompt)
- All 299/300 lib tests pass (1 pre-existing failure unrelated to this work)
- Simulation runs at same 10Hz tick rate but units move/attack/build/research ~50% slower

---
*Phase: 34-game-balance-map-agent-prompt*
*Completed: 2026-02-20*
