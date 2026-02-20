---
phase: 28-replay-export-pipeline
plan: 01
subsystem: replay
tags: [replay, snapshot, export, json, binary-format, postcard, serde]

# Dependency graph
requires:
  - phase: 27-vp-removal-clean-break
    provides: "WinReason enum (Forfeit/Elimination/Surrender/Draw), MatchState without VP"
provides:
  - "Enriched WorldStateData with team_resources, team_upgrades, buildings, events"
  - "Format version 2 with exact-match version check"
  - "Correct v2.0+ unit/building type names in JSON export"
  - "File-output export function (export_replay_to_json_file)"
  - "ExportMetadata with building_counts, unit_counts, win_reason"
affects:
  - 28-02 (auto-export integration uses export_replay_to_json_file)
  - 28-03 (viewer ingestion depends on enriched JSON schema)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Canonical type name functions (unit_type_name, building_type_name) for ID-to-string mapping"
    - "Income rate derivation by diffing consecutive snapshots"
    - "Per-snapshot event slicing by tick range"

key-files:
  created: []
  modified:
    - "src/replay/snapshot.rs"
    - "src/replay/format.rs"
    - "src/cli/export.rs"

key-decisions:
  - "Building position uses FixedPos when available, falls back to Building.position"
  - "Events in snapshot capture ALL events from tick 0; export layer slices per-snapshot"
  - "Income rates derived at export time by diffing consecutive snapshots (no binary format change needed)"
  - "HP stored as I16F16 bits in binary, converted with >> 16 at export"

patterns-established:
  - "unit_type_name(id) and building_type_name(id): single source of truth for type ID mapping"
  - "build_replay_export() shared between stdout and file export"

# Metrics
duration: 5min
completed: 2026-02-20
---

# Phase 28 Plan 01: Snapshot Enrichment & Export Fix Summary

**Enriched binary snapshots with per-team resources/upgrades/buildings/events, fixed JSON export to use v2.0+ PascalCase type names, bumped format to v2**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-20T19:47:06Z
- **Completed:** 2026-02-20T19:52:08Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- WorldStateData now captures complete game state: team resources (minerals, gas, supply), team upgrades (weapon/armor levels, abilities), buildings (type, HP, construction state), and events
- JSON export produces correct v2.0+ PascalCase unit names (Worker, Marine, Marauder, Tank, Firebat, Scout, Disruptor, Sniper) replacing stale v1.0 names
- Format version bumped to 2 with strict exact-match check (rejects both old v1 and future replays)
- File-output export function ready for auto-export integration in plan 02

## Task Commits

Each task was committed atomically:

1. **Task 1: Enrich WorldStateData and serialize_world_state** - `2566858` (feat)
2. **Task 2: Fix export.rs unit type mapping and enrich JSON output** - `df4f103` (feat)

## Files Created/Modified
- `src/replay/snapshot.rs` - Added TeamResourceData, TeamUpgradeData, BuildingStateData, SnapshotEventData structs; enriched WorldStateData and serialize_world_state
- `src/replay/format.rs` - Bumped CURRENT_FORMAT_VERSION to 2; exact version match on load; added old-version rejection test
- `src/cli/export.rs` - Replaced v1.0 unit type mapping with v2.0+ PascalCase; added building/resource/upgrade/event export; added ExportMetadata fields; added export_replay_to_json_file function

## Decisions Made
- Building position resolution: uses FixedPos component when present, falls back to Building.position field for compatibility with test entities that may lack FixedPos
- Events capture strategy: binary snapshot stores ALL events from tick 0 to current; the export layer filters events per-snapshot by tick range (prev_tick, current_tick]
- Income rate computation: derived at export time by diffing mineral/gas totals between consecutive snapshots, with zero-tick guard to prevent division by zero
- Building/unit end-of-match counts: derived from last snapshot's exported buildings and units arrays

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Enriched binary format and correct JSON export ready for plan 02 (auto-export integration)
- export_replay_to_json_file() public function available for orchestrator to call at match end
- Pre-existing test failure (test_unit_serialization) continues to fail due to unit count mismatch -- unrelated to this plan

---
*Phase: 28-replay-export-pipeline*
*Completed: 2026-02-20*
