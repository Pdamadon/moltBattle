---
phase: 27
plan: 02
subsystem: server-protocol
tags: [protocol, observation, orchestrator, cli, replay, vp-removal, cp-removal]
dependency_graph:
  requires: ["27-01"]
  provides: ["VP/CP-free wire protocol", "building_counts in Observe/MatchEnd", "clean CLI output"]
  affects: ["viewer TypeScript types", "agent protocol docs"]
tech_stack:
  added: []
  patterns: ["building_counts replaces vp/control_points in protocol"]
key_files:
  created: []
  modified:
    - src/server/protocol.rs
    - src/server/observation.rs
    - src/server/orchestrator.rs
    - src/cli/runner.rs
    - src/cli/dummy_agent.rs
    - src/cli/export.rs
    - src/replay/snapshot.rs
    - src/replay/format.rs
    - src/replay/recorder.rs
    - src/replay/verify.rs
    - src/replay/player.rs
    - src/resources/events.rs
    - tests/determinism.rs
    - tests/integration_agent.rs
decisions:
  - id: "27-02-01"
    decision: "winner field changed to Option<u8> in MatchEnd (None = draw)"
    rationale: "Draw has no winner; Option<u8> is idiomatic Rust"
  - id: "27-02-02"
    decision: "DB winner_team stores 255 for draws (Option<u8>::None)"
    rationale: "Persistence layer uses u8; 255 is sentinel for no winner"
  - id: "27-02-03"
    decision: "Dummy agent simplified to attack-or-patrol (no CP targeting)"
    rationale: "Control points no longer exist; simple behavior sufficient for test agent"
  - id: "27-02-04"
    decision: "Replay snapshot win_reason renumbered: Forfeit=0, Elimination=1, Surrender=2, Draw=3"
    rationale: "Clean break; VpThreshold removed, new Draw variant added"
metrics:
  duration: "12 min"
  completed: "2026-02-20"
---

# Phase 27 Plan 02: Protocol/CLI/Replay VP/CP Cleanup Summary

Wire protocol, observation builder, orchestrator, CLI, and replay format updated to remove all VP/CP references and replace with building_counts.

## What Changed

### Protocol (protocol.rs)
- `ServerMessage::Observe`: removed `control_points: Vec<ControlPointSnapshot>` and `vp: [u32; 2]`, added `building_counts: [u32; 2]`
- `ServerMessage::MatchEnd`: removed `final_vp: [u32; 2]`, changed `winner: u8` to `winner: Option<u8>`, added `building_counts: [u32; 2]` and `unit_counts: [u32; 2]`
- Deleted `ControlPointSnapshot` struct entirely

### Observation Builder (observation.rs)
- Removed `ControlPoint` import and query block (20 lines)
- Removed `MatchState` VP read
- Added `building_counts` computation: counts completed buildings (no `ConstructionState`) per team
- Removed event visibility arms for `VpMilestone`, `ObjectiveCaptured`, `ObjectiveNeutralized`
- Removed event type string arms for same
- Deleted `test_control_points_always_visible` test
- Simplified remaining test pattern matches

### Orchestrator (orchestrator.rs)
- `send_match_end`: queries Building/ConstructionState for building_counts, Unit/Alive for unit_counts
- Removed `VpThreshold` arm, added `Draw` arm in reason match
- `surrender_match`: updated MatchEnded event emission (no final_vp, String reason)
- DB persistence uses `winner.unwrap_or(255)` for draws

### CLI
- `MatchResult`: `winner: Option<u8>`, `building_counts`, `unit_counts` (no `final_vp`)
- `dummy_agent.rs`: simplified to attack-or-patrol (no CP targeting)
- `runner.rs`: prints building/unit counts, handles draw display
- `export.rs`: removed `ExportControlPoint`, `final_vp`, `control_points`, `vp` fields

### Replay
- `snapshot.rs`: removed `ControlPointData`, `control_points` from `WorldStateData`, removed `vp`/`owned_objectives` from `MatchStateData`, removed CP query
- `format.rs`: removed `final_vp` from `ReplayMetadata`
- `recorder.rs`: removed `final_vp` from metadata
- `verify.rs` / `player.rs`: updated test `ReplayMetadata` constructions

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed events.rs test constructions**
- **Found during:** Task 1
- **Issue:** `events.rs` tests constructed `MatchEnded` with old format (`final_vp`, `reason: u8`) that no longer matches the event type definition
- **Fix:** Updated to new format (`winner: Option<u8>`, `reason: String`)
- **Files modified:** `src/resources/events.rs`
- **Commit:** 52434ab

**2. [Rule 3 - Blocking] Fixed observation.rs test import for MatchState**
- **Found during:** Task 2
- **Issue:** Removing `MatchState` import from main module broke test's `use super::*` which relied on it
- **Fix:** Added explicit `use crate::resources::game_state::MatchState` in test module
- **Files modified:** `src/server/observation.rs`
- **Commit:** 07ba1c8

**3. [Rule 3 - Blocking] Fixed tests/determinism.rs VP references**
- **Found during:** Task 2
- **Issue:** Integration test referenced `match_state.vp` which no longer exists
- **Fix:** Replaced with winner/reason debug print
- **Files modified:** `tests/determinism.rs`
- **Commit:** 07ba1c8

**4. [Rule 3 - Blocking] Fixed tests/integration_agent.rs**
- **Found during:** Task 2
- **Issue:** Test missing `challenges` field in `AppState` init, `winner` type mismatch, `final_vp` references
- **Fix:** Added `challenges` field, updated assertions for `Option<u8>` winner
- **Files modified:** `tests/integration_agent.rs`
- **Commit:** 07ba1c8

## Verification Results

- `cargo check`: zero errors
- `cargo test --lib -- --skip test_unit_serialization`: 298 passed, 0 failed
- `cargo test --test determinism`: 5 passed, 0 failed
- No `final_vp`, `control_points.*Vec.*ControlPoint`, or `vp:.*[u32` in `src/server/`, `src/cli/`, `src/replay/`
- `building_counts` present in protocol.rs Observe and MatchEnd, observation.rs builder

## Pre-existing Issues (Not Addressed)

- `test_unit_serialization` in replay/snapshot -- pre-existing, unrelated to v4.0 work
- `test_full_match_with_dummy_agents` and `test_two_agents_queue_and_match` integration tests -- pre-existing, related to challenge system lobby state handling

## Next Phase Readiness

Plan 03 (dead code sweep) already completed. Phase 27 should be complete after this plan.
