# Plan 22-02 Summary: Gap Log + Failed Commands

**Status:** COMPLETE
**Duration:** ~5 min
**Date:** 2026-02-17

## What Was Done

### Task 1: Implemented _render_gap_log() with deduplication and chronological ordering

Added `_render_gap_log(world, gap_entries)` method to ScreenRenderer class with:

- **Section header:** `WHAT HAPPENED SINCE LAST LOOK:`
- **State transitions (always rendered):** `unit_spawned`, `unit_died`, `unit_fogged`, `unit_returned`, `building_started`, `building_completed`, `building_destroyed`, `cp_changed` -- each with human-readable descriptions including unit types, positions, team context
- **Server events (non-duplicate, rendered):** `UnitUnderAttack`, `BuildingUnderAttack`, `TargetLost`, `UpgradeComplete`, `WorkerReassigned`, `MineralPatchDepleted`
- **Server events (duplicate, skipped):** `UnitDied`, `UnitProduced`, `BuildingComplete`, `BuildingDestroyed`, `ObjectiveCaptured`, `ObjectiveNeutralized`
- **command_failed entries skipped** -- handled separately by `_render_failed_commands()`
- **Chronological sorting:** By tick ascending, then by type priority (combat > events > production > vision > control points)
- **Empty check:** Returns empty string when no renderable entries exist, so section is omitted entirely

Helper methods added:
- `_format_gap_entry()` -- dispatcher for entry types
- `_format_server_event()` -- handles server event deduplication and formatting
- `_format_unit_spawned()`, `_format_unit_died()`, `_format_unit_fogged()`, `_format_unit_returned()` -- unit state transitions with WorldModel lookups
- `_format_building_started()`, `_format_building_completed()`, `_format_building_destroyed()` -- building state transitions
- `_format_cp_changed()` -- control point ownership changes
- `_lookup_unit_by_key()` -- static helper to find a unit by gap-log key format `u:{team}:{index}`

Integrated into `render()` after resources section:
```python
if gap_entries:
    rendered_gap = self._render_gap_log(world, gap_entries)
    if rendered_gap:
        sections.append(rendered_gap)
```

### Task 2: Implemented _render_failed_commands()

Added `_render_failed_commands(failed_cmds)` method with:

- **Section header:** `FAILED COMMANDS (last batch):`
- **Per-command format:** `  - {summary}: "{reason}"`
- **Human-readable summaries** for all command types: produce, build, move, attack, attack_building, gather, research, plus fallback for unknown types
- **Empty check:** Returns empty string when no failures exist

Helper method added:
- `_summarize_command()` -- static method creating human-readable command summaries

Integrated into `render()` as the LAST section before join:
```python
if failed_cmds:
    sections.append(self._render_failed_commands(failed_cmds))
```

## Verification Results

| Check | Result |
|-------|--------|
| `from agents.screen import ScreenRenderer` | PASS |
| `grep _render_gap_log agents/screen.py` | Found (PASS) |
| `grep _render_failed_commands agents/screen.py` | Found (PASS) |
| `grep 'WHAT HAPPENED' agents/screen.py` | Found (PASS) |
| `grep 'FAILED COMMANDS' agents/screen.py` | Found (PASS) |
| `grep 'UnitDied\|UnitProduced\|BuildingComplete\|BuildingDestroyed' agents/screen.py` | Skip logic present (PASS) |
| `grep 'UnitUnderAttack\|TargetLost\|UpgradeComplete' agents/screen.py` | Non-duplicate events rendered (PASS) |

## Files Changed

| File | Action | Lines |
|------|--------|-------|
| `agents/screen.py` | MODIFIED | +295 lines (gap log rendering, failed commands rendering, helper methods) |

## Requirements Covered

- **SCRN-02:** Gap log renders state transitions with human-readable descriptions; deduplicates overlapping server events; sorted chronologically; section omitted when empty
- **SCRN-09:** Failed commands show action type, key params, and reason; section omitted when empty

## Decisions Made

| Decision | Rationale |
|----------|-----------|
| Skip unknown server event types | Avoids noise from unrecognized events; only render explicitly handled types |
| Static `_lookup_unit_by_key` helper | Reusable across gap log formatting methods; parses `u:{team}:{index}` key format |
| Type priority dict as class attribute | Shared across all instances; defines sort order within same tick |
| Failed commands as last section | Most recent context appears at bottom of screen, easy to see |
| `_summarize_command` as static method | Pure function with no instance state dependency |

## What's Next

- **Plan 22-03:** Add unit grouping, enemies, fog memory, can afford sections -- SCRN-03, SCRN-04, SCRN-05, SCRN-06
