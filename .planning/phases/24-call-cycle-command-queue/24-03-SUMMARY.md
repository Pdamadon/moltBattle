---
phase: 24-call-cycle-command-queue
plan: 03
subsystem: agent
tags: [asyncio, adaptive-cadence, urgency-assessment, interruptible-wait, token-optimization]

# Dependency graph
requires:
  - phase: 24-call-cycle-command-queue
    plan: 01
    provides: CommandQueue with wait_until_empty, continuous call cycle
  - phase: 24-call-cycle-command-queue
    plan: 02
    provides: Interrupt detection, _interrupt_event, _interrupt_cooldowns
provides:
  - _assess_urgency() method returning combat/alert/economy based on game state
  - _adaptive_wait() with interruptible delay between queue drain and re-call
  - Adaptive cadence in _call_cycle: immediate re-call in combat, 0.5s alert, 1.5s economy
affects: [25-benchmarking]

# Tech tracking
tech-stack:
  added: []
  patterns: [asyncio-wait-interruptible-sleep, urgency-driven-cadence]

key-files:
  created: []
  modified: [agents/llm_agent.py]

key-decisions:
  - "Combat detection: under_attack gap_log events within 30 ticks OR our units with activity 'attacking'"
  - "Alert detection: visible enemy units alive OR active interrupt cooldowns"
  - "Economy is the default fallback when no combat or alert conditions"
  - "Adaptive wait is interruptible via asyncio.wait() racing sleep against _interrupt_event"
  - "Delays: combat=0s (immediate), alert=0.5s, economy=1.5s"

patterns-established:
  - "Interruptible async sleep: asyncio.wait([sleep_task, event_task], FIRST_COMPLETED)"
  - "Urgency-based cadence: assess state, choose delay, interruptible wait"

# Metrics
duration: 2min
completed: 2026-02-18
---

# Phase 24 Plan 03: Adaptive Cadence Summary

**Urgency-driven adaptive cadence: immediate LLM re-call in combat, 0.5s delay on alert, 1.5s delay in economy, all interruptible by interrupt events**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-18T19:26:19Z
- **Completed:** 2026-02-18T19:28:17Z
- **Tasks:** 1
- **Files modified:** 1

## Accomplishments
- Added `_assess_urgency()` method that evaluates game state to return "combat", "alert", or "economy" urgency level
- Added `_adaptive_wait()` method with interruptible delay using `asyncio.wait()` racing sleep against interrupt event
- Integrated adaptive wait into `_call_cycle()` after queue drain -- LLM re-call frequency now adapts to game state
- Combat detection: UnitUnderAttack/BuildingUnderAttack events within 30 ticks OR our units actively attacking
- Alert detection: visible alive enemy units OR active interrupt cooldowns from recent emergencies
- Economy: default state with 1.5s delay to save tokens during peaceful phases

## Task Commits

Each task was committed atomically:

1. **Task 1: Add adaptive cadence with urgency assessment** - `57bddc0` (feat)

## Files Created/Modified
- `agents/llm_agent.py` - Added `_assess_urgency()`, `_adaptive_wait()` methods; modified `_call_cycle()` to call adaptive wait after queue drain

## Decisions Made
- Combat urgency triggers on gap_log events within 30 ticks (3 seconds) to avoid stale signals
- Used `(u.activity or "").lower() == "attacking"` for our-units-attacking check to handle None activity safely
- Alert state includes active interrupt cooldowns as a signal that recent emergencies occurred
- Adaptive wait returns boolean indicating whether it was interrupted, enabling clean loop control with `continue`

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Phase 24 (Call Cycle & Command Queue) is complete: all 3 plans delivered
- Full pipeline operational: CommandQueue (01) + Interrupt/Emergency (02) + Adaptive Cadence (03)
- Ready for Phase 25 (Benchmarking) -- the agent now has a complete async game loop
- No blockers identified

---
*Phase: 24-call-cycle-command-queue*
*Completed: 2026-02-18*
