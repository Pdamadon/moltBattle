---
phase: 25-benchmarking-replay
verified: 2026-02-19T16:13:37Z
status: passed
score: 4/4 must-haves verified
re_verification:
  previous_status: gaps_found
  previous_score: 0/4
  gaps_closed:
    - "Every LLM call is logged with timestamp, reasoning text, actions issued, and a unique decision ID"
    - "Match-level metrics are tracked: total commands issued, response latency distribution, invalid action rate"
    - "Every server command traces back to a specific LLM decision via decision ID"
    - "Match replay includes full LLM decision history alongside the game replay (enabling side-by-side model comparison)"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "Side-by-side model comparison"
    expected: "Run two matches with different models (Claude vs GPT-4o) using the same map seed. Each JSONL file should have one entry per LLM call, decision IDs should be monotonically increasing, and the match_summary line should have correct aggregate stats."
    why_human: "Requires running live matches against a game server; cannot verify programmatically."
  - test: "JSONL replay alignment"
    expected: "Timestamps and ticks in the JSONL decision log align with the corresponding .mbreplay file. Decision ticks are a subset of game ticks; latency values are plausible (0.5s to 30s)."
    why_human: "Requires end-to-end match execution to generate both files."
---

# Phase 25: Benchmarking & Replay Verification Report

**Phase Goal:** Every LLM decision is logged and traceable, enabling match comparison across different AI models
**Verified:** 2026-02-19T16:13:37Z
**Status:** passed
**Re-verification:** Yes — after gap closure (plan 25-02 executed 2026-02-19)

## Goal Achievement

Plan 25-01 delivered a correct, complete, and fully-tested `DecisionLogger` module. Plan 25-02 wired that module into `llm_agent.py` at every required integration point. All four phase success criteria are now met in the actual codebase. The 0/4 gap from the initial verification is fully closed.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|---------|
| 1 | Every LLM call is logged with timestamp, reasoning text, actions issued, and a unique decision ID | VERIFIED | `begin_decision` called at line 971 (normal path) and line 1030 (emergency path) in `_call_cycle`. `end_decision` called at lines 1006, 1044, and 1066 consuming result dicts from `_stream_into_queue`/`_batch_into_queue`. Both pipeline methods return structured dicts with reasoning, actions_issued, actions_failed, first_action_time, response_length. |
| 2 | Match-level metrics are tracked: total commands issued, response latency distribution, invalid action rate | VERIFIED | `MatchMetrics` accumulates inside `end_decision` (every call). Latency, issued/failed counts, and emergency flag all recorded. `save()` writes the `match_summary` JSONL line including `latency_mean_sec`, `latency_median_sec`, `latency_p95_sec`, `invalid_action_rate`. |
| 3 | Every server command traces back to a specific LLM decision via decision ID | VERIFIED | `_stream_into_queue` stamps `validated["_decision_id"] = self.decision_logger.current_decision_id` (line 1115). `_batch_into_queue` stamps `act["_decision_id"] = current_did` (lines 1173-1175). `_queue_consumer` pops `_decision_id` before `json.dumps` (line 910) and calls `record_command_sent` with the popped ID (lines 924-929). |
| 4 | Match replay includes full LLM decision history alongside the game replay | VERIFIED | `decision_logger.save(self.log_dir)` called in the `match_end` handler (lines 872-877), wrapped in `try/except` for resilience. `--log-dir` CLI argument wired at line 1240 with default `./decisions`, passed through to `MoltBotsAgent.__init__` as `log_dir` at line 1268. |

