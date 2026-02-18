---
phase: 24-call-cycle-command-queue
plan: 01
subsystem: agent
tags: [asyncio, command-queue, deque, event-driven, streaming, continuous-loop]

# Dependency graph
requires:
  - phase: 22-screen-renderer
    provides: ScreenRenderer for observation rendering
  - phase: 23-action-translator
    provides: ActionTranslator for command validation and expansion
provides:
  - CommandQueue class with fill/append_one/pop_next/flush/wait_until_empty
  - Event-driven queue consumer that drip-feeds one action per server tick
  - Continuous call cycle replacing timer-based decision loop
  - Streaming-into-queue pipeline decoupling LLM output from server tick timing
affects: [24-02-interrupt-detection, 24-03-adaptive-cadence, 25-benchmarking]

# Tech tracking
tech-stack:
  added: [collections.deque]
  patterns: [asyncio-producer-consumer, observation-synced-consumer, continuous-call-cycle]

key-files:
  created: []
  modified: [agents/llm_agent.py]

key-decisions:
  - "CommandQueue uses deque + asyncio.Event (not asyncio.Queue) for simpler single-consumer drip-feed"
  - "OrderTracker.record() moved to queue consumer (SEND time) per Pitfall 6"
  - "Empty action message sent when queue is empty to prevent forfeit timeout accumulation"
  - "_interrupt_event initialized now for Plan 24-02 wiring"

patterns-established:
  - "Three concurrent tasks: ws_listener + queue_consumer + call_cycle"
  - "Observation-synced consumer: wake on _observation_received event, not timer"
  - "Queue-mediated action delivery: LLM fills queue, consumer drains to server"

# Metrics
duration: 4min
completed: 2026-02-18
---

# Phase 24 Plan 01: CommandQueue + Continuous Call Cycle Summary

**CommandQueue class with deque-based drip-feed consumer and event-driven continuous LLM call cycle replacing timer-based _decision_loop**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-18T18:41:58Z
- **Completed:** 2026-02-18T18:46:00Z
- **Tasks:** 1
- **Files modified:** 1

## Accomplishments
- Added CommandQueue class with fill(), append_one(), pop_next(), flush(), wait_until_empty(), and size/is_empty properties
- Replaced timer-based _decision_loop with three concurrent asyncio tasks: _ws_listener, _queue_consumer, _call_cycle
- Queue consumer drip-feeds exactly one action per observation tick to the server, preventing burst-sending
- Streaming pipeline now queues actions via append_one() instead of sending directly, decoupling LLM response timing from server ticks
- OrderTracker.record() now called at SEND time (in consumer), not at queue time, per Pitfall 6

## Task Commits

Each task was committed atomically:

1. **Task 1: Add CommandQueue class and refactor agent to use continuous call cycle** - `0ef4fcc` (feat)

## Files Created/Modified
- `agents/llm_agent.py` - Added CommandQueue class, _queue_consumer, _call_cycle, _stream_into_queue, _batch_into_queue; removed _decision_loop, _make_decision, _stream_decision, _batch_decision

## Decisions Made
- Used deque + asyncio.Event instead of asyncio.Queue for simpler single-consumer pattern with explicit empty signaling
- OrderTracker.record() moved to _queue_consumer (called when action is SENT to server, not when queued) to avoid stale tracking after queue flush
- Queue consumer sends empty action message `{"type": "action", "tick": T, "actions": []}` when queue is empty to prevent server forfeit timeout accumulation
- Initialized _interrupt_event in __init__ for Plan 24-02 wiring (not used yet)
- _call_cycle wraps LLM calls in try/except with 1s backoff on error for graceful recovery

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- CommandQueue and continuous call cycle are operational, ready for Plan 24-02 (interrupt detection + LLM cancellation)
- _interrupt_event is initialized and ready for wiring
- Queue flush() method is available for interrupt scenarios
- No blockers identified

---
*Phase: 24-call-cycle-command-queue*
*Completed: 2026-02-18*
