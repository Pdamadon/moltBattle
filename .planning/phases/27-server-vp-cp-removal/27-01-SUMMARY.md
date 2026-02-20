---
phase: 27-server-vp-cp-removal
plan: 01
subsystem: simulation-core
tags: [rust, game-state, win-conditions, cleanup]
dependency-graph:
  requires: []
  provides: [clean-match-state, elimination-only-win, draw-on-timeout, no-vp-cp-systems]
  affects: [27-02, 27-03]
tech-stack:
  added: []
  patterns: [building-elimination-only, draw-on-timeout]
key-files:
  created: []
  modified:
    - src/systems/mod.rs
    - src/components/objective.rs
    - src/resources/game_state.rs
    - src/types/event.rs
    - src/simulation/tick.rs
    - src/simulation/setup.rs
  deleted:
    - src/systems/objectives.rs
decisions:
  - id: draw-on-timeout
    choice: "Time limit reached = Draw with no winner (not tiebreaker)"
    context: "VP tiebreaker removed, no replacement metric needed"
  - id: string-reason
    choice: "MatchEnded.reason changed from u8 to String"
    context: "Clearer than magic numbers, clean break allows schema change"
  - id: 40min-limit
    choice: "Default match duration set to 40 minutes (24000 ticks at 10Hz)"
    context: "Doubled from 20 minutes since elimination is now the only win path"
metrics:
  duration: "4m 19s"
  completed: "2026-02-20"
---

# Phase 27 Plan 01: Remove VP/CP Systems Summary

**One-liner:** Deleted VP/control-point systems, cleaned MatchState of VP fields, reconnected system chain death->channeling, 40-min draw timeout

## What Was Done

### Task 1: Remove VP/CP systems, components, and game state fields
- **Deleted** `src/systems/objectives.rs` entirely (capture_system, vp_generation_system, spawn_control_points, and all tests)
- **Removed** `pub mod objectives;` from `src/systems/mod.rs`
- **Removed** `ControlPoint` struct and impl from `src/components/objective.rs` (kept ResourceNode, Channeling)
- **Rewrote** `src/resources/game_state.rs`:
  - Removed `VpThreshold` and `TimeLimit` from WinReason, added `Draw`
  - Removed `vp: [u32; 2]` and `owned_objectives: [u8; 2]` fields from MatchState
  - Removed `add_vp`, `check_time_limit_with_tiebreaker` methods
  - New `check_time_limit` sets winner=None, reason=Draw
  - Removed 5 VP-related tests, added `test_time_limit_draw`
- **Rewrote** `src/types/event.rs`:
  - Removed `CaptureProgressChanged`, `ObjectiveCaptured`, `ObjectiveNeutralized`, `VpMilestone` variants
  - Changed `MatchEnded` from `{winner, final_vp, reason: u8}` to `{winner, reason: String}`
  - Updated `lod_level()` match arms and test

### Task 2: Reconnect system chain and update win check
- **Removed** capture_system/vp_generation_system from system ordering chain
- **Reconnected** chain: `death_system -> channeling_system` (no gap)
- **Updated** `MatchConfig::default()` to 24000 ticks (40 minutes at 10Hz)
- **Simplified** `win_check_system`:
  - Removed `balance: Res<BalanceConfig>` and `units: Query<...>` parameters
  - Removed entire resource value tiebreaker calculation block
  - Elimination emits `reason: "elimination".to_string()`
  - Time limit emits `reason: "draw".to_string()`
- **Removed** `spawn_control_points` call from `setup_match`

## Deviations from Plan

None -- plan executed exactly as written.

## Decisions Made

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Draw on timeout | No winner, WinReason::Draw | VP tiebreaker removed; no replacement metric |
| MatchEnded reason type | String instead of u8 | Clean break, more readable than magic numbers |
| 40-min default | 24000 ticks at 10Hz | Doubled from 20 min since elimination is now sole win path |

## Verification Results

1. `cargo check` errors only in downstream files (orchestrator.rs, observation.rs, snapshot.rs, recorder.rs) -- Plan 02 scope
2. `src/systems/objectives.rs` confirmed deleted
3. No references to `capture_system`, `vp_generation_system`, or `spawn_control_points` anywhere in src/
4. No references to removed types in modified files (downstream only, Plan 02)
5. `grep "24000" src/simulation/tick.rs` confirms 40-minute time limit

## Next Phase Readiness

Plan 02 must fix downstream consumers: orchestrator.rs, observation.rs, snapshot.rs, recorder.rs, and any CLI files referencing removed VP/CP types. Plan 03 handles final dead-code sweep.
