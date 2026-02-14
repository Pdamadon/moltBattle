---
phase: 09-buildings-construction
plan: 03
subsystem: buildings
tags: [bevy_ecs, fixed-point, construction, fog-of-war, turret, determinism]

# Dependency graph
requires:
  - phase: 09-01
    provides: Building, ConstructionState, ProductionQueue components
  - phase: 09-02
    provides: GameMap register/deregister_building methods
  - phase: 06-fog-of-war
    provides: fog_system with reveal_circle method

provides:
  - construction_system: progresses buildings, scales HP 10%->100%, completes construction
  - building_destruction_system: despawns buildings at 0 HP, deregisters footprint
  - turret_attack_system: turrets auto-attack nearest enemy within range 5
  - Building vision in fog-of-war system (completed: type radius, under-construction: radius 2)
  - HarvestState::Building variant for worker construction state

affects: [09-04-action-handlers, 14-agent-api, buildings, fog-of-war, combat]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Construction progress with HP scaling formula: HP = max * (10 + progress * 90 / 100) / 100"
    - "Building vision from CENTER position: (position + footprint/2)"
    - "Turret attack cooldown component pattern (TurretCooldown)"
    - "Construction pauses if worker state doesn't match Building variant"

key-files:
  created:
    - src/systems/construction.rs
  modified:
    - src/components/economy.rs
    - src/types/event.rs
    - src/components/building.rs
    - src/systems/fog.rs
    - src/systems/mod.rs
    - src/systems/worker_ai.rs
    - src/server/validation.rs

key-decisions:
  - "Building vision_radius stored in Building component to avoid hot-path BalanceConfig lookups"
  - "Under-construction buildings provide reduced vision (radius 2) for construction site awareness"
  - "HP scaling uses i64 intermediate to avoid fixed-point overflow"
  - "Turret attacks use building ID as attacker_id in damage events"

patterns-established:
  - "Building center calculation: position + footprint/2"
  - "Construction HP formula: 10% base + linear scaling to 100%"
  - "Worker Building state checked before progressing construction (pause on worker death/reassign)"

# Metrics
duration: 5min
completed: 2026-02-14
---

# Phase 09 Plan 03: Construction & Building Systems Summary

**Construction system with HP scaling 10%->100%, building destruction with footprint deregistration, turret auto-attack, and building fog-of-war vision**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-14T22:10:15Z
- **Completed:** 2026-02-14T22:15:27Z
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments

- Construction system progresses buildings each tick, scales HP from 10% to 100% based on progress
- Building destruction removes entities at 0 HP and deregisters footprint from GameMap
- Turret auto-attack system damages nearest enemy within range 5 every 10 ticks
- Fog-of-war system extended for building vision (completed buildings: type radius, under-construction: radius 2)
- Worker state transitions handled correctly (Idle ↔ Building, pauses on death/reassignment)

## Task Commits

Each task was committed atomically:

1. **Task 1: Create construction system and building destruction** - `9f610ce` (feat)
   - Added HarvestState::Building variant
   - Added BuildingStarted, ConstructionProgress, BuildingComplete, BuildingDestroyed events
   - Created construction_system, building_destruction_system, turret_attack_system
   - Added TurretCooldown component

2. **Task 2: Extend fog-of-war for building vision** - `dcfea1e` (feat)
   - Extended fog_system to query completed and under-construction buildings
   - Buildings provide vision from center at their vision_radius
   - Under-construction buildings provide reduced vision (radius 2)

## Files Created/Modified

- `src/systems/construction.rs` - Construction, destruction, and turret attack systems
- `src/components/economy.rs` - Added HarvestState::Building variant
- `src/types/event.rs` - Added BuildingStarted, ConstructionProgress, BuildingComplete, BuildingDestroyed events
- `src/components/building.rs` - Added vision_radius field to Building component
- `src/systems/fog.rs` - Extended to include building vision queries
- `src/systems/mod.rs` - Added construction module
- `src/systems/worker_ai.rs` - Handle Building state in worker AI match
- `src/server/validation.rs` - Fixed Building initializers with vision_radius field

## Decisions Made

1. **HP calculation overflow fix:** Changed HP scaling formula to use i64 intermediate calculation to avoid fixed-point overflow during construction progress updates.

2. **Building vision storage:** Added vision_radius directly to Building component rather than looking up from BalanceConfig in hot path (fog_system runs every tick).

3. **Under-construction vision:** Buildings under construction provide reduced vision radius (2) for construction site awareness, not full type-based vision.

4. **Turret attack attacker ID:** Turrets use building ID as attacker_id in DamageDealt events (packed as UnitId with team + building ID).

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

**Fixed-point overflow in HP calculation:**
- **Problem:** Initial HP scaling formula `(health.max * Hp::from_num(hp_fraction)) / Hp::from_num(100)` caused overflow in fixed-point arithmetic.
- **Solution:** Convert to i64 for intermediate calculation, then convert back to Hp type.
- **Verification:** All construction tests passing, HP scales correctly from 10% to 100%.

## Next Phase Readiness

Ready for Phase 09-04 (Build Action Handlers):
- Construction systems fully functional and tested
- Building destruction properly cleans up footprint and worker state
- Fog-of-war includes building vision
- Buildings can be placed via Build action handler (will spawn with ConstructionState)

**Blockers/Concerns:** None

---
*Phase: 09-buildings-construction*
*Completed: 2026-02-14*
