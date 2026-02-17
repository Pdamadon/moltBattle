---
phase: 20-server-command-enrichment-balance
plan: 02
subsystem: combat
tags: [entity-targeting, fog-of-war, chase, building-combat, bevy-ecs, attack-target]

# Dependency graph
requires:
  - phase: 19-server-observation-enrichment
    provides: "UnitUnderAttack events, BuildingUnderAttack event type, TeamVisibility grids"
  - phase: 20-server-command-enrichment-balance/01
    provides: "LLM-tuned balance values (HP, speed, building HP)"
provides:
  - "AttackTarget component with Unit/Building/LostTarget lifecycle"
  - "chase_target_system managing AttackTarget each tick with fog-of-war awareness"
  - "unit_vs_building_combat_system dealing damage from units to completed buildings"
  - "combat_system priority targeting (AttackTarget::Unit overrides nearest-enemy)"
  - "TargetLost event emitted when target leaves vision and unit arrives at last-known position"
  - "BuildingUnderAttack events now emitted (completes Phase 19 SENR-04 deferral)"
affects: [20-server-command-enrichment-balance/03, 21-worldmodel, 22-screen-renderer, 23-action-translator]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Deferred-mutation pattern for chase system (ChaseAction enum + sorted Vec)"
    - "Entity::to_bits() for deterministic entity ordering"
    - "Priority target selection in combat_system via Option<&AttackTarget>"

key-files:
  created:
    - "src/systems/chase.rs"
    - "src/systems/building_combat.rs"
  modified:
    - "src/components/unit.rs"
    - "src/types/event.rs"
    - "src/server/orchestrator.rs"
    - "src/server/observation.rs"
    - "src/systems/combat.rs"
    - "src/systems/mod.rs"
    - "src/simulation/tick.rs"

key-decisions:
  - "Separate building combat system instead of extending combat.rs (already >500 lines)"
  - "AttackTarget as enum component with three variants for full lifecycle"
  - "Entity::to_bits() for sort keys after Entity::index() returned non-u32 EntityIndex"
  - "Debounced BuildingUnderAttack events (20-tick cooldown) using LastAttackAlert pattern from Phase 19"

patterns-established:
  - "ChaseAction enum with deferred mutation: collect into Vec<(u64, ChaseAction)>, sort, apply via Commands"
  - "Priority target check in combat_system: Option<&AttackTarget> in query, checked before nearest-enemy fallback"

# Metrics
duration: ~15min
completed: 2026-02-17
---

# Phase 20 Plan 02: Entity Targeting Summary

**AttackTarget component with fog-of-war chase lifecycle, unit-vs-building combat system, and combat priority targeting for specified target entities**

## Performance

- **Duration:** ~15 min
- **Tasks:** 2 completed
- **Files modified:** 9

## Accomplishments
- AttackTarget enum component with Unit/Building/LostTarget variants enables persistent entity targeting
- chase_target_system manages full AttackTarget lifecycle: chase visible targets, transition to LostTarget on vision loss, emit TargetLost on arrival at last-known position
- unit_vs_building_combat_system deals damage from units to completed buildings with damage type multipliers and debounced BuildingUnderAttack events
- combat_system now prioritizes AttackTarget::Unit target over nearest-enemy fallback, ensuring Attack command targets the specified entity
- Schedule ordering: fog -> chase -> movement -> combat -> building_combat -> death

## Task Commits

Each task was committed atomically:

1. **Task 1: Add AttackTarget component, TargetLost event, wire Attack handler** - `843a207` (feat)
2. **Task 2: Implement chase_target_system and unit_vs_building_combat_system** - `908e368` (feat)

## Files Created/Modified
- `src/components/unit.rs` - Added AttackTarget enum component (Unit/Building/LostTarget variants)
- `src/types/event.rs` - Added TargetLost event variant at LOD1
- `src/server/orchestrator.rs` - Attack handler inserts AttackTarget::Unit, AttackBuilding inserts AttackTarget::Building
- `src/server/observation.rs` - TargetLost event visibility check and event_type mapping
- `src/systems/chase.rs` - NEW: chase_target_system with deferred-mutation pattern and 3 tests
- `src/systems/building_combat.rs` - NEW: unit_vs_building_combat_system with debounced alerts and 2 tests
- `src/systems/combat.rs` - Priority target check via Option<&AttackTarget> in attacker query
- `src/systems/mod.rs` - Registered chase and building_combat modules
- `src/simulation/tick.rs` - Wired chase_target_system and unit_vs_building_combat_system into schedule

## Decisions Made
- Separate building combat system (building_combat.rs) rather than extending combat.rs -- combat.rs already >500 lines, separation improves maintainability
- Used Entity::to_bits() for deterministic sort keys instead of Entity::index() which returns EntityIndex (not directly comparable as u32)
- BuildingUnderAttack debounce uses 20-tick cooldown via LastAttackAlert component, same pattern established in Phase 19-02

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Entity targeting foundation complete: units chase, fight, and lose targets with full fog-of-war awareness
- BuildingUnderAttack events now emitted (completing the Phase 19 deferral)
- Ready for 20-03-PLAN.md (group/type-selector command expansion)
- 307 tests pass (1 pre-existing failure in test_unit_serialization, unrelated to this work)

---
*Phase: 20-server-command-enrichment-balance*
*Completed: 2026-02-17*
