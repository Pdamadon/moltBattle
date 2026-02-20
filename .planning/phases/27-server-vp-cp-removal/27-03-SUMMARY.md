# Phase 27 Plan 03: Remove Legacy Python Agent Methods Summary

**One-liner:** Removed validate_action, parse_llm_response, and associated dead constants from llm_agent.py (155 lines of dead code)

## Metadata

- **Phase:** 27 - Server VP/CP Removal
- **Plan:** 03
- **Subsystem:** agents (Python LLM agent)
- **Tags:** cleanup, dead-code, python
- **Duration:** ~1 min
- **Completed:** 2026-02-20

## What Was Done

### Task 1: Remove legacy validate_action and parse_llm_response from llm_agent.py

Removed the entire legacy validation/parsing block from `agents/llm_agent.py`:

- **`validate_action` function** (97 lines) -- Validated and sanitized individual action dicts. Superseded by `ActionTranslator.validate_single()` in Phase 23.
- **`parse_llm_response` function** (41 lines) -- Parsed complete LLM text responses into validated action lists. Superseded by `ActionTranslator.translate()` in Phase 23.
- **Legacy constants** (4 lines) -- `UNIT_ACTIONS`, `BUILDING_ACTIONS`, `VALID_BUILDING_TYPES`, `VALID_UNIT_TYPES`. These were duplicates of identical constants already defined in `action_translator.py`.
- **`import re`** (1 line) -- Only used by `parse_llm_response`; no other code in the file uses the `re` module.
- **Legacy comment block** (4 lines) -- The "Legacy -- superseded by ActionTranslator" section header.

**Total: 155 lines deleted, 0 lines added.**

**Commit:** `82ab996` -- `refactor(27-03): remove legacy validate_action and parse_llm_response from llm_agent.py`

## Verification

1. `python3 -c "import ast; ast.parse(open('agents/llm_agent.py').read()); print('OK')"` -- printed OK
2. `grep -rn "validate_action\|parse_llm_response" agents/` -- returned no matches
3. Confirmed `import re` was the only unused import (only used inside `parse_llm_response`)

## Decisions Made

| Decision | Rationale |
| --- | --- |
| Remove legacy constants along with functions | `UNIT_ACTIONS`, `BUILDING_ACTIONS`, `VALID_BUILDING_TYPES`, `VALID_UNIT_TYPES` were only used by the removed functions; identical copies exist in `action_translator.py` |
| Remove `import re` | Only used by `parse_llm_response`; no other code in the file uses regex |

## Deviations from Plan

None -- plan executed exactly as written.

## Key Files

- **Modified:** `agents/llm_agent.py` -- Removed 155 lines of dead legacy code

## Next Phase Readiness

No blockers. The Python agent file is now clean of pre-v3.0 dead code. The `validate_action`/`parse_llm_response` blocker noted in STATE.md is resolved.
