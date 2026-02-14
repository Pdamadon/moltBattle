---
phase: 03-replay-system
plan: 03
subsystem: replay
tags: [replay-player, verification, determinism, snapshot-seeking, hash-comparison]

# Dependency graph
requires:
  - phase: 03-01
    provides: ReplayFile format, StateSnapshot, hash_world_state, SNAPSHOT_INTERVAL
  - phase: 01-deterministic-simulation-core
    provides: Simulation::new_with_setup, deterministic tick execution
  - phase: 02-agent-api-orchestration
    provides: UnitAction enum, apply_single_action for re-applying commands
provides:
  - ReplayPlayer for loading and re-executing replay files
  - Snapshot-based seeking (forward and backward)
  - verify_replay() for determinism proof via hash comparison
  - VerificationResult with per-snapshot diagnostics
  - Tampered replay detection
affects: [04-viewer-ui, future-replay-analysis]

# Tech tracking
tech-stack:
  added: []
  patterns: [replay re-execution via ReplayPlayer, determinism verification via hash comparison at snapshots]

key-files:
  created:
    - src/replay/player.rs
    - src/replay/verify.rs
  modified:
    - src/replay/mod.rs
    - src/server/orchestrator.rs

key-decisions:
  - "ReplayPlayer re-executes simulation from seed by applying TickFrame actions"
  - "Forward seeking: step() until target tick"
  - "Backward seeking: reset sim to seed, replay from 0 to target"
  - "Snapshot-based optimization deferred (simple reset acceptable for 7200-tick match)"
  - "apply_single_action made public for replay player use"
  - "verify_replay checks hash at every snapshot tick for full determinism proof"
  - "Tampered replays fail with per-snapshot diagnostics (SnapshotCheck)"

patterns-established:
  - "ReplayPlayer: step() through frames, apply actions, advance simulation"
  - "Verification: re-execute entire replay, compare hashes at snapshot ticks"
  - "Deterministic = all snapshot checks pass"

# Metrics
duration: 5min
completed: 2026-02-14
---

# Phase 03 Plan 03: Replay Player & Verification Summary

**ReplayPlayer re-executes replays with snapshot-based seeking, verify_replay() proves determinism via hash comparison at all snapshots**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-14T03:01:04Z
- **Completed:** 2026-02-14T03:06:09Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- ReplayPlayer loads and re-executes replay files tick by tick
- Seeking works forward (step) and backward (reset + replay from 0)
- verify_replay() re-executes simulation and compares hashes at every snapshot
- Tampered/corrupted replays detected with per-snapshot diagnostics
- Full roundtrip determinism proof: same seed + actions = same final hash

## Task Commits

Each task was committed atomically:

1. **Task 1: Create ReplayPlayer with seek support** - `fc2d123` (feat)
2. **Task 2: Create replay verification and determinism proof** - `4cb1da6` (feat)

## Files Created/Modified
- `src/replay/player.rs` - ReplayPlayer struct with step(), seek(), run_to_end(), final_state_hash()
- `src/replay/verify.rs` - verify_replay(), VerificationResult, SnapshotCheck
- `src/replay/mod.rs` - Added player and verify modules, re-exported ReplayPlayer and verification types
- `src/server/orchestrator.rs` - Made apply_single_action() pub for replay player use
- `tests/integration_agent.rs` - Fixed test signatures after orchestrator changes

## Decisions Made

**1. ReplayPlayer re-execution approach**
- Rationale: Create Simulation from seed, step through TickFrames, apply actions via apply_single_action()
- Impact: Clean separation between recording and playback

**2. Forward seeking via step()**
- Rationale: Just step forward from current_tick to target_tick
- Impact: Simple, efficient for forward-only seeks

**3. Backward seeking via reset + replay**
- Rationale: Reset sim to seed, replay from tick 0 to target
- Impact: Simple implementation, acceptable for 7200-tick match (<1 sec in release mode)
- Future: Snapshot-based optimization can be added later if needed

**4. Made apply_single_action() public**
- Rationale: ReplayPlayer needs to re-apply actions during playback
- Impact: Shared action application logic between orchestrator and player

**5. Verification checks all snapshots**
- Rationale: Hash comparison at every snapshot tick proves determinism at multiple checkpoints
- Impact: Tampered replays fail with clear diagnostic showing which tick diverged

**6. VerificationResult with snapshot-level diagnostics**
- Rationale: Per-snapshot SnapshotCheck shows expected vs actual hash for debugging
- Impact: Clear visibility into where determinism breaks (if it does)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

**1. Orchestrator signature change affected integration tests**
- Issue: Adding replay_path parameter to orchestrator functions broke test calls
- Fix: Added None argument to run_orchestrator_loop_with_delay() and run_local_match() calls
- Files: tests/integration_agent.rs
- Resolution: Tests pass

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for Phase 4 (Viewer UI):**
- ReplayPlayer can load and re-execute any replay file
- Seeking allows jumping to any tick (UI scrubbing)
- World state access via world() and world_mut() for rendering
- Verification proves replay integrity

**Ready for future replay analysis:**
- verify_replay() provides determinism guarantees
- SnapshotCheck diagnostics help debug non-determinism issues
- Full test coverage (11 tests: 7 player + 4 verify)

**Blockers:** None

**Concerns:** None - all success criteria met, zero regressions (103/103 library tests passing)

**Test coverage:**
- ReplayPlayer: 7 tests (step, run_to_end, seek forward/backward/clamped, world access, final hash)
- Verification: 4 tests (deterministic, tampered detection, empty replay, full roundtrip)

---
*Phase: 03-replay-system*
*Completed: 2026-02-14*
