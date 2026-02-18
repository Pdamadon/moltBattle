---
phase: 24-call-cycle-command-queue
plan: 02
subsystem: agent
tags: [asyncio, interrupt, cancellation, emergency-prompt, cooldown, event-driven]

# Dependency graph
requires:
  - phase: 24-call-cycle-command-queue
    provides: CommandQueue with flush(), continuous call cycle, _interrupt_event initialization
  - phase: 22-screen-renderer
    provides: ScreenRenderer with render() and section methods
provides:
  - Interrupt detection via _should_interrupt() with per-category cooldowns
  - LLM call cancellation using asyncio.wait(FIRST_COMPLETED)
  - Emergency prompt via render_emergency() (~40% of full screen size)
  - Queue flushing on interrupt to discard stale actions
affects: [24-03-adaptive-cadence, 25-benchmarking]

# Tech tracking
tech-stack:
  added: []
  patterns: [interrupt-cancel-resubmit, asyncio-task-racing, per-category-cooldown]

key-files:
  created: []
  modified: [agents/llm_agent.py, agents/screen.py]

key-decisions:
  - "Per-category cooldowns (base_attacked=30, unit_lost=20, building_destroyed=30 ticks) prevent infinite emergency loops"
  - "asyncio.wait(FIRST_COMPLETED) races LLM task against interrupt event"
  - "Emergency prompt omits gap log, fog memory, workers, can-afford, failed commands"
  - "render_emergency() does NOT consume gap_log or failed_commands (reserved for render())"
  - "Queue flushed AFTER LLM task cancellation completes to prevent stale action race"

patterns-established:
  - "Interrupt-cancel-resubmit: detect critical event -> cancel LLM -> flush queue -> emergency re-call"
  - "Task racing with asyncio.wait(FIRST_COMPLETED) for concurrent event monitoring"
  - "Emergency prompt as focused subset of full screen for faster LLM response"

# Metrics
duration: 8min
completed: 2026-02-18
---

# Phase 24 Plan 02: Interrupt Detection + LLM Cancellation + Emergency Re-call Summary

**Interrupt system with per-category cooldowns, asyncio.wait() LLM-vs-interrupt racing, queue flush on cancel, and focused emergency prompt (~40% of full screen)**

## Performance

- **Duration:** 8 min
- **Started:** 2026-02-18T19:06:12Z
- **Completed:** 2026-02-18T19:14:50Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Added `render_emergency()` to ScreenRenderer producing focused prompts with header, resources, interrupt alert, army units, and visible enemies (omits gap log, fog memory, workers, can-afford, failed commands)
- Added `_should_interrupt()` method detecting three interrupt categories (base_attacked, unit_lost, building_destroyed) with independent per-category cooldowns
- Refactored `_call_cycle()` to race LLM task against interrupt event using `asyncio.wait(FIRST_COMPLETED)`, cancelling LLM on interrupt, flushing queue, and re-calling with emergency prompt
- Extracted `_housekeeping()` method for dead-unit/building cleanup
- Added `_lookup_dead_unit()` helper for checking unit type on death interrupt

## Task Commits

Each task was committed atomically:

1. **Task 1: Add render_emergency() to ScreenRenderer** - `8fbb750` (feat)
2. **Task 2: Add interrupt detection, LLM cancellation, and emergency re-call to call cycle** - `ca296db` (feat)

## Files Created/Modified
- `agents/screen.py` - Added `render_emergency()` and `_render_army_only()` methods
- `agents/llm_agent.py` - Added `_should_interrupt()`, `_housekeeping()`, `_lookup_dead_unit()`; refactored `_call_cycle()` with interrupt racing; added `_interrupt_cooldowns` and `_interrupt_reason` state

## Decisions Made
- Per-category cooldowns (30 ticks for base/building, 20 ticks for unit loss) prevent infinite emergency loops (Pitfall 7 from research)
- Emergency prompt does NOT consume gap_log or failed_commands -- those are consumed only by `render()` on the next full call
- Queue is flushed AFTER LLM task cancellation completes (cancel -> await cancellation -> flush) per Pitfall 2
- Dead unit lookup searches world.units including dead units to determine unit type for interrupt reason string
- Conservative interrupt for unidentifiable dead units (still triggers unit_lost category)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Interrupt system fully operational, ready for Plan 24-03 (adaptive cadence)
- All three interrupt categories (base_attacked, unit_lost, building_destroyed) with per-category cooldowns
- Emergency prompt integration with render_emergency() tested and verified
- No blockers identified

---
*Phase: 24-call-cycle-command-queue*
*Completed: 2026-02-18*
