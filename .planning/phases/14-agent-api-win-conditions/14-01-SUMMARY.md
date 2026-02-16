---
phase: 14-agent-api-win-conditions
plan: 01
subsystem: agent-protocol
tags: [protocol, observation, rts-data, agent-api]
requires: [13-03]
provides: [protocol-variants, rts-observations]
affects: [14-02, 14-03]
tech-stack:
  added: []
  patterns: [rts-observation-pattern]
key-files:
  created: []
  modified:
    - src/server/protocol.rs
    - src/server/observation.rs
    - src/server/validation.rs
    - src/server/orchestrator.rs
    - src/server/session.rs
    - src/replay/snapshot.rs
decisions:
  - id: PROTO-01
    what: "Gather and AttackBuilding use unit_id field for validation consistency"
    why: "Follows existing pattern for unit-targeted actions (Move, Attack, etc.) - enables unified validation logic"
  - id: PROTO-02
    what: "Surrender is ClientMessage not UnitAction"
    why: "Match-level action, not unit-level - follows Register/Queue pattern"
  - id: OBS-01
    what: "Enemy buildings filtered by fog of war, own buildings always visible"
    why: "Consistent with unit visibility rules - own team always visible, enemy only if fog-revealed"
  - id: OBS-02
    what: "Production queues only shown for own buildings"
    why: "Strategic information - agents shouldn't see enemy production plans"
  - id: OBS-03
    what: "Production progress calculated as (build_time - timer) * 100 / build_time"
    why: "Timer counts down from build_time to 0 - progress percentage increases as timer decreases"
metrics:
  duration: "3.8 minutes"
  completed: "2026-02-15"
---

# Phase 14 Plan 01: Protocol Variants & RTS Observations Summary

**One-liner:** Added Gather/AttackBuilding/Surrender protocol variants and enhanced observations with minerals, gas, supply, buildings, upgrades, production queues

## What Was Built

### Protocol Enhancements (Task 1)
- **Gather variant** added to UnitAction enum
  - Fields: unit_id, resource_type ("minerals" or "gas"), target_x, target_y
  - Serde tag: "gather"
  - Validation: unit_id extracted in validate_action_batch, skipped in validate_action (Plan 03)
- **AttackBuilding variant** added to UnitAction enum
  - Fields: unit_id, building_id
  - Serde tag: "attack_building"
  - Validation: follows same pattern as Gather
- **Surrender variant** added to ClientMessage enum
  - No fields (empty struct)
  - Serde tag: "surrender"
  - Session validation: requires Playing state
- **BuildingSnapshot struct** defined
  - Fields: building_id, building_type, x, y, hp, max_hp, team, is_constructing, construction_progress
  - Serde serializable
- **ProductionQueueSnapshot struct** defined
  - Fields: building_id, queue (Vec<String>), current_progress (0-100)
  - Serde serializable
- **Observe message enhanced** with 7 new fields:
  - minerals, gas, supply_used, supply_cap (i32, i32, u32, u32)
  - buildings (Vec<BuildingSnapshot>)
  - upgrades (Vec<String>)
  - production_queues (Vec<ProductionQueueSnapshot>)

### Observation Enhancements (Task 2)
- **build_observation()** now queries TeamResources
  - Extracts minerals, gas, supply_used, supply_cap for observing team
  - Returns (0, 0, 0, 0) for full_view (team=255)
- **Building visibility filtering**
  - Query: (&Building, &Health, Option<&ConstructionState>)
  - Own team: always visible
  - Enemy team: only if team_grid.is_visible(building.position)
  - Full view: all buildings visible
  - Construction progress from ConstructionState.progress (0-100)
  - HP values converted from I16F16 to i32
- **TeamUpgrades reading**
  - Checks weapon_level[team] for WeaponLv1, WeaponLv2, WeaponLv3
  - Checks armor_level[team] for ArmorLv1, ArmorLv2, ArmorLv3
  - Checks unlocked_stim_pack, unlocked_siege_mode, unlocked_cloak booleans
  - Returns list of strings (e.g., ["WeaponLv1", "ArmorLv1", "StimPack"])
  - Empty list for full_view
