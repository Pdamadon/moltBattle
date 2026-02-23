---
phase: 35-server-simulation
verified: 2026-02-23T07:25:36Z
status: passed
score: 13/13 must-haves verified
gaps: []
---

# Phase 35: Server Simulation Verification Report

**Phase Goal:** Units occupy space realistically — they separate when overlapping, route around clusters, and automatically fire at enemies when idle
**Verified:** 2026-02-23T07:25:36Z
**Status:** PASSED
**Re-verification:** No — initial verification

---

## Goal Achievement

### Observable Truths

| #  | Truth                                                                                                       | Status     | Evidence                                                                                                  |
|----|-------------------------------------------------------------------------------------------------------------|------------|-----------------------------------------------------------------------------------------------------------|
| 1  | Two units on the same tile are nudged apart each tick and never permanently stack                            | VERIFIED   | `collision_separation_system` in `src/systems/collision.rs` — pairwise nudge within tile groups, 4 tests pass |
| 2  | Collision separation is deterministic — same inputs always produce same outputs regardless of ECS order     | VERIFIED   | snapshot sorted by UnitId before processing; `test_collision_deterministic` runs identical setup twice     |
| 3  | Units are never pushed into unwalkable tiles by collision                                                    | VERIFIED   | walkability gate at lines 132–134 of collision.rs; `test_collision_respects_walkability` passes           |
| 4  | Collision displacement is capped at 0.5 tiles per tick to prevent visual teleportation                      | VERIFIED   | `max_displacement = Pos::from_num(0.5)` cap applied at lines 116–123 of collision.rs                     |
| 5  | Units pathing through a crowded area take a longer route around the cluster rather than funneling through it | VERIFIED   | `find_path_weighted` uses cost `1 + count * 5`; `test_weighted_path_avoids_occupied_tiles` passes         |
| 6  | A* pathfinding penalizes occupied tiles by +5 cost per occupant — expensive but not impassable              | VERIFIED   | `src/resources/map.rs` line 185: `let cost = 1 + occupancy.count_at(neighbor) * 5;`                      |
| 7  | The Manhattan distance heuristic remains admissible                                                         | VERIFIED   | heuristic unchanged; `test_weighted_path_same_as_unweighted_on_empty_grid` confirms parity on empty grids |
| 8  | A unit with no movement or attack command fires at the nearest visible enemy within attack range automatically | VERIFIED | `auto_attack_system` — idle_units query excludes `AttackTarget` and `MovementTarget`; 6 tests pass        |
| 9  | An auto-attacking unit does not move to chase — fires in place and stops when target leaves range           | VERIFIED   | `HoldPosition` causes `chase_target_system` to remove `AttackTarget` instead of pathfinding; 3 tests pass |
| 10 | Agent Attack commands override auto-attack — HoldPosition is removed so unit chases as normal              | VERIFIED   | orchestrator.rs lines 578–579 remove `HoldPosition` on agent Attack; line 1321–1322 on AttackBuilding    |
| 11 | Workers do not auto-attack                                                                                  | VERIFIED   | `if unit.unit_type == UnitType::Worker { continue; }` line 53 of auto_attack.rs; `test_worker_does_not_auto_attack` passes |
| 12 | Auto-attack skips targets with HP <= 0                                                                      | VERIFIED   | `if t_health.current <= Hp::from_num(0) { continue; }` line 70; `test_auto_attack_skips_dying_units` passes |
| 13 | collision_separation_system runs in the actual tick schedule after movement_system                          | VERIFIED   | `test_collision_system_runs_in_schedule` in tick.rs spawns two units at same pos, ticks once, verifies they moved apart |

**Score:** 13/13 truths verified

---

### Required Artifacts

| Artifact                          | Expected                                                      | Status     | Details                                                                                   |
|-----------------------------------|---------------------------------------------------------------|------------|-------------------------------------------------------------------------------------------|
| `src/resources/occupancy.rs`      | OccupancyGrid resource — per-tick spatial hash               | VERIFIED   | 86 lines, `pub struct OccupancyGrid` with `new/clear/insert/count_at/entities_at`; imported in collision.rs, map.rs, auto_attack.rs |
| `src/systems/collision.rs`        | collision_separation_system + rebuild_occupancy_grid_system  | VERIFIED   | 316 lines, both functions exported, 4 unit tests, no stubs                                |
| `src/resources/map.rs`            | find_path_weighted method on GameMap                          | VERIFIED   | Exists at line 167, takes `&OccupancyGrid`, uses cost `1 + count * 5`, 3 new tests pass  |
| `src/systems/auto_attack.rs`      | auto_attack_system — idle scan every 5 ticks                 | VERIFIED   | 346 lines, fully implemented, tick guard at line 37, 6 tests all pass                    |
| `src/components/unit.rs`          | HoldPosition marker component                                 | VERIFIED   | `pub struct HoldPosition;` at line 218 with `#[derive(Component)]`                       |

---

### Key Link Verification

