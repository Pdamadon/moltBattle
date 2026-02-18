# Plan 23-02 Summary: Group/Selector Expansion + Validation + Spiral Search

**Status:** COMPLETE
**Duration:** ~10 min
**Date:** 2026-02-18

## What Was Done

### Task 1: Group/type-selector expansion

Added `_expand_commands(raw_actions, world)` to ActionTranslator, wired into `translate()` between extract and validate stages.

- **Group command expansion (ACTN-02):** Commands with a `units` field (list of unit indices) are expanded into individual commands, one per unit. The `units` field is removed and `unit_id` is set with `{"team": world.my_team, "index": N}`. Supports move, attack, hold, gather, attack_building, and all other action types.
- **Type selector expansion (ACTN-03):** Commands with a `select` field (string) are resolved against WorldModel units. Supports all 11 server-matching selectors: `all_marines`, `all_workers`, `all_marauders`, `all_tanks`, `all_firebats`, `all_scouts`, `all_disruptors`, `all_snipers`, `idle_workers`, `idle_army`, `all_army`. Only alive units from my_team are included. Idle check uses `activity.lower() in ("idle", "")`. Results sorted by unit index for deterministic order. Unrecognized selectors produce a failed entry with reason `"unknown_selector"`.
- **`_expand_single_to_units()`:** Helper that produces individual commands from a group/selector command by copying fields and setting `unit_id`.
- **`_resolve_type_selector()`:** Static method that resolves selector strings to unit_id lists using a lookup table mapping selectors to (type_filter, idle_filter) tuples.

### Task 2: Validation + running resource balance + building spiral search

Added `_validate_commands(expanded, world)` to ActionTranslator, wired into `translate()` after expand. Returns (valid_commands, failed_commands).

- **Unit validation (ACTN-04):** Checks unit_id exists and is alive (O(1) set lookup), forces team to my_team, rejects attack targeting own team.
- **Coordinate clamping:** Coordinates (target_x, target_y, position_x, position_y) are clamped to 0..map_size-1 rather than rejected.
- **Building validation:** Building_id must correspond to an existing building on my_team.
- **Affordability with running resource balance (Pitfall 5):** Tracks `remaining_minerals`, `remaining_gas`, `remaining_supply` during batch validation. Starts at world resources. Each passing produce/build command deducts its cost. Next produce/build checks against running balance. Costs parsed from COST_TABLE imported from screen.py via `_parse_cost()` helper. Supply costs hardcoded in SUPPLY_COSTS dict.
- **Building spiral search (ACTN-05):** `_find_build_position()` checks the requested position first, then spirals outward up to 10-tile radius checking perimeter positions. Validates: footprint within map bounds, no overlap with existing buildings (AABB test). If no valid position found, command fails with `"no_valid_placement"`. Building footprints from balance.ron hardcoded in BUILDING_FOOTPRINTS dict.
- **`validate_single()` upgraded:** Now performs per-action validation (unit/building existence, bounds, team) without running balance tracking, for streaming use.
- **Constants added:** UNIT_ACTIONS, BUILDING_ACTIONS, VALID_UNIT_TYPES, VALID_BUILDING_TYPES, BUILDING_FOOTPRINTS, SUPPLY_COSTS, `_TYPE_SELECTORS`.
- **COST_TABLE imported** from screen.py using same try/except pattern as other imports.

## Verification Results

| Check | Result |
|-------|--------|
| `python -m pytest agents/tests/test_action_translator.py -v` | 54/54 PASSED |
| Group `{"type": "move", "units": [1,2,3], ...}` expands to 3 individual commands | PASS |
| Type selector `{"select": "all_marines", ...}` resolves to matching indices | PASS |
| Dead unit command rejected | PASS |
| Non-existent building rejected | PASS |
| Running resource balance prevents double-counting | PASS |
| Spiral search adjusts blocked build positions | PASS |
| No game-decision logic (ACTN-08) | PASS |

## Files Changed

| File | Action | Lines |
|------|--------|-------|
| `agents/action_translator.py` | MODIFIED | 673 lines (was 168) |
| `agents/tests/test_action_translator.py` | MODIFIED | 877 lines (was 192) |

## Test Coverage

54 tests across 14 test classes:

- **TestPureJsonExtraction** (3 tests): single action, multiple actions, empty array
- **TestReasoningExtraction** (3 tests): reasoning before JSON, multiline reasoning, reasoning only
- **TestCodeFenceStripping** (3 tests): json fence, plain fence, reasoning + fence
- **TestInvalidInput** (5 tests): empty string, whitespace, invalid JSON, object not array, partial JSON
- **TestTranslationResult** (3 tests): dataclass fields, default failed, failed with entries
- **TestGroupExpansion** (4 tests): group move 3 units, group attack 2 units, non-group passthrough, group hold
- **TestTypeSelectorExpansion** (7 tests): all_marines, idle_workers, all_army, idle_army, unknown selector, no matching units, excludes enemy
- **TestUnitValidation** (5 tests): dead unit rejected, nonexistent rejected, alive accepted, team forced, attack own rejected
- **TestCoordinateClamping** (2 tests): out-of-bounds clamped, valid unchanged
- **TestBuildingValidation** (3 tests): nonexistent rejected, enemy rejected, own accepted
- **TestAffordability** (6 tests): affordable passes, unaffordable rejected, running balance minerals, gas, supply, build affordability
- **TestBuildingSpiralSearch** (3 tests): valid position, blocked triggers spiral, no valid placement fails
- **TestValidateSingle** (5 tests): valid action, dead unit, nonexistent building, building action, invalid format
- **TestPassThrough** (2 tests): unknown type passes through, no extra actions

## Requirements Covered

- **ACTN-02:** Group commands with units array expand into individual commands
- **ACTN-03:** Type selectors resolve against WorldModel units and expand
- **ACTN-04:** Commands validated: unit existence/alive, coordinate bounds, building existence, affordability
- **ACTN-05:** Building spiral search finds valid positions within 10-tile radius
- **ACTN-08:** No game-decision logic (enforced by ACTN-08 constraints in docstrings)

## Decisions Made

| Decision | Rationale |
|----------|-----------|
| Import COST_TABLE from screen.py | Reuse existing cost data; don't duplicate |
| Hardcode SUPPLY_COSTS separately | Not in COST_TABLE; supply is a unit-only concept |
| Clamp coordinates rather than reject | Matches existing validate_action behavior in llm_agent.py |
| Unknown action types pass through | Server is the authority; client shouldn't over-reject |
| Valid selector with no matching units = no commands (not failure) | No units matching "all_firebats" is normal, not an error |
| Spiral search as _find_build_position | Named clearly; not a game decision per ACTN-08 |
| validate_single() does not track running balance | Running balance is a batch concept; streaming validates individually |

## What's Next

- **Plan 23-03:** Failed action reporting + integration with llm_agent.py (ACTN-06)