- **Production queue processing**
  - Two-pass: collect data, then calculate progress
  - Filters: own buildings only, non-empty queues
  - Progress calculation: ((build_time - timer) * 100 / build_time) as u8
  - Handles Worker vs unit config lookup
  - Fallback: 50 ticks build time if config missing

### Cross-Cutting Updates
- **validation.rs**: Updated 3 match arms to handle Gather and AttackBuilding
  - validate_action early-return skip list
  - validate_action unit_id extraction
  - validate_action_batch duplicate check
- **orchestrator.rs**: Added stub handlers for Gather and AttackBuilding in apply_single_action
- **session.rs**: Added Surrender to invalid state transition error messages
- **replay/snapshot.rs**: Added Elimination (3) and Surrender (4) to WinReason encoding

## Tests Added

### Protocol Tests (protocol.rs)
- `test_gather_action_json`: Serde roundtrip for Gather variant
- `test_attack_building_action_json`: Serde roundtrip for AttackBuilding variant
- `test_surrender_message_json`: Serde roundtrip for Surrender variant

### Observation Tests (observation.rs)
- `test_observation_includes_rts_data`: Verifies minerals, gas, supply, buildings, upgrades populated correctly
- `test_enemy_buildings_fog_filtered`: Verifies own buildings always visible, enemy buildings fog-gated

### Test Infrastructure
- `setup_test_world()` enhanced with TeamResources, TeamUpgrades, BalanceConfig

## Deviations from Plan

None - plan executed exactly as written.

## Key Technical Details

### Fog Filtering Pattern (OBS-01)
```rust
let visible = full_view
    || building.team.0 == team
    || team_grid.is_visible(building.position.0, building.position.1);
```
This pattern ensures:
1. Full view (team=255) sees everything
2. Own team always sees own buildings
3. Enemy buildings only visible if fog-revealed

### Production Progress Calculation (OBS-03)
```rust
let current_progress = if let Some(timer) = current_timer {
    let build_time = /* lookup from config */;
    if build_time > 0 {
        ((build_time - timer) * 100 / build_time) as u8
    } else {
        100
    }
} else {
    0
};
```
Timer counts down from build_time to 0. Progress = 0 at start, 100 at completion.

### Upgrade List Generation
Iterates through team_upgrades fields and builds string list:
- weapon_level >= 1 → "WeaponLv1"
- weapon_level >= 2 → "WeaponLv2"
- etc.

This enables agents to query "do I have WeaponLv2?" without needing to understand upgrade system internals.

## Verification

All verification steps passed:
- `cargo test --lib server::protocol` ✅ 17 tests passing
- `cargo test --lib server::observation` ✅ 6 tests passing
- `cargo test --lib server::validation` ✅ 26 tests passing
- `cargo check` ✅ No compilation errors

**Final test count:** 289 tests passing (up from 279)

## Next Phase Readiness

**Plan 14-02 (Gather/Attack Building Handlers):**
- ✅ Protocol variants defined
- ✅ Validation stubs in place
- ✅ orchestrator.rs has stub handlers
- Ready: Implement actual Gather and AttackBuilding logic

**Plan 14-03 (Surrender Handler):**
- ✅ Surrender ClientMessage variant defined
- ✅ Session state validation in place
- Ready: Implement surrender handler and MatchState.end_match(winner, WinReason::Surrender)

**Remaining Phase 14 Work:**
- Gather action validation and handler
- AttackBuilding action validation and handler
- Surrender action handler
- Elimination win condition (check for no units + no buildings)
- Time limit win condition (check tick count, highest VP wins)

## Performance Notes

- **Observation performance**: 3 queries (buildings, production_queues, team_resources/upgrades reads)
- **Fog filtering**: O(N) where N = number of buildings (typically 10-30 per team)
- **Production progress**: O(M) where M = number of production buildings with queues (typically 2-5)

All O(N) operations acceptable for per-tick observation generation.

## Commits

- c6092af: feat(14-01): add Gather, AttackBuilding, Surrender protocol variants
- a498445: feat(14-01): enhance observations with RTS data