| From                              | To                                | Via                                          | Status     | Details                                                                  |
|-----------------------------------|-----------------------------------|----------------------------------------------|------------|--------------------------------------------------------------------------|
| `src/simulation/tick.rs`          | `src/systems/collision.rs`        | collision_separation_system after movement   | WIRED      | Line 156: `collision_separation_system.after(movement_system)`           |
| `src/simulation/tick.rs`          | `src/systems/collision.rs`        | rebuild_occupancy_grid_system after fog      | WIRED      | Line 152: `rebuild_occupancy_grid_system.after(fog_system)`              |
| `src/simulation/setup.rs`         | `src/resources/occupancy.rs`      | OccupancyGrid inserted as world resource     | WIRED      | Line 147: `world.insert_resource(OccupancyGrid::new())`                  |
| `src/simulation/tick.rs`          | `src/systems/auto_attack.rs`      | auto_attack_system after rebuild_occupancy   | WIRED      | Line 153: `auto_attack_system.after(rebuild_occupancy_grid_system)`      |
| `src/systems/chase.rs`            | `src/resources/map.rs`            | find_path_weighted called (2 sites)          | WIRED      | Lines 130 and 200 in chase.rs call `map.find_path_weighted(..., &occupancy)` |
| `src/systems/movement.rs`         | `src/resources/map.rs`            | assign_movement_target uses weighted path    | WIRED      | Line 113 in movement.rs calls `map.find_path_weighted(from, to, occupancy)` |
| `src/server/orchestrator.rs`      | `src/resources/map.rs`            | UnitAction::Move uses weighted path          | WIRED      | Line 537 calls `map.find_path_weighted(start, goal, occupancy)`          |
| `src/resources/map.rs`            | `src/resources/occupancy.rs`      | find_path_weighted takes OccupancyGrid ref   | WIRED      | `&OccupancyGrid` param at line 170; `occupancy.count_at(neighbor)` at line 185 |
| `src/systems/chase.rs`            | `src/components/unit.rs`          | HoldPosition check in out-of-range branch    | WIRED      | Line 102: `if hold_position.is_some()` → RemoveAttackTarget + RemoveHoldPosition |
| `src/server/orchestrator.rs`      | `src/components/unit.rs`          | Agent Attack removes HoldPosition            | WIRED      | Lines 543–544, 578–579, 1321–1322 — all three command types (Move/Attack/AttackBuilding) |

---

### Requirements Coverage

All SIM-01 through SIM-04 requirements addressed:

| Requirement                    | Status    | Supporting Truth(s)                   |
|--------------------------------|-----------|---------------------------------------|
| SIM-01: Units occupy space     | SATISFIED | Truths 1–4 (collision separation)     |
| SIM-02: Route around clusters  | SATISFIED | Truths 5–7 (weighted A*)              |
| SIM-03: Auto-attack idle units | SATISFIED | Truths 8, 11–12 (auto_attack_system)  |
| SIM-04: Hold position          | SATISFIED | Truths 9–10 (HoldPosition + chase)    |

---

### Anti-Patterns Found

No stub patterns, TODO/FIXME comments, empty returns, or placeholder text found in any of the five new/modified files:
- `src/resources/occupancy.rs` — clean
- `src/systems/collision.rs` — clean
- `src/systems/auto_attack.rs` — clean
- `src/resources/map.rs` (find_path_weighted) — clean
- `src/components/unit.rs` (HoldPosition) — clean

---

### Test Results

```
resources::occupancy  — 1/1 passed
systems::collision    — 4/4 passed
systems::auto_attack  — 6/6 passed
systems::chase        — 5/5 passed (1 pre-existing failure: test_lost_target_emits_event_on_arrival)
resources::map        — 17/17 passed (3 new weighted-path tests)
simulation::tick      — 12/12 passed (test_collision_system_runs_in_schedule confirms schedule wiring)

Full suite: 321 passed, 2 failed
```

The 2 failures are pre-existing, explicitly noted in all three plan summaries, and unrelated to phase 35:
- `replay::snapshot::tests::test_unit_serialization` — pre-existing
- `systems::chase::tests::test_lost_target_emits_event_on_arrival` — pre-existing

---

### Human Verification Required

None. All goal behaviors are structurally wired and verified by unit/integration tests:

- Collision separation: verified by `test_collision_system_runs_in_schedule` (end-to-end in schedule)
- Weighted pathfinding: verified by `test_weighted_path_avoids_occupied_tiles`
- Auto-attack + HoldPosition: verified by `test_idle_unit_auto_attacks_enemy_in_range` asserting BOTH AttackTarget and HoldPosition insertion

---

### Summary

Phase 35 fully achieves its goal. All three sub-goals are implemented end-to-end:

1. **Collision separation (35-01):** `OccupancyGrid` spatial hash built each tick; `collision_separation_system` nudges overlapping units apart, capped at 0.5 tiles/tick, respecting walkability, deterministic by UnitId sort. Schedule ordering: fog → rebuild_occupancy → auto_attack → chase → movement → collision → combat.

2. **Occupancy-weighted A* (35-02):** `find_path_weighted` adds +5 cost per occupant per tile. All three pathfinding call sites updated (chase_target_system, assign_movement_target, orchestrator Move handler). Empty grids produce identical paths to the original `find_path`.

3. **Auto-attack + HoldPosition (35-03):** `auto_attack_system` scans idle non-Worker units every 5 ticks, inserts `AttackTarget` + `HoldPosition`. `chase_target_system` checks `HoldPosition` in the out-of-range branch — drops the target instead of chasing. Agent Attack/AttackBuilding/Move commands remove `HoldPosition` to restore normal chase behavior.

---

*Verified: 2026-02-23T07:25:36Z*
*Verifier: Claude (gsd-verifier)*
