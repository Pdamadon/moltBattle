# Plan 22-03 Summary: Unit Grouping + Enemies + Fog Memory + Can Afford

**Status:** COMPLETE
**Duration:** ~10 min
**Date:** 2026-02-17

## What Was Done

### Task 1: Implemented _render_my_units() with grouping by role and activity + compact index notation

Added `_render_my_units(world, tracker)` method to ScreenRenderer class with:

- **Section header:** `YOUR UNITS:`
- **Workers section:** Groups workers by activity (harvesting minerals, harvesting gas, constructing, idle, moving) with compact index notation (`[0-4] harvesting minerals | [5] harvesting gas`). Uses pipe `|` separator on one line when groups fit, separate lines otherwise.
- **Army section:** Lists army units individually with index, type, position, and activity (`[6] Marine at (85,47) -- attacking`). Shows HP only when damaged (`(45/60 HP)`).
- **Empty check:** Returns `"YOUR UNITS:\n  (none)"` when no alive my-team units exist.

Helper methods added:
- `_format_indices(indices)` -- Compact index notation: `[0-3,5]` for consecutive ranges, `[6,7,9]` for non-consecutive.
- `_worker_activity_label(u)` -- Derives activity label for workers, distinguishing minerals vs gas harvesting via `activity_target.resource_type`.
- `_army_activity_desc(u)` -- Derives activity description for army units, including move target coordinates when available.

Integrated into `render()` between resources/gap_log and buildings.

### Task 2: Implemented _render_can_afford(), _render_enemies(), _render_fog_memory() and finalized render()

**1. COST_TABLE (module-level constant):**
- Maps 16 unit/building names to cost strings (e.g., `"Marine": "50m"`, `"Tank": "150m+50g"`).
- Used by `_render_can_afford()` to show costs alongside affordable items.

**2. _render_can_afford(world) -- SCRN-04:**
- Format: `CAN AFFORD: Marine (50m), Worker (50m), SupplyDepot (100m)`
- Looks up each item in COST_TABLE; shows name without cost if not found.
- Returns empty string when `world.can_afford` is empty (section omitted).

**3. _render_enemies(world) -- SCRN-05:**
- **Section header:** `VISIBLE ENEMIES:`
- Enemy units: `  Marine[5] at (82,50) -- 45/60 HP, attacking`
- Enemy buildings: `  TownHall[1] at (87,48) -- 1500/1500 HP`
- Activity shown for units only when non-idle.
- Construction progress shown for buildings under construction.
- Returns empty string when no visible enemies (section omitted).

**4. _render_fog_memory(world) -- SCRN-06:**
- **Section header:** `ENEMY MEMORY (fog of war):`
- Unit entries: `  Marine at (82,50) -- last seen ~20s ago`
- Building entries: `  TownHall[1] at (87,48) -- last seen ~1.5min ago`
- Staleness: `~Ns ago` for < 60s, `~N.Nmin ago` for >= 60s.
- Uses `world.get_fog_entries()` which returns entries sorted by `last_seen_tick` descending.
- Returns empty string when no fog entries (section omitted).

**5. Finalized render() method:**
All 9 sections in correct order matching `docs/LLM_AGENT_DESIGN.md` Section 4:
1. Header (SCRN-08)
2. Resources (SCRN-01)
3. Gap log (SCRN-02)
4. My units (SCRN-03)
5. My buildings (SCRN-07)
6. Can afford (SCRN-04)
7. Enemies (SCRN-05)
8. Fog memory (SCRN-06)
9. Failed commands (SCRN-09)

## Verification Results

| Check | Result |
|-------|--------|
| `from agents.screen import ScreenRenderer` | PASS |
| `from agents.llm_agent import MoltBotsAgent` | PASS |
| `grep -c '_render_' agents/screen.py` | 19 references (PASS, >7) |
| `grep 'YOUR UNITS\|CAN AFFORD\|VISIBLE ENEMIES\|ENEMY MEMORY'` | All 4 section headers found (PASS) |
| `grep 'COST_TABLE\|_format_indices'` | Both helper structures found (PASS) |
| render() section order matches design doc | Correct (PASS) |
| Empty sections omitted (can_afford, enemies, fog_memory) | All return "" when empty (PASS) |

## Files Changed

| File | Action | Lines |
|------|--------|-------|
| `agents/screen.py` | MODIFIED | +220 lines (COST_TABLE, _render_my_units, _render_can_afford, _render_enemies, _render_fog_memory, helper methods, render() finalization) |

## Requirements Covered

- **SCRN-03:** Units grouped by role (Workers vs Army) and activity, compact index notation for workers, army listed individually with type/position/activity/HP
- **SCRN-04:** Can-afford section with costs from COST_TABLE lookup, omitted when empty
- **SCRN-05:** Visible enemies with HP, position, and activity; enemy buildings with HP and construction progress
- **SCRN-06:** Fog-of-war memory with staleness timestamps (~Ns ago / ~N.Nmin ago), omitted when empty

**All 9 SCRN requirements now covered by the ScreenRenderer:**
- SCRN-01: Resources with income rates (Plan 01)
- SCRN-02: Gap log with deduplication (Plan 02)
- SCRN-03: Unit grouping with compact notation (this plan)
- SCRN-04: Can afford with costs (this plan)
- SCRN-05: Visible enemies with HP/activity (this plan)
- SCRN-06: Fog memory with staleness (this plan)
- SCRN-07: Buildings with production time remaining (Plan 01)
- SCRN-08: Header with tick/elapsed/since-last-look (Plan 01)
- SCRN-09: Failed commands (Plan 02)

## Decisions Made

| Decision | Rationale |
|----------|-----------|
| Use server `activity` field for grouping, not OrderTracker | Server reflects ground truth; OrderTracker reflects intent which may be stale |
| Workers default to "harvesting minerals" when activity_target lacks resource_type | Most common case; gas harvesting should have explicit resource_type from server |
| Army units listed individually (not grouped) | Army units need individual IDs for LLM targeting commands |
| Show HP for all enemy units (not just damaged) | Combat awareness requires knowing enemy HP at all times |
| COST_TABLE as module-level constant | Game costs are server constants, rarely change, already hardcoded in system prompt |
| Fog entries show individual entries (not grouped) | Each fog entry is a distinct remembered entity; grouping would lose position info |

## What's Next

Phase 22 (Screen Renderer) is now complete. All 9 SCRN requirements are implemented.

Next phases:
- **Phase 23 (Action Translator):** Macro expander with validation (Layer 3)
- **Phase 24 (Call Cycle):** Continuous call loop with interrupt & re-orient
