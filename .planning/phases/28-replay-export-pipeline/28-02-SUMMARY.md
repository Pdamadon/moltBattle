---
phase: 28-replay-export-pipeline
plan: 02
subsystem: replay
tags: [replay, orchestrator, auto-export, json, match-lifecycle]

# Dependency graph
requires:
  - phase: 28-replay-export-pipeline
    plan: 01
    provides: "export_replay_to_json_file() function, enriched ReplayFile format v2"
provides:
  - "Auto-export JSON replay after every match (no manual CLI step)"
  - "recorder.finish() returns (Option<PathBuf>, ReplayFile) for in-memory export"
  - "exports/ subdirectory convention alongside .mbreplay files"
affects:
  - 28-03 (viewer ingestion can now rely on auto-generated JSON files in exports/)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Fire-and-forget export: auto-export failure logged but never crashes orchestrator"
    - "exports/ subdirectory convention for derived artifacts alongside binary replays"

key-files:
  created: []
  modified:
    - "src/replay/recorder.rs"
    - "src/server/orchestrator.rs"

key-decisions:
  - "recorder.finish() returns tuple (Option<PathBuf>, ReplayFile) to avoid save-then-reload roundtrip"
  - "exports/ directory is relative to the .mbreplay file location"
  - "Auto-export silently skipped when no output path (testing mode)"

patterns-established:
  - "Derived artifact directories as subdirectories of primary output (exports/ alongside replays/)"

# Metrics
duration: 2min
completed: 2026-02-20
---

# Phase 28 Plan 02: Auto-Export Integration Summary

**Automatic JSON replay export after match completion via orchestrator hook, eliminating manual replay-export CLI step**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-20T19:56:53Z
- **Completed:** 2026-02-20T19:59:09Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Every match with replay recording now automatically produces a viewer-ready JSON export
- recorder.finish() returns in-memory ReplayFile for zero-cost export (no disk roundtrip)
- Export failures are gracefully handled -- logged as error, never crash the match orchestrator
- exports/ directory auto-created alongside .mbreplay files

## Task Commits

Each task was committed atomically:

1. **Task 1: Update recorder.finish to return ReplayFile** - `b7d54c2` (feat)
2. **Task 2: Add auto-export hook in orchestrator** - `4609897` (feat)

## Files Created/Modified
- `src/replay/recorder.rs` - Changed finish() return type to (Option<PathBuf>, ReplayFile); updated tests for new tuple
- `src/server/orchestrator.rs` - Added import of export_replay_to_json_file; auto-export JSON to exports/ subdirectory after replay save; graceful error handling

## Decisions Made
- recorder.finish() returns a tuple rather than a separate method, keeping the API surface minimal and the orchestrator call site simple
- exports/ directory placed relative to .mbreplay location (not a global path) so replay + export stay co-located
- When no output_path is set (testing mode), export is silently skipped -- no log noise in test runs

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Auto-export pipeline complete -- every match produces both .mbreplay and exports/<match_id>.json
- Viewer (plan 28-03) can directly load JSON files from exports/ directory
- Pre-existing test failure (test_unit_serialization) continues to fail -- unrelated to this plan

---
*Phase: 28-replay-export-pipeline*
*Completed: 2026-02-20*
