---
phase: 12-upgrades-tech
plan: 05
subsystem: actions
tags: [research, upgrades, bevy_ecs, rust, orchestrator]

# Dependency graph
requires:
  - phase: 12-01
    provides: UpgradeType enum, Research action protocol, balance.ron upgrade data
  - phase: 12-02
    provides: validate_research_action function, TeamUpgrades resource
provides:
  - Working Research action handler in orchestrator.rs
  - Inline validation for Research actions
  - Resource deduction (minerals/gas) for research
  - UpgradeState component attachment to buildings
affects: [12-06, phase-13-v2-completion]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Inline validation pattern for actions requiring &mut World borrows"
    - "Scoped resource extraction to avoid borrow conflicts"

key-files:
  created: []
  modified:
    - src/server/orchestrator.rs

key-decisions:
  - "Inline validation instead of calling validate_research_action due to borrow checker"
  - "Scoped balance/resource reads to extract primitive values before mutation"

patterns-established:
  - "Pattern: When validation functions take &mut World, replicate validation inline in handlers to avoid borrow conflicts"

# Metrics
duration: 7min
completed: 2026-02-15
---

# Phase 12 Plan 05: Research Action Handler Summary

**Research action handler validates prerequisites, deducts resources, and attaches UpgradeState with correct research times from balance.ron**

## Performance

- **Duration:** 7 min
- **Started:** 2026-02-15T04:13:59Z
- **Completed:** 2026-02-15T04:21:14Z
- **Tasks:** 1
- **Files modified:** 1

## Accomplishments
- Research action stub replaced with working implementation
- Full validation chain: building ownership, completion status, upgrade type validity, sequential prerequisites, resource availability
- Resource deduction (minerals/gas) integrated with TeamResources
- UpgradeState component attached to buildings with correct ticks_remaining from balance.ron
- All 264 tests passing

## Task Commits

Each task was committed atomically:

1. **Task 1: Implement Research action handler in orchestrator.rs** - `53cc54a` (feat)

**Plan metadata:** (included in task commit)

## Files Created/Modified
- `src/server/orchestrator.rs` - Replaced Research stub with full handler (lines 779-906): validates building, parses UpgradeType, checks prerequisites, deducts resources, attaches UpgradeState

## Decisions Made

**1. Inline validation instead of calling validate_research_action**
- **Rationale:** validate_research_action takes `&mut World` parameter, causing Rust borrow checker conflicts when trying to extract balance/team_resources references first. Calling the function would require immutable borrows (for balance/resources) while simultaneously taking a mutable borrow (for world parameter).
- **Solution:** Replicated all validation logic from validate_research_action inline in the handler using scoped blocks to manage borrows carefully.
- **Impact:** All validation checks from validate_research_action are preserved (ownership, completion, upgrade state, type validity, prerequisites, resources). Code is slightly more verbose but avoids borrow conflicts.

**2. Scoped resource extraction pattern**
- **Pattern:** Extract balance and team_resources within scoped blocks `{ let balance = world.get_resource::<T>().unwrap(); ... }` to ensure references drop before subsequent mutable world borrows.
- **Rationale:** Rust's borrow checker requires careful scope management when mixing immutable reads (balance config) and mutable operations (entity mutation, resource deduction).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Changed validation approach due to borrow checker**
- **Found during:** Task 1 (Implementing Research handler)
- **Issue:** Plan instructed calling validate_research_action with pre-extracted balance and team_resources, but Rust borrow checker rejects: "cannot borrow `*world` as mutable because it is also borrowed as immutable". The validation function signature requires `&mut World`, conflicting with immutable borrows from `world.get_resource()`.
- **Fix:** Replicated all validation logic from validate_research_action inline in the handler. Validation steps:
  1. Building exists, owned by team, completed, not already researching
  2. UpgradeType parses successfully
  3. Upgrade valid for building type (Armory/TechLab)
  4. TeamUpgrades.can_research checks sequential ordering
  5. Sufficient minerals/gas in TeamResources
- **Files modified:** src/server/orchestrator.rs (lines 779-906)
- **Verification:** All 264 tests pass, Research handler validates correctly before deducting resources and attaching UpgradeState
- **Committed in:** 53cc54a (Task 1 commit)

**2. [Rule 2 - Missing Critical] Removed unused validation function imports**
- **Found during:** Task 1 (After compilation)
- **Issue:** Compiler warned about unused imports: `validate_build_action`, `validate_cancel_build`, `validate_produce_action`, `validate_research_action`. These validation functions are only used in validate_action_batch, not in individual handlers.
- **Fix:** Removed unused imports, keeping only `validate_action_batch`
- **Files modified:** src/server/orchestrator.rs (line 14)
- **Verification:** Clean build, no unused import warnings
- **Committed in:** 53cc54a (Task 1 commit)

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 missing critical)
**Impact on plan:** Both auto-fixes necessary. Borrow checker constraint required architectural adjustment (inline validation), but all validation logic from validate_research_action preserved. No functionality compromised.

## Issues Encountered

**Rust borrow checker with &mut World validation functions**
- **Problem:** Plan assumed calling validate_research_action with pre-extracted resources, but Rust borrow checker rejects mixing immutable borrows (for resources) with mutable borrow (for world parameter in validation call).
- **Root cause:** validate_research_action signature `world: &mut World` conflicts with prior `world.get_resource()` immutable borrows, even when cloning resources. Borrow checker conservatively extends lifetime through function call.
- **Resolution:** Inline validation replicates all checks from validate_research_action directly in handler, using scoped blocks to carefully manage borrow lifetimes. All validation logic preserved, just structured differently.
- **Pattern established:** When validation functions require `&mut World`, inline the validation logic in handlers to avoid borrow conflicts. This pattern may apply to future action handlers.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Research action handler complete, ready for gap closure plan 12-06 (CancelResearch action)
- UpgradeState component attachment working, upgrade_research_system (from 12-02) will decrement ticks and complete research
- Resource economy integrated (deducts minerals/gas on research start)
- All must_haves satisfied:
  - ✅ Research handler deducts minerals/gas from TeamResources
  - ✅ Research handler attaches UpgradeState with correct ticks_remaining from balance.ron
  - ✅ Validation checks applied (ownership, completion, prerequisites, resources)
- No blockers for 12-06

---
*Phase: 12-upgrades-tech*
*Completed: 2026-02-15*
