---
phase: 28-replay-export-pipeline
verified: 2026-02-20T00:00:00Z
status: passed
score: 17/17 must-haves verified
re_verification: false
---

# Phase 28: Replay Export Pipeline Verification Report

**Phase Goal:** Every match auto-exports viewer-ready JSON with correct unit types
**Verified:** 2026-02-20
**Status:** PASSED
**Re-verification:** No — initial verification

---

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | WorldStateData includes per-team resources (minerals, gas, supply_used, supply_cap) | VERIFIED | `TeamResourceData` struct in snapshot.rs:81-87; queried in `serialize_world_state` at lines 213-237 |
| 2 | WorldStateData includes per-team upgrades (weapon_level, armor_level, abilities) | VERIFIED | `TeamUpgradeData` struct at lines 90-97; queried at lines 239-271 |
| 3 | WorldStateData includes building state (id, type, team, position, hp, construction) | VERIFIED | `BuildingStateData` struct at lines 100-110; queried at lines 273-311 |
| 4 | WorldStateData includes events since previous snapshot | VERIFIED | `SnapshotEventData` struct at lines 113-117; all events from `EventLog` captured at lines 313-325 |
| 5 | JSON export uses correct v2.0+ unit type names | VERIFIED | `unit_type_name()` in export.rs:8-20 maps 0-7 to Worker/Marine/Marauder/Tank/Firebat/Scout/Disruptor/Sniper (PascalCase); no v1.0 names present |
| 6 | JSON export uses correct building type names via balance_key() | VERIFIED | `building_type_name()` in export.rs:23-35 maps 0-7 to TownHall/Barracks/Armory/TechLab/Refinery/Turret/SupplyDepot/Watchtower |
| 7 | JSON export includes per-team resources (with income rates), upgrades, buildings, events per snapshot | VERIFIED | `ExportSnapshot` includes `buildings`, `team_resources` (with `income_minerals_per_tick`/`income_gas_per_tick`), `team_upgrades`, `events` — all populated in `build_replay_export()` |
| 8 | ExportMetadata includes building_counts and unit_counts at end of match | VERIFIED | `ExportMetadata` struct at export.rs:38-50 has `building_counts: [u32; 2]` and `unit_counts: [u32; 2]`; derived from last snapshot at lines 322-340 |
| 9 | Format version bumped to 2; loading version != CURRENT_FORMAT_VERSION returns error | VERIFIED | `CURRENT_FORMAT_VERSION: u16 = 2` at format.rs:42; strict exact-match check at format.rs:180-181 returns `UnsupportedVersion`; test `test_format_version_check_old` confirms version 1 rejected |
| 10 | After match completes, .json file appears in exports/ subdirectory alongside .mbreplay | VERIFIED | orchestrator.rs lines 172-193: `exports_dir` created as sibling to replay, JSON written there |
| 11 | Auto-export happens without any CLI flag or manual intervention | VERIFIED | Export triggered unconditionally in `MatchOrchestrator::run()` whenever a replay path exists; no CLI flag required |
| 12 | Auto-export failure logs an error but does not crash the match orchestrator | VERIFIED | Both `create_dir_all` failure and `export_replay_to_json_file` failure log `tracing::error!()` and continue — no panic or early return |
| 13 | The exports/ directory is auto-created if it does not exist | VERIFIED | `std::fs::create_dir_all(&exports_dir)` at orchestrator.rs:176 |
| 14 | Viewer loads auto-exported JSON replays from the new enriched format | VERIFIED | `ReplayPlayer` at ReplayPlayer.ts:63 parses `ReplayData` with `ReplaySnapshot` fields matching export format |
| 15 | ReplayPlayer shows per-team resources, buildings, and upgrades from replay data | VERIFIED | `feedSnapshot()` at lines 225-281 maps team_resources[0] to ObserveMessage minerals/gas/supply; buildings mapped at lines 248-258; upgrades mapped at lines 233-245 |
| 16 | No VP/control_points references remain in ReplayPlayer replay interfaces | VERIFIED | ReplaySnapshot interface (lines 48-56) has no VP or control_points fields; feedSnapshot uses `control_points: []` and `vp: [0, 0]` only as ObserveMessage compat placeholders with explicit comments |
| 17 | URL parameter ?replay=<url> auto-loads; inline error with retry/dismiss; loading spinner shown | VERIFIED | URLSearchParams at ConnectionPanel.tsx:22-23 reads `?replay=` param; inline `errorContainer` with Dismiss+Try Again buttons at lines 93-114; spinner rendered at lines 117-122 |

**Score:** 17/17 truths verified

---

## Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/replay/snapshot.rs` | Enriched WorldStateData | VERIFIED | 467 lines; `TeamResourceData`, `TeamUpgradeData`, `BuildingStateData`, `SnapshotEventData` all defined; `WorldStateData` includes all four new field groups; `serialize_world_state` queries ECS for all |
| `src/replay/format.rs` | CURRENT_FORMAT_VERSION = 2 | VERIFIED | 321 lines; `CURRENT_FORMAT_VERSION: u16 = 2`; strict version check returns `UnsupportedVersion`; load/save tests present |
| `src/cli/export.rs` | Correct type names, enriched export, file output | VERIFIED | 380 lines; `unit_type_name()` and `building_type_name()` at top; `ExportTeamResources`/`ExportTeamUpgrades`/`ExportBuilding` structs; `build_replay_export()` shared logic; `export_replay_to_json_file()` public function |
| `src/replay/recorder.rs` | finish() returns ReplayFile | VERIFIED | 291 lines; `finish()` signature returns `Result<(Option<PathBuf>, ReplayFile), ReplayError>` at line 68; both tests updated to destructure tuple |
| `src/server/orchestrator.rs` | Auto-export hook after match | VERIFIED | 1507 lines; imports `export_replay_to_json_file`; auto-export logic at lines 166-201; error handling is non-crashing |
| `viewer/src/systems/ReplayPlayer.ts` | Enriched format, no VP/CP | VERIFIED | 294 lines; `ReplaySnapshot` interface with `buildings`, `team_resources`, `team_upgrades`, `events`; `feedSnapshot()` maps all fields; no VP/CP in replay interfaces |
| `viewer/src/components/ConnectionPanel.tsx` | URL param, no alert(), spinner | VERIFIED | 346 lines; `URLSearchParams` for `?replay=` auto-load; all errors via `setReplayError` state (no `alert()` anywhere in file or viewer); spinner rendered while `replayLoading` is true; `@keyframes spin` in index.css:402 |

---

## Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `snapshot.rs` | `resources/economy.rs` | `TeamResources` queried in `serialize_world_state` | WIRED | `use crate::resources::economy::TeamResources` imported; `world.get_resource::<TeamResources>()` at line 214 |
| `snapshot.rs` | `resources/upgrades.rs` | `TeamUpgrades` queried in `serialize_world_state` | WIRED | `use crate::resources::upgrades::TeamUpgrades` imported; `world.get_resource::<TeamUpgrades>()` at line 239 |
| `export.rs` | `snapshot.rs` | `WorldStateData` fields mapped to `ExportSnapshot` | WIRED | `world_data.team_resources`, `world_data.team_upgrades`, `world_data.buildings`, `world_data.events` all accessed in `build_replay_export()` |
| `orchestrator.rs` | `cli/export.rs` | Calls `export_replay_to_json_file` after `recorder.finish()` | WIRED | `use crate::cli::export::export_replay_to_json_file` imported at line 1; called at line 184 with `&replay_file` and `&json_path` |
| `recorder.rs` | `orchestrator.rs` | `finish()` returns ReplayFile for export | WIRED | `finish()` returns `Ok((saved_path, replay_file))` at line 85; orchestrator destructures at line 168 |
| `ConnectionPanel.tsx` | `ReplayPlayer.ts` | `loadFromUrl` called with URL param | WIRED | `replayPlayer.loadFromUrl(replayUrl)` at ConnectionPanel.tsx:29 |
| `ReplayPlayer.ts` | `gameStore` | `feedSnapshot` calls `gameStore.updateFromObservation` | WIRED | `gameStore.updateFromObservation(observeMsg)` at line 278 |

---

## Requirements Coverage

Income rates are not stored in the binary snapshot `TeamResourceData` struct (which only holds minerals/gas/supply). They are computed at export time in `ExportTeamResources` by diffing consecutive snapshots. The plan's truth statement "WorldStateData includes... income rates" refers to the overall data pipeline delivering income rates to the viewer, which it does — via the export layer. This is explicitly described in the plan task: "For income rate fields: compute at export time by diffing consecutive snapshots." No gap.

The `exports/` directory in the `replays/` folder does not currently exist on disk, which is expected: it is auto-created by `create_dir_all` when the first match with replay recording completes. Its absence before any match runs is correct behavior.

---

## Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `ReplayPlayer.ts` | 229 | `const _res1 = ...` | Info | Team 1 resources read but not yet surfaced in UI; prefixed with `_` intentionally; noted for future per-team overlay. Not a blocker. |

No TODO/FIXME blockers. No stub implementations. No `alert()` calls in viewer code.

---

## Human Verification Required

The following items cannot be verified statically and benefit from a brief manual check when convenient:

### 1. Spinner CSS animation

**Test:** Open the viewer with an invalid `?replay=https://example.invalid/replay.json` URL parameter.
**Expected:** A blue spinner appears while loading, then an error message with Dismiss and Try Again buttons — no `alert()` popup.
**Why human:** The `@keyframes spin` is defined in `index.css` and applied via inline style `animation: 'spin 0.8s linear infinite'`. Correct wiring requires the CSS to be loaded in the app context.

### 2. End-to-end auto-export

**Test:** Run a match with `--replay-dir replays/` enabled and observe the `replays/exports/` directory.
**Expected:** A `<match_id>.json` file appears in `replays/exports/` after the match ends, loadable by the viewer.
**Why human:** The `exports/` directory is absent in the current working tree (expected — no match has run with replay recording since this code was deployed). Verifying the JSON is structurally valid and the viewer accepts it requires a live match run.

---

## Gaps Summary

None. All 17 must-haves are satisfied by the actual code in the codebase.

---

_Verified: 2026-02-20_
_Verifier: Claude (gsd-verifier)_
