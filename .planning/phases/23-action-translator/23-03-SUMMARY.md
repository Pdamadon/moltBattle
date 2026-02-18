# Plan 23-03 Summary: Failed Action Reporting + Integration with llm_agent.py

**Status:** COMPLETE
**Duration:** ~5 min
**Date:** 2026-02-18

## What Was Done

### Task 1: Integrated ActionTranslator into MoltBotsAgent

Updated `agents/llm_agent.py` to use ActionTranslator for all action processing:

- **Added import:** `ActionTranslator` and `TranslationResult` imported from `agents.action_translator` using the standard `try/except` pattern.
- **Created translator in `__init__`:** `self.translator = ActionTranslator()` alongside existing `self.world`, `self.tracker`, `self.renderer`.
- **Updated `_batch_decision()`:** Replaced `parse_llm_response()` call with `self.translator.translate(response_text, self.world)`. Uses `result.actions` for server commands, iterates `result.failed` to call `self.world.record_failed_command()` for each (cmd, reason) pair, and logs `result.reasoning` at INFO level (truncated to 200 chars).
- **Updated `_stream_decision()`:** Replaced `validate_action()` call with `self.translator.validate_single(raw_action, self.world)`. Uses tuple return: `(validated, None)` -> send action; `(None, reason)` -> call `self.world.record_failed_command()`.
- **Marked legacy functions:** `validate_action()`, `parse_llm_response()`, and their constants (`UNIT_ACTIONS`, `BUILDING_ACTIONS`, `VALID_BUILDING_TYPES`, `VALID_UNIT_TYPES`) marked with `# Legacy -- superseded by ActionTranslator (Phase 23)` comment. Functions retained as reference but NOT called by the agent.
- **Preserved unchanged:** OrderTracker, StreamingActionParser, LLM providers, `build_system_prompt()`, CLI entry point.

### Task 2: Documented failure-reporting contract in action_translator.py

Updated docstrings in `agents/action_translator.py`:

- **`translate()` docstring:** Explicitly states the caller is responsible for reporting `result.failed` entries to `WorldModel.record_failed_command()` and that the translator does not call `record_failed_command()` itself to avoid double-recording.
- **`validate_single()` docstring:** Explicitly states the caller is responsible for recording failures via `WorldModel.record_failed_command()` when it returns `(None, reason)`. Documents the return contract: `(validated_action, None)` if valid, `(None, reason_string)` if invalid.
- **ACTN-08 compliance:** Added `(ACTN-08)` reference to the `translate()` note about no game decisions.

## Verification Results

| Check | Result |
|-------|--------|
| `python -c "from agents.llm_agent import MoltBotsAgent; print('full import OK')"` | PASS |
| `python -m pytest agents/tests/test_action_translator.py -v` | 54/54 PASSED |
| `_batch_decision` uses `translator.translate()` | PASS |
| `_stream_decision` uses `translator.validate_single()` | PASS |
| `result.failed` iterated and `record_failed_command()` called (batch) | PASS |
| `validate_single()` failure -> `record_failed_command()` (streaming) | PASS |
| `result.reasoning` logged at INFO level | PASS |
| Old `parse_llm_response()` / `validate_action()` NOT called by agent | PASS |
| ACTN-08 compliance (no game-decision logic) | PASS |

## Files Changed

| File | Action | Key Changes |
|------|--------|-------------|
| `agents/llm_agent.py` | MODIFIED | Added ActionTranslator import, `self.translator` in `__init__`, rewired `_batch_decision` and `_stream_decision`, marked old functions as legacy |
| `agents/action_translator.py` | MODIFIED | Updated `translate()` and `validate_single()` docstrings with failure-reporting contract |

## Requirements Covered

- **ACTN-06:** Failed actions from `TranslationResult.failed` recorded in WorldModel via `record_failed_command()` -- both batch and streaming paths
- **ACTN-07:** Reasoning text from `TranslationResult.reasoning` logged at INFO level
- **ACTN-08:** No game-decision logic anywhere in the pipeline (documented in 5 places in action_translator.py)

## Decisions Made

| Decision | Rationale |
|----------|-----------|
| Keep legacy functions with comment rather than delete | Less risky; functions serve as reference; can be removed in future cleanup |
| Keep `valid_indices` parameter in method signatures | Backward compatibility; harmless dead parameter; clean removal can happen later |
| Log reasoning truncated to 200 chars | Prevents log flooding from verbose LLM reasoning; matches plan specification |
| Use `reason or "validation_failed"` fallback in streaming | Defensive; ensures a reason is always recorded even if validate_single returns None reason |
| Translator does not call record_failed_command | Avoids double-recording; caller (llm_agent) has the correct tick and owns the WorldModel |

## What's Next

Phase 23 (Action Translator) is now complete. All 3 plans delivered:
- **23-01:** Core ActionTranslator + JSON extraction + protocol conversion (ACTN-01, ACTN-07, ACTN-08)
- **23-02:** Group/selector expansion + validation + building spiral search (ACTN-02, ACTN-03, ACTN-04, ACTN-05)
- **23-03:** Failed action reporting + integration with llm_agent.py (ACTN-06)

Next: Phase 24 (Call Cycle & Command Queue)
