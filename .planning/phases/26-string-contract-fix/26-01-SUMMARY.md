---
phase: 26-string-contract-fix
plan: 01
subsystem: agents
tags: [python, serde, event-handling, unit-type, casing, integration]

# Dependency graph
requires:
  - phase: 22-screen-renderer
    provides: ScreenRenderer with gap log rendering and unit grouping
  - phase: 23-action-translator
    provides: ActionTranslator with type selectors and unit_type filtering
  - phase: 24-command-queue
    provides: Interrupt detection and urgency assessment in llm_agent.py
provides:
  - "Correct snake_case event_type matching across all Python agent files"
  - "Serde externally-tagged envelope unwrapping for event data access"
  - "BuildingUnderAttack interrupt with WorldModel building_id lookup"
  - "Lowercase unit_type matching in screen renderer, action translator, and starter bot"
  - "Updated test fixtures matching server observation format"
affects: []

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Serde envelope unwrap pattern: raw_data.get('VariantName', raw_data) for externally-tagged enums"
    - "Two-casing convention: snake_case/lowercase for observation data, PascalCase for command data"

key-files:
  created: []
  modified:
    - agents/llm_agent.py
    - agents/screen.py
    - agents/action_translator.py
    - agents/world_model.py
    - agents/starter_bot.py
    - agents/tests/test_action_translator.py

key-decisions:
  - "Serde envelope unwrap uses single-key dict detection with isinstance guard"
  - "BuildingUnderAttack interrupt looks up building_type from WorldModel.buildings instead of expecting it in event data"
  - "Unit_type filter comment retains '!Worker' notation for readability while code uses '!worker'"

patterns-established:
  - "Observation-side strings always lowercase/snake_case; command-side strings always PascalCase"
  - "Event data access must unwrap serde externally-tagged envelope before accessing inner fields"

# Metrics
duration: 3min
completed: 2026-02-19
---

# Phase 26 Plan 01: String Contract Fix Summary

**Fixed 3 critical casing mismatches (event_type, unit_type, event data envelope) between Rust server and Python client across 6 files**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-19T23:26:49Z
- **Completed:** 2026-02-19T23:29:41Z
- **Tasks:** 3
- **Files modified:** 6

## Accomplishments
- All event_type comparisons use snake_case matching Rust server serialization (INT-01)
- BuildingUnderAttack interrupt correctly unwraps serde envelope and looks up building_type from WorldModel (INT-02)
- All observation-side unit_type comparisons use lowercase (INT-03)
- Screen renderer correctly groups workers vs army using lowercase "worker"
- Type selectors (all_workers, idle_army, etc.) resolve correctly with lowercase unit_type
- All 64 existing tests pass with updated fixtures

## Task Commits

Each task was committed atomically:

1. **Task 1: Fix event_type casing and event data access** - `7173ac0` (fix)
2. **Task 2: Fix unit_type casing in screen, translator, tests** - `ae18dbb` (fix)
3. **Task 3: Fix starter_bot.py unit_type casing** - `19454a7` (fix)

## Files Created/Modified
- `agents/llm_agent.py` - Fixed event_type casing in _should_interrupt/_assess_urgency, serde envelope unwrap, building_id lookup, lowercase worker filter
- `agents/screen.py` - Fixed _SKIP_EVENT_TYPES to snake_case, _format_server_event with serde unwrap and snake_case, worker/army grouping to lowercase
- `agents/world_model.py` - Fixed BuildingDestroyed event_type check to snake_case
- `agents/action_translator.py` - Fixed _TYPE_SELECTORS to lowercase, _resolve_type_selector !worker filter
- `agents/starter_bot.py` - Fixed worker filter to lowercase
- `agents/tests/test_action_translator.py` - Updated all UnitState fixtures to lowercase unit_type

## Decisions Made
- Serde envelope unwrap uses single-key dict detection: checks `isinstance(raw_data, dict) and len(raw_data) == 1` then extracts the value. Falls back to raw_data if not a single-key dict.
- BuildingUnderAttack interrupt looks up building_type from WorldModel.buildings via building_id, since the event data does not contain building_type.
- The PascalCase enum variant name "BuildingUnderAttack" is correctly used as the serde envelope key (e.g., `raw_data.get("BuildingUnderAttack", raw_data)`), while the event_type field is snake_case "building_under_attack".

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- All known casing mismatches from the v3.0 milestone audit are resolved
- The LLM game client should now correctly detect base attacks, group units, and resolve type selectors during live matches
- No blockers for end-to-end integration testing

---
*Phase: 26-string-contract-fix*
*Completed: 2026-02-19*
