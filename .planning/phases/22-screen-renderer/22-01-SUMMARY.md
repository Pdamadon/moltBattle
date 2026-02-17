# Plan 22-01 Summary: Core ScreenRenderer + Header/Resources/Buildings

**Status:** COMPLETE
**Duration:** ~8 min
**Date:** 2026-02-17

## What Was Done

### Task 1: Created agents/screen.py with ScreenRenderer class

Created a new file `agents/screen.py` (140 lines) with the `ScreenRenderer` class containing:

- **`render(world, tracker)`** -- Main entry point. Consumes gap log and failed commands (consume-and-reset pattern for future Plans 22-02/22-03). Composes sections with `"\n\n".join()`.
- **`_render_header(world)`** -- SCRN-08: Shows `=== MOLTBOTS (Tick N | MM:SS elapsed | X.Xs since last look) ===`. Handles "first look" edge case when `last_decision_tick == 0`.
- **`_render_resources(world)`** -- SCRN-01: Shows `RESOURCES: Minerals N (+X/sec) | Gas N (+X/sec) | Supply used/cap`. Handles negative rates (omits `+` prefix).
- **`_render_my_buildings(world)`** -- SCRN-07: Shows each building with type, id, position. Production buildings show active queue with progress and time remaining, or "idle". Constructing buildings show progress. Non-production buildings show HP only when damaged. Returns empty string when no buildings exist.

Uses the same `try/except` import pattern as llm_agent.py for both module and direct execution.

### Task 2: Wired ScreenRenderer into llm_agent.py

- Added `ScreenRenderer` import with `try/except` pattern
- Added `self.renderer = ScreenRenderer()` in `MoltBotsAgent.__init__()`
- Replaced `format_observation(self.world, self.tracker)` with `self.renderer.render(self.world, self.tracker)` in `_make_decision()`
- **Deleted** the entire `format_observation()` function (~130 lines) -- no references remain
- **Removed** macro alerts (strategic advice does not belong in the renderer)
- **Removed** the trailing instruction line (`"JSON array only..."`) -- already covered by system prompt
- **Updated** the system prompt `=== OBSERVATION FORMAT ===` section to describe the new screen sections (header, resources, gap log, units, buildings, can afford, enemies, fog memory, failed commands)

## Verification Results

| Check | Result |
|-------|--------|
| `from agents.screen import ScreenRenderer` | PASS |
| `from agents.llm_agent import MoltBotsAgent` | PASS |
| `grep -c format_observation agents/llm_agent.py` | 0 (PASS) |
| `grep renderer.render agents/llm_agent.py` | Found (PASS) |
| `grep _render_header/_render_resources/_render_my_buildings agents/screen.py` | All 3 found (PASS) |
| Smoke test: header, resources, buildings output | Matches design doc format (PASS) |
| Edge cases: first look, empty buildings, damaged HP, negative income | All correct (PASS) |

## Files Changed

| File | Action | Lines |
|------|--------|-------|
| `agents/screen.py` | NEW | 140 lines |
| `agents/llm_agent.py` | MODIFIED | -135 lines (format_observation removed), +10 lines (import, renderer init, render call, observation format update) |

## Requirements Covered

- **SCRN-01:** Resources with income rates (+X/sec for minerals and gas, supply used/cap)
- **SCRN-07:** Buildings with production progress percentage and time remaining in seconds
- **SCRN-08:** Header with tick number, MM:SS elapsed time, seconds since last LLM call

## Decisions Made

| Decision | Rationale |
|----------|-----------|
| Consume gap_log and failed_commands in render() even though not yet rendered | Prevents accumulation; Plans 22-02/22-03 add rendering |
| Removed macro alerts entirely | Strategic advice violates "renderer does not decide what's important" philosophy |
| Removed trailing instruction line from observation | System prompt already contains priority list and JSON format instruction |
| Updated system prompt observation format section | LLM needs to know what screen sections to expect |

## What's Next

- **Plan 22-02:** Add gap log rendering (`_render_gap_log`) and failed commands rendering (`_render_failed_commands`) -- SCRN-02, SCRN-09
- **Plan 22-03:** Add unit grouping, enemies, fog memory, can afford sections -- SCRN-03, SCRN-04, SCRN-05, SCRN-06
