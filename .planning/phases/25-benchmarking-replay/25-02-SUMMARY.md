---
phase: 25-benchmarking-replay
plan: 02
subsystem: benchmarking
tags: [decision-logging, command-traceability, jsonl, agent-integration, llm-instrumentation]

# Dependency graph
requires:
  - phase: 25-01
    provides: DecisionLogger module (DecisionRecord, MatchMetrics, JSONL serialization)
provides:
  - DecisionLogger fully wired into MoltBotsAgent LLM call cycle
  - Every LLM decision (normal + emergency) bracketed by begin_decision/end_decision
  - Every queued command stamped with _decision_id and traced via record_command_sent
  - JSONL decision log saved at match end to configurable --log-dir
affects: [25-03 replay analysis, 25-04 benchmarking dashboard]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Result dict return pattern: _stream_into_queue and _batch_into_queue return structured dicts"
    - "_decision_id pop-before-send pattern prevents metadata leaking to server"
    - "try/except save at match_end for resilience"

key-files:
  created: []
  modified:
    - agents/llm_agent.py

key-decisions:
  - "Pop _decision_id from action dict BEFORE json.dumps to prevent metadata leaking to game server"
  - "End interrupted decisions before beginning emergency decisions (clean lifecycle)"
  - "Wrap decision_logger.save() in try/except so save failure does not prevent match shutdown"
  - "_stream_into_queue and _batch_into_queue return result dicts for end_decision consumption"

patterns-established:
  - "Result dict return from LLM pipeline methods for instrumentation"
  - "_decision_id stamping on queued actions for command traceability"

# Metrics
duration: 3min
completed: 2026-02-19
---

# Phase 25 Plan 02: DecisionLogger Agent Integration Summary

**DecisionLogger wired into MoltBotsAgent call cycle with begin/end lifecycle, _decision_id command tracing, JSONL save at match end, and --log-dir CLI argument**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-19T16:07:57Z
- **Completed:** 2026-02-19T16:11:08Z
- **Tasks:** 3
- **Files modified:** 1

## Accomplishments
- Every LLM call (normal path and emergency interrupt path) is bracketed by begin_decision/end_decision
- Every queued action carries _decision_id, popped before server send, traced via record_command_sent
- JSONL decision log is saved at match end with try/except resilience
- --log-dir CLI argument wired through to MoltBotsAgent constructor

## Task Commits

Each task was committed atomically:

1. **Task 1: Import DecisionLogger and integrate begin/end decision lifecycle** - `4e07979` (feat)
2. **Task 2: Add command traceability via _decision_id stamping** - `c65b431` (feat)
3. **Task 3: Add save() at match end and --log-dir CLI argument** - `5ef1e2d` (feat)

## Files Created/Modified
- `agents/llm_agent.py` - DecisionLogger import, instantiation, begin/end lifecycle in _call_cycle, _decision_id stamping in stream/batch pipelines, record_command_sent in queue consumer, save at match_end, --log-dir CLI argument

## Decisions Made
- Pop `_decision_id` from action dict BEFORE `json.dumps` to prevent metadata leaking to game server (Research Pitfall 1 from plan)
- End interrupted decisions cleanly before beginning emergency decisions -- maintains strict begin/end pairing
- Wrap `decision_logger.save()` in try/except so a save failure does not block match shutdown
- Both `_stream_into_queue` and `_batch_into_queue` now return result dicts with reasoning, actions_issued, actions_failed, first_action_time, and response_length -- consumed by `end_decision`
- `match_id` and `model_name` set on DecisionLogger after handshake (not available at __init__ time)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Phase 25 core success criteria (BNCH-01 through BNCH-04) are now fully closed
- BNCH-01: Every LLM decision logged with timing, actions, reasoning
- BNCH-02: Match metrics accumulate and are written at match end
- BNCH-03: Every command traceable to originating decision via _decision_id
- BNCH-04: JSONL file written to disk at match end for replay analysis
- Ready for Phase 25-03 (replay analysis) or benchmarking dashboard work

---
*Phase: 25-benchmarking-replay*
*Completed: 2026-02-19*
