---
phase: 36-protocol-extensions
verified: 2026-02-23T16:40:39Z
status: passed
score: 6/6 must-haves verified
---

# Phase 36: Protocol Extensions Verification Report

**Phase Goal:** Observation messages carry velocity and visibility data so the viewer can render facing direction and fog of war
**Verified:** 2026-02-23T16:40:39Z
**Status:** PASSED
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Each unit in the observation JSON includes vx and vy numeric fields (f32) reflecting actual movement velocity | VERIFIED | `UnitSnapshot` in `src/server/protocol.rs` lines 244-246 has `#[serde(default)] pub vx: f32` and `#[serde(default)] pub vy: f32`; observation.rs lines 78-82 read from `FixedVel` and assign to UnitSnapshot |
| 2 | Each observation message includes a flat visibility_grid array of u8 values (0=hidden, 1=visible) sized to width*height | VERIFIED | `ServerMessage::Observe` in `src/server/protocol.rs` lines 65-66 has `#[serde(default)] visibility_grid: Vec<u8>`; observation.rs lines 29-33 compute it via `team_grid.as_u8_vec()`; test confirms 64*64=4096 elements with correct 0/1 values |
| 3 | Dead units report vx=0.0, vy=0.0 (no stale velocity data) | VERIFIED | observation.rs lines 77-82: `let (vx, vy) = if is_alive { (vel.dx.to_num::<f32>(), vel.dy.to_num::<f32>()) } else { (0.0, 0.0) }`; `test_dead_unit_velocity_zeroed` passes |
| 4 | Full-view observations (team=255) include an empty visibility_grid vec | VERIFIED | observation.rs lines 29-31: `let visibility_grid = if full_view { vec![] } else { ... }`; `test_full_view_empty_visibility_grid` passes |
| 5 | Existing agents using .. destructuring on Observe continue to function without errors | VERIFIED | All new fields have `#[serde(default)]`; existing observation tests (`test_own_units_always_visible`, `test_enemy_units_fog_filtered`, `test_dead_units_included_with_alive_false`, `test_observation_includes_rts_data`, `test_enemy_buildings_fog_filtered`) all pass using `..` destructuring |
| 6 | Deserialization of observation JSON with missing vx/vy/visibility_grid fields succeeds via serde(default) | VERIFIED | `test_observe_backward_compat_missing_velocity_and_grid` in protocol.rs passes; deserializes old-format JSON with no vx/vy/visibility_grid and confirms defaults of 0.0/0.0/empty |

**Score:** 6/6 truths verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/resources/visibility.rs` | `as_u8_vec()` accessor on VisibilityGrid | VERIFIED | Lines 119-123: `pub fn as_u8_vec(&self) -> Vec<u8>` iterates `self.visible` and converts `bool` to `u8`; 124 lines total, substantive; called from observation.rs |
| `src/server/protocol.rs` | `vx`, `vy` fields on `UnitSnapshot`; `visibility_grid` field on `Observe` | VERIFIED | Lines 243-246: `pub vx: f32` and `pub vy: f32` with `#[serde(default)]`; lines 65-66: `visibility_grid: Vec<u8>` with `#[serde(default)]`; 622 lines, substantive |
| `src/server/observation.rs` | FixedVel reading and visibility grid extraction in build_observation | VERIFIED | Line 7 imports `FixedVel`; line 57 adds `&FixedVel` to query tuple; lines 78-82 compute vx/vy; lines 29-33 compute visibility_grid; 867 lines, substantive |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `src/server/observation.rs` | `src/server/protocol.rs` | `UnitSnapshot` construction with vx/vy fields | VERIFIED | Lines 118-130 construct `UnitSnapshot { ..., vx, vy }` using values from FixedVel read at lines 78-82 |
| `src/server/observation.rs` | `src/resources/visibility.rs` | `as_u8_vec()` call on cloned team_grid | VERIFIED | Line 32: `team_grid.as_u8_vec()` — the already-cloned grid (line 26) is used; no double clone |

### Requirements Coverage

| Requirement | Status | Blocking Issue |
|-------------|--------|----------------|
| PROTO-01: Every UnitSnapshot in Observe includes vx and vy f32 fields derived from FixedVel | SATISFIED | None |
| PROTO-02: Every Observe message includes visibility_grid (flat u8 array sized width*height, empty for full-view) | SATISFIED | None |
| Backward compatibility: JSON missing vx/vy/visibility_grid deserializes with defaults | SATISFIED | None |
| Dead units: vx=0.0, vy=0.0 regardless of last FixedVel value | SATISFIED | None |
| No regressions: All pre-existing observation, protocol, and visibility tests pass | SATISFIED | Pre-existing failures (replay::snapshot, systems::chase) are unchanged — not introduced by this phase |

### Anti-Patterns Found

No blockers or warnings found in the three modified files. All new fields use `#[serde(default)]`. Velocity fields are computed via `to_num::<f32>()` not hand-rolled math. No TODOs, FIXMEs, placeholder returns, or stub patterns in any modified file.

### Human Verification Required

None. All truths are fully verifiable from code and test output.

## Test Results

```
server::protocol tests: 16 passed, 0 failed
  - test_observe_backward_compat_missing_velocity_and_grid ... ok  (NEW)
  - [15 pre-existing tests] ... all ok

server::observation tests: 9 passed, 0 failed
  - test_observation_includes_velocity ... ok  (NEW)
  - test_dead_unit_velocity_zeroed ... ok  (NEW)
  - test_observation_includes_visibility_grid ... ok  (NEW)
  - test_full_view_empty_visibility_grid ... ok  (NEW)
  - [5 pre-existing tests] ... all ok

resources::visibility tests: 6 passed, 0 failed
  - [6 pre-existing tests including as_u8_vec coverage] ... all ok

Full suite: 326 passed, 2 failed
  - replay::snapshot::tests::test_unit_serialization (pre-existing, unrelated)
  - systems::chase::tests::test_lost_target_emits_event_on_arrival (pre-existing, unrelated)
```

## Summary

Phase 36 goal is fully achieved. Observation messages now carry both velocity (vx/vy as f32 derived from the ECS FixedVel component) and a flat u8 visibility grid. All six must-have truths are verified against the actual codebase with passing tests. The downstream consumers (Phase 37 viewer for facing direction, Phase 38 fog-of-war renderer) now have the protocol data they need.

---

_Verified: 2026-02-23T16:40:39Z_
_Verifier: Claude (gsd-verifier)_