**Score:** 4/4 truths verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `agents/decision_logger.py` | DecisionLogger, DecisionRecord, MatchMetrics | VERIFIED | 264 lines. All three classes present. All methods implemented. No stubs. Stdlib only. |
| `agents/tests/test_decision_logger.py` | 10 unit tests | VERIFIED | 10 tests, all pass in 0.02s. No regressions. |
| `agents/llm_agent.py` (instrumented) | DecisionLogger wired into full call cycle | VERIFIED | Import lines 39-41. Instantiation line 616. match_id/model_name set post-handshake lines 675-676. begin_decision lines 971, 1030. end_decision lines 1006, 1044, 1066. _decision_id stamp lines 1115, 1173-1175. record_command_sent lines 924-929. save() lines 873-877. --log-dir lines 1240-1268. |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `agents/llm_agent.py` | `agents/decision_logger.py` | import + instantiation | WIRED | Lines 39-41 (import with try/except fallback). Line 616 (`DecisionLogger(agent_name=agent_name)`). |
| `MoltBotsAgent._handshake` | `DecisionLogger.match_id / model_name` | attribute assignment | WIRED | Lines 675-676 set after `match_start` received — correct ordering (not available at `__init__` time). |
| `MoltBotsAgent._call_cycle` (normal path) | `DecisionLogger.begin_decision` | method call before LLM task launch | WIRED | Lines 971-976: called with `tick`, `is_emergency=False`, `urgency`, `prompt_length`. |
| `MoltBotsAgent._call_cycle` (interrupt path) | `DecisionLogger.end_decision` (interrupted) + `begin_decision` (emergency) | method calls bracketing emergency LLM call | WIRED | Lines 1006-1013 end interrupted decision. Lines 1030-1035 begin emergency decision. Lines 1044-1051 end emergency decision. Strict begin/end pairing maintained. |
| `MoltBotsAgent._call_cycle` (normal path) | `DecisionLogger.end_decision` | method call consuming result dict | WIRED | Lines 1066-1073: reasoning, actions_issued, actions_failed, latency_total, latency_first_action, response_length all populated from `llm_result`. |
| `MoltBotsAgent._stream_into_queue` | `DecisionLogger.current_decision_id` (_decision_id stamp) | property access on validated action | WIRED | Line 1115: `validated["_decision_id"] = self.decision_logger.current_decision_id`. |
| `MoltBotsAgent._batch_into_queue` | `DecisionLogger.current_decision_id` (_decision_id stamp) | property access on each action | WIRED | Lines 1173-1175: loop stamps all actions with `current_did`. |
| `MoltBotsAgent._queue_consumer` | `DecisionLogger.record_command_sent` | method call on action pop + send | WIRED | Lines 909-929: `_decision_id` popped before `json.dumps`, `record_command_sent` called with `decision_id`, `action_type`, `unit_index`, `tick`. |
| `MoltBotsAgent._ws_listener` (match_end) | `DecisionLogger.save` | method call in match_end handler | WIRED | Lines 872-877: `save(self.log_dir)` in try/except. |
| `--log-dir` CLI argument | `MoltBotsAgent.__init__(log_dir=...)` | argparse + constructor | WIRED | Lines 1240-1243 define `--log-dir` with default `./decisions`. Line 1268 passes `log_dir=args.log_dir` to constructor. |

### Requirements Coverage

| Requirement | Status | Blocking Issue |
|-------------|--------|----------------|
| BNCH-01: Every LLM decision logged with timestamp, reasoning, actions issued | SATISFIED | begin_decision/end_decision bracket every LLM call in both streaming and batch modes. |
| BNCH-02: Metrics per match: commands issued, latency distribution, invalid action rate | SATISFIED | MatchMetrics accumulates on every end_decision. save() writes match_summary with all aggregate stats. |
| BNCH-03: Every command traceable to specific LLM call via decision ID | SATISFIED | _decision_id stamped on all queued actions; popped pre-send; record_command_sent called in _queue_consumer. |
| BNCH-04: Match replay includes full LLM decision history | SATISFIED | save() called at match_end with try/except resilience. --log-dir CLI argument configures output directory. |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `agents/llm_agent.py` | 580 | `return []` in JSON parse-failure fallback | Info | Correct behavior for a parse-failure fallback; not a stub. No impact. |

No blockers or warnings found in the new integration code.

### Human Verification Required

#### 1. Side-by-side model comparison

**Test:** Run two matches with different models (e.g., Claude vs GPT-4o) using the same map seed. Inspect both JSONL files.
**Expected:** Each file has one entry per LLM call, decision IDs are monotonically increasing from 0, and the final `match_summary` line has plausible aggregate stats (non-zero latency values, correct command counts).
**Why human:** Requires running live matches against a game server; cannot verify programmatically.

#### 2. JSONL replay alignment

**Test:** After a match, compare the timestamps and tick values in `./decisions/<match_id>_<agent_name>_decisions.jsonl` against the tick sequence in the corresponding `.mbreplay` file.
**Expected:** Decision ticks are a subset of game ticks; latency values are plausible (0.5s to 30s range); command_sent records appear after the decision record for the same decision_id.
**Why human:** Requires end-to-end match execution to generate both files simultaneously.

### Gaps Summary

No gaps. All four success criteria verified against the actual codebase.

The initial verification (2026-02-18) found DecisionLogger entirely orphaned from `llm_agent.py`. Plan 25-02 closed all four gaps by:

1. Importing and instantiating `DecisionLogger` in `MoltBotsAgent.__init__` (line 616), with match_id and model_name set post-handshake.
2. Bracketing every LLM call (normal and emergency paths) with `begin_decision`/`end_decision` in `_call_cycle`. The interrupt path correctly ends the cancelled decision before beginning the emergency decision.
3. Stamping `_decision_id` onto every validated action in `_stream_into_queue` and `_batch_into_queue`, then popping it before `json.dumps` in `_queue_consumer` and calling `record_command_sent` — preventing metadata leakage to the game server while maintaining full traceability.
4. Calling `save(self.log_dir)` in the `match_end` handler inside a `try/except` block, with `--log-dir` as a configurable CLI argument defaulting to `./decisions`.

All 10 DecisionLogger unit tests continue to pass (0.02s).

---

_Verified: 2026-02-19T16:13:37Z_
_Verifier: Claude (gsd-verifier)_
