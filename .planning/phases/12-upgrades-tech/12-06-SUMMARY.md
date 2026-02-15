---
phase: 12-upgrades-tech
plan: 06
subsystem: abilities
tags: [stim-pack, siege-mode, cloak, action-handler, bevy-ecs, rust]

# Dependency graph
requires:
  - phase: 12-03
    provides: StimPack, SiegeMode, Cloak components and Cloaked marker
  - phase: 12-04
    provides: UseAbility action in protocol
  - phase: 12-05
    provides: TeamUpgrades resource with unlock tracking
provides:
  - Working UseAbility action handler for StimPack, SiegeMode, Cloak
  - Siege-gated Tank splash damage (only when is_active && !is_transforming)
affects: [13-completion, gameplay-balance, ability-systems]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Scoped validation blocks before mutable world operations (borrow checker pattern)"
    - "Siege mode splash damage gate: splash only when is_active && !is_transforming"

key-files:
  created: []
  modified:
    - src/server/orchestrator.rs
    - src/systems/combat.rs

key-decisions:
  - "StimPack validates cooldown, deducts HP, then activates (prevents self-kill)"
  - "SiegeMode handler starts transformation, ability_system handles toggle completion"
  - "Cloak handler inserts Cloaked marker immediately on activation"
  - "Tank splash damage gated on siege.is_active && !siege.is_transforming"

patterns-established:
  - "UseAbility handler pattern: check unlock → validate state → apply effects"
  - "Scoped blocks for validation before mutation to avoid borrow conflicts"
  - "Splash damage tests must activate siege mode to expect splash"

# Metrics
duration: 3min
completed: 2026-02-15
---

# Phase 12 Plan 6: UseAbility Handler & Siege Splash Gate Summary

**UseAbility action handler activates StimPack (HP cost, attack speed boost), SiegeMode (transformation), and Cloak (invisibility + marker), with Tank splash damage now gated on active siege mode**

## Performance

- **Duration:** 3 min 14s
- **Started:** 2026-02-15T04:24:38Z
- **Completed:** 2026-02-15T04:27:52Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- UseAbility handler checks TeamUpgrades unlock status for all three abilities
- StimPack activation validates cooldown, deducts 10 HP, activates for 100 ticks (50% attack speed)
- SiegeMode activation validates not transforming, starts 20-tick transformation
- Cloak activation validates cooldown, activates for 80 ticks, inserts Cloaked marker
- Tank splash damage only applies when siege_mode.is_active && !siege_mode.is_transforming
- Normal-mode Tank attacks deal single-target damage only

## Task Commits

Each task was committed atomically:

1. **Task 1: Implement UseAbility action handler in orchestrator.rs** - `bd47c2f` (feat)
2. **Task 2: Gate Tank splash damage on siege mode active state** - `caa8817` (fix)

## Files Created/Modified
- `src/server/orchestrator.rs` - UseAbility action handler with StimPack/SiegeMode/Cloak activation logic, TeamUpgrades unlock validation
- `src/systems/combat.rs` - Siege mode gate for splash damage (lines 386-398), updated tests to activate siege mode

## Decisions Made
- **StimPack HP check**: Validates `health.current > Hp::from_num(hp_cost)` to prevent unit suicide
- **SiegeMode transformation delegation**: Handler sets `is_transforming = true`, `transform_ticks_remaining = 20`; ability_system completes toggle
- **Cloak marker insertion**: Handler directly inserts `Cloaked` component via `world.entity_mut(unit_entity).insert(Cloaked)`
- **Splash damage gate**: Tank splash only when `siege.is_active && !siege.is_transforming`, enforces ABIL-02 spec

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Updated splash damage tests to activate siege mode**
- **Found during:** Task 2 (combat_system tests)
- **Issue:** `test_tank_splash_hits_nearby_enemies` and `test_tank_splash_falloff` expected splash damage from normal-mode Tanks, violating ABIL-02
- **Fix:** Added siege mode activation before combat system runs in both tests
- **Files modified:** src/systems/combat.rs (lines 822, 925)
- **Verification:** All 264 tests pass
- **Committed in:** caa8817 (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking - test update)
**Impact on plan:** Test fix necessary to align with ABIL-02 requirement (splash only in siege mode). No scope creep.

## Issues Encountered
None - plan executed smoothly. Scoped validation blocks handled borrow checker without issue.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All ABIL-01, ABIL-02, ABIL-03 requirements complete (StimPack, SiegeMode, Cloak activation)
- UseAbility handler operational for all three researched abilities
- Tank splash damage correctly gated on siege mode
- 264 tests passing
- Ready for Phase 13 (v2.0 completion work)

---
*Phase: 12-upgrades-tech*
*Completed: 2026-02-15*
