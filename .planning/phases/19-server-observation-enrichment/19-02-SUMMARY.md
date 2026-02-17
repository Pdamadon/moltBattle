---
phase: 19-server-observation-enrichment
plan: 02
subsystem: event-pipeline
tags: [events, combat, debounce, observation, under-attack-alerts]
dependency_graph:
  requires: [19-01]
  provides: [unit-under-attack-events, building-under-attack-event-type, debounced-combat-alerts]
  affects: [20-agent-game-client]
tech_stack:
  added: []
  patterns: [deferred-collection-pattern, debounce-via-ecs-component]
files:
  created: []
  modified:
    - src/types/event.rs
    - src/components/unit.rs
    - src/systems/combat.rs
    - src/server/observation.rs
decisions:
  - id: SENR-03-deferred-alerts
    decision: "Collect attack alerts in deferred list, process debounce in single pass after main combat loop"
    rationale: "Follows existing deferred_splash/deferred_slows pattern; avoids complex inline debounce logic at each damage site"
  - id: SENR-04-building-emission-deferred
    decision: "BuildingUnderAttack event type and observation wiring added, but emission deferred to Phase 20"
    rationale: "No building damage code path exists in current combat system (units cannot damage buildings)"
  - id: SENR-observation-lod1-gap
    decision: "Wire all previously unhandled LOD1 events into observation visibility filtering"
    rationale: "BuildingComplete, BuildingDestroyed, UnitProduced, UpgradeComplete, MineralPatchDepleted, WorkerReassigned were falling through to _ => false and never appearing in observations"
metrics:
  duration: 3m 53s
  completed: 2026-02-17
---

# Phase 19 Plan 02: Event Enrichment Summary

Debounced UnitUnderAttack/BuildingUnderAttack LOD1 events with per-entity 20-tick throttle via LastAttackAlert ECS component, plus observation pipeline wiring for all LOD1 events including previously unhandled ones.

## Tasks Completed

| Task | Name | Commit | Key Files |
|------|------|--------|-----------|
| 1 | Add under-attack events and debounce component | f91d01d | src/types/event.rs, src/components/unit.rs |
| 2 | Emit under-attack events in combat system with debounce + observation pipeline | 7d27970 | src/systems/combat.rs, src/server/observation.rs |

## Changes Made

### event.rs - New Event Variants

Added two new LOD1 event variants to `GameEvent`:
- `UnitUnderAttack { unit_id, attacker_id, pos }` -- emitted when a unit takes damage, debounced per entity
- `BuildingUnderAttack { building_id, attacker_id, pos }` -- event type defined and classified, emission deferred to Phase 20

Both classified as `LodLevel::Lod1` in the `lod_level()` match.

### unit.rs - Debounce Component

Added `LastAttackAlert { tick: u64 }` component:
- Inserted on entities when an under-attack alert is emitted
- Tracks the tick of the last alert for debounce comparison
- Generic for both units and buildings (both are ECS entities)

### combat.rs - Event Emission with Debounce

**System parameter additions:**
- `attack_alerts: Query<&LastAttackAlert>` for reading existing debounce state
- `tick: Res<TickCounter>` for current tick comparison

**Deferred collection pattern:**
- Added `deferred_attack_alerts: Vec<(Entity, UnitId, UnitId, (u16, u16))>` alongside existing deferred_splash/deferred_slows
- Pushes to list after each DamageDealt emission (cone attacks + single-target attacks, not splash)

**Debounce processing (after main combat loop):**
- Deduplicates per-entity per-tick via `HashSet<Entity>`
- Checks `LastAttackAlert.tick` -- only emits if 20+ ticks since last alert (or no prior alert)
- Emits `GameEvent::UnitUnderAttack` with target unit_id, attacker_id, and position
- Inserts/updates `LastAttackAlert` component on alerted entities

**Test infrastructure update:**
- Added `TickCounter::new()` to `create_test_world()` since combat_system now requires it

### observation.rs - Visibility Filtering

**New match arms in `should_include`:**
- `UnitUnderAttack` -- own team sees attacks on their units (`unit_id.team == team`)
- `BuildingUnderAttack` -- visible if position is in fog-of-war view
- `BuildingComplete`, `BuildingDestroyed`, `UpgradeComplete` -- own team or full view
- `UnitProduced` -- own team, full view, or position visible
- `MineralPatchDepleted` -- full view or position visible
- `WorkerReassigned` -- own team only

**New event_type string mappings:**
All 8 new events mapped: `unit_under_attack`, `building_under_attack`, `building_complete`, `building_destroyed`, `unit_produced`, `upgrade_complete`, `mineral_patch_depleted`, `worker_reassigned`

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Wired all unhandled LOD1 events into observation pipeline**
- **Found during:** Task 2
- **Issue:** Plan identified that BuildingComplete, BuildingDestroyed, UnitProduced, UpgradeComplete, MineralPatchDepleted, and WorkerReassigned were hitting the `_ => false` catch-all and never appearing in observations
- **Fix:** Added proper visibility filtering match arms for all 6 events
- **Files modified:** src/server/observation.rs
- **Commit:** 7d27970

**2. [Rule 3 - Blocking] Added TickCounter to combat test world**
- **Found during:** Task 2
- **Issue:** Adding `tick: Res<TickCounter>` to combat_system broke all existing combat tests that used `create_test_world()`
- **Fix:** Added `world.insert_resource(crate::simulation::tick::TickCounter::new())` to test helper
- **Files modified:** src/systems/combat.rs
- **Commit:** 7d27970

## Verification

- `cargo check` passes with no errors
- `cargo test --lib` -- 302 pass, 1 pre-existing failure (replay::snapshot::tests::test_unit_serialization, unrelated)
- `cargo test --lib systems::combat` -- 39/39 pass
- `cargo test --lib server::observation` -- 6/6 pass
- `cargo test --lib types::event` -- 1/1 pass
- UnitUnderAttack variant exists in event.rs
- LastAttackAlert component exists in unit.rs
- UnitUnderAttack emission exists in combat.rs
- unit_under_attack visibility filtering exists in observation.rs

## Success Criteria Met

- [x] SENR-03: combat_system emits UnitUnderAttack events with 20-tick debounce per entity
- [x] SENR-04 (partial): BuildingUnderAttack event type exists, LOD1 classified, observation pipeline wired -- emission deferred to Phase 20 (no building damage code path exists yet)
- [x] Under-attack events are classified as LOD1
- [x] LastAttackAlert component provides deterministic per-entity debounce
- [x] Observation event visibility filtering includes both new event types
- [x] All previously unhandled LOD1 events now properly wired into observations
- [x] All existing tests pass (302/302 excluding pre-existing failure)

## Next Phase Readiness

Phase 19 (Server Observation Enrichment) is now complete. The observation pipeline provides:
- Enriched unit snapshots with activity/activity_target (19-01)
- Production queue ticks_remaining (19-01)
- Affordability hints via can_afford (19-01)
- Debounced under-attack alert events (19-02)
- Full LOD1 event visibility filtering (19-02)

Phase 20 (Agent Game Client) can proceed with a comprehensive observation payload for LLM decision-making.
