# 21-02 Summary: Object Permanence + Fog-of-War Memory

**Status:** COMPLETE
**Duration:** ~5 min
**Date:** 2026-02-17

## What Was Done

### Task 1: Added FogEntry dataclass and fog memory tracking

Modified `agents/world_model.py` (now 610 lines) with:

**FogEntry dataclass:**
- `entity_type: str` -- "unit" or "building"
- `data: dict` -- last-seen snapshot (unit_type, x, y, hp, max_hp, alive, activity for units; building_type, x, y, hp, max_hp, team for buildings)
- `last_seen_tick: int` -- tick when entity was last visible

**Fog tracking state in WorldModel.__init__():**
- `fog_memory: dict[str, FogEntry]` -- keyed by `"u:{team}:{index}"` for units, `"b:{building_id}"` for buildings
- `_prev_visible_enemy_units: set[str]` -- keys of enemy units seen last tick
- `_prev_visible_enemy_buildings: set[str]` -- keys of enemy buildings seen last tick
- `_prev_enemy_unit_alive: dict[str, bool]` -- last-known alive status per key
- `_prev_enemy_unit_data: dict[str, dict]` -- snapshot data from last tick (for fog entry creation)
- `_prev_enemy_building_data: dict[str, dict]` -- snapshot data from last tick

**`_update_fog_memory()` method (called from ingest()):**
- Builds current enemy unit/building key sets from this tick's observation
- Diffs against previous tick to find disappeared and reappeared entities
- Disappeared alive units -> added to `fog_memory` with last-seen snapshot
- Disappeared dead units (alive=False in previous tick) -> NOT added to fog
- Reappeared units -> removed from `fog_memory`
- Unit identity reuse (same key, different unit_type) -> clears stale fog entry
- Disappeared buildings WITHOUT `BuildingDestroyed` event -> added to fog
- Disappeared buildings WITH `BuildingDestroyed` event -> NOT added to fog (and removed from fog if present)
- Reappeared buildings -> removed from `fog_memory`
- `BuildingDestroyed` events also clear fog entries even if building wasn't in prev visible set

**`get_fog_entries()` helper:**
- Returns `list[tuple[str, FogEntry]]` sorted by `last_seen_tick` (most recent first)
- Optional `entity_type` filter ("unit" or "building")

**Gap log integration:**
- Fog memory update runs BEFORE gap log generation
- Fog keys are snapshotted before update so gap log can correctly classify `unit_returned` vs `unit_spawned` for newly visible enemies
- Lost enemy units are classified as `unit_fogged` (if now in fog_memory) or `unit_died` (if dead in observation or disappeared without fog entry)

## Verification Results

| Check | Expected | Actual |
|-------|----------|--------|
| `from agents.world_model import WorldModel, FogEntry` | imports OK | imports OK |
| Enemy disappears from observation | 1 fog entry | 1 fog entry |
| `fog_memory['u:1:0'].last_seen_tick` | current tick | current tick |
| Dead unit disappears | 0 fog entries | 0 fog entries |
| Reappeared unit | removed from fog | removed from fog |
| Building destroyed (with event) | NOT in fog | NOT in fog |
| Building fogged (no event) | IN fog | IN fog |
| Identity reuse (same key, different type) | stale fog cleared | stale fog cleared |
| Own team units | never in fog | never in fog |
| `get_fog_entries(entity_type='unit')` | filtered list | filtered list |
| `py_compile` world_model.py | No errors | No errors |
| `from agents.llm_agent import MoltBotsAgent` | imports OK | imports OK |

## Key Decisions

| Decision | Rationale |
|----------|-----------|
| Fog memory update runs before gap log | Gap log needs fog_memory state to classify `unit_fogged` vs `unit_died` for lost enemy units |
| Snapshot fog keys before update for gap log | Gap log needs pre-update fog keys to detect `unit_returned` (was in fog before update, but removed after) |
| No staleness threshold or expiry | Plan specifies no expiry; Screen Renderer (Phase 22) handles display of staleness |
| Store `activity` in unit fog data | Gives LLM maximum context about what the enemy was doing when last seen |
| Store `team` in building fog data | Needed by Screen Renderer to distinguish enemy buildings |

## Files Modified

| File | Action | Lines |
|------|--------|-------|
| `agents/world_model.py` | Modified (added FogEntry, _update_fog_memory, get_fog_entries) | 610 (was ~475) |

## What's Next

- **21-03**: Income rates + gap log + failed commands (WMOD-03, WMOD-04, WMOD-06) -- NOTE: already implemented in parallel session
