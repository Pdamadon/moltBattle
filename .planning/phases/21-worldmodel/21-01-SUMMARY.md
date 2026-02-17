# 21-01 Summary: Core WorldModel + Replace GameState

**Status:** COMPLETE
**Duration:** ~5 min
**Date:** 2026-02-17

## What Was Done

### Task 1: Created WorldModel class (agents/world_model.py)

Created `agents/world_model.py` (259 lines) containing:

**Enriched data types (dataclasses):**
- `UnitState`: All existing fields + `activity: str`, `activity_target: dict | None` (Phase 19 SENR-01)
- `BuildingState`: All existing fields (unchanged, defined here to own types)
- `ControlPointState`: All existing fields (unchanged, defined here)
- `ProductionQueueState`: All existing fields + `ticks_remaining: int | None` (Phase 19 SENR-05)
- `ResourceNodeState`: NEW type with `id`, `x`, `y`, `active`, `respawn_ticks_remaining`, `channeling_team`

**WorldModel class:**
- All match metadata (tick, my_team, match_id, map dimensions)
- All current state fields (units, buildings, CPs, production queues, resource nodes, upgrades, VP, resources, events, can_afford)
- Unit tracking (my_unit_ids)
- Match lifecycle (match_ended, winner, win_reason)
- Decision tracking (last_decision_tick, prev_alive_count, prev_cp_owners, enemy_spotted_this_cycle)
- `ingest(msg: dict) -> list[str]` method with identical trigger logic to old `GameState.update_from_observe()`

### Task 2: Replaced GameState in llm_agent.py

Modified `agents/llm_agent.py`:
- Added try/except import for `WorldModel` and data types (handles both `agents.world_model` and `world_model` import paths)
- Removed all old data type classes (`UnitState`, `ControlPointState`, `BuildingState`, `ProductionQueueState`, `GameState`) -- they now live in `world_model.py`
- Kept `OrderTracker` in `llm_agent.py` (tracks client-side commands, not server state)
- Replaced `self.state = GameState()` with `self.world = WorldModel()`
- Replaced all `self.state.` references with `self.world.` (35 occurrences)
- Replaced `self.state.update_from_observe(msg)` with `self.world.ingest(msg)`
- Updated `format_observation()` type annotation from `GameState` to `WorldModel`
- Removed unused `from dataclasses import dataclass, field` import

## Verification Results

| Check | Expected | Actual |
|-------|----------|--------|
| `WorldModel(); print(w.tick, w.minerals, w.can_afford)` | `0 100 []` | `0 100 []` |
| `grep -c "self\.state" agents/llm_agent.py` | `0` | `0` |
| `grep -c "GameState" agents/llm_agent.py` | `0` | `0` |
| `from agents.llm_agent import MoltBotsAgent, format_observation` | `imports OK` | `imports OK` |
| `py_compile` both files | No errors | No errors |

## Key Decisions

| Decision | Rationale |
|----------|-----------|
| Keep `format_observation()` parameter name as `state` | Minimizes changes in function body; all attribute names match between WorldModel and old GameState |
| try/except import pattern for world_model | llm_agent.py is run both as `python agents/llm_agent.py` and as `from agents.llm_agent import ...` |
| Keep `OrderTracker` in llm_agent.py | It tracks client-side commands, not server state; per research doc guidance |
| `from __future__ import annotations` in world_model.py | Forward compatibility for type hints like `dict | None` |

## Files Modified

| File | Action | Lines |
|------|--------|-------|
| `agents/world_model.py` | **CREATED** | 259 |
| `agents/llm_agent.py` | Modified (removed data types, replaced GameState with WorldModel) | ~970 (was ~1122) |

## What's Next

- **21-02**: Object permanence + fog-of-war memory (WMOD-02)
- **21-03**: Income rates + gap log + failed commands (WMOD-03, WMOD-04, WMOD-06)
