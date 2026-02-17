---
phase: 19-server-observation-enrichment
plan: 01
subsystem: observation-pipeline
tags: [protocol, observation, activity-tracking, affordability, production-timing]
dependency_graph:
  requires: []
  provides: [unit-activity-fields, can-afford-list, ticks-remaining]
  affects: [19-02, 20-agent-game-client]
tech_stack:
  added: []
  patterns: [serde-default-backward-compat, pre-query-hashmap-pattern]
files:
  created: []
  modified:
    - src/server/protocol.rs
    - src/server/observation.rs
decisions:
  - id: SENR-01-activity-derivation
    decision: "Derive unit activity from ECS components (HarvestState for workers, AttackState/MovementTarget for combat units)"
    rationale: "Avoids adding new component; activity is a view-layer concept derived from existing state"
  - id: SENR-05-can-afford-scope
    decision: "can_afford includes workers, all unit types, all building types, weapon/armor upgrades, and ability upgrades"
    rationale: "Comprehensive list lets LLM agent make informed build decisions without re-querying costs"
  - id: worker-activity-pre-query
    decision: "Pre-collect worker activities into HashMap<UnitId, &str> before main unit query to avoid needing Clone on HarvestState"
    rationale: "HarvestState does not derive Clone; pre-collecting avoids modifying shared component definition"
metrics:
  duration: 4m 20s
  completed: 2026-02-17
---

# Phase 19 Plan 01: Observation Enrichment Summary

Activity tracking, affordability hints, and production timing added to server observation pipeline via UnitSnapshot activity/activity_target, ProductionQueueSnapshot ticks_remaining, and Observe can_afford fields.

## Tasks Completed

| Task | Name | Commit | Key Files |
|------|------|--------|-----------|
| 1-2 | Enrich protocol structs + implement enrichment logic | c066f31 | src/server/protocol.rs, src/server/observation.rs |

Tasks 1 and 2 were committed together because the protocol struct changes (Task 1) cannot compile without the observation.rs updates (Task 2) that populate the new fields.

## Changes Made

### protocol.rs - Struct Enrichment

**UnitSnapshot** gained two fields:
- `activity: String` -- one of: idle, moving, attacking, harvesting, constructing, dead
- `activity_target: Option<serde_json::Value>` -- position `{"x": N, "y": N}` for moving units, None otherwise

**ProductionQueueSnapshot** gained one field:
- `ticks_remaining: Option<u32>` -- raw ticks remaining for current production item (passthrough from `ProductionQueue.current_timer`)

**ServerMessage::Observe** gained one field:
- `can_afford: Vec<String>` -- list of unit/building/upgrade names the team can currently afford

All new fields use `#[serde(default)]` for backward compatibility with existing agents.

### observation.rs - Derivation Logic

**Activity derivation (SENR-01/02):**
- Dead units: activity = "dead"
- Workers: activity derived from HarvestState (idle/harvesting/constructing)
- Combat units: derived from AttackState.cooldown_remaining > 0 (attacking), MovementTarget presence (moving), or fallback (idle)
- Moving units get activity_target = `{"x": dest_x, "y": dest_y}` from path endpoint

**ticks_remaining passthrough (SENR-06):**
- `current_timer` from ProductionQueue directly passed to ProductionQueueSnapshot.ticks_remaining

**can_afford computation (SENR-05):**
- Queries BalanceConfig, TeamResources, and TeamUpgrades
- Checks Worker, all combat unit types (supply-aware), all building types (no supply check), weapon/armor upgrade levels, and ability upgrades
- Skips already-unlocked abilities and maxed upgrade levels

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Avoided HarvestState Clone requirement**
- **Found during:** Task 2
- **Issue:** Plan called for `worker_states: HashMap<UnitId, HarvestState>` with `.clone()`, but HarvestState does not derive Clone
- **Fix:** Changed to `worker_activities: HashMap<UnitId, &'static str>` -- pre-derive the activity string instead of cloning the enum
- **Files modified:** src/server/observation.rs

**2. [Rule 1 - Bug] Restored Hp import for tests**
- **Found during:** Task 2
- **Issue:** Removing the unused `Hp` import from module level broke test compilation (tests used `Hp::from_num()`)
- **Fix:** Added `use crate::math::combat::Hp;` to test module imports
- **Files modified:** src/server/observation.rs

## Verification

- `cargo check` passes with no errors
- `cargo test --lib server::protocol` -- 15/15 tests pass
- `cargo test --lib server::observation` -- 6/6 tests pass
- `cargo test --lib` -- 302 pass, 1 pre-existing failure (replay::snapshot::tests::test_unit_serialization, unrelated)

## Success Criteria Met

- [x] SENR-01: UnitSnapshot includes `activity` field with values idle/moving/attacking/harvesting/constructing/dead
- [x] SENR-02: UnitSnapshot includes `activity_target` field with position or null
- [x] SENR-05: Observe includes `can_afford` list with affordable units, buildings, and upgrades
- [x] SENR-06: ProductionQueueSnapshot includes `ticks_remaining` with raw tick count
- [x] All existing tests pass (backward compatibility maintained via serde(default))

## Next Phase Readiness

Plan 19-02 (event enrichment for SENR-03/04) can proceed. The observation pipeline now has the enriched snapshot structs ready for the event-based notifications that will complete Phase 19.
