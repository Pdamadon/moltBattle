---
phase: 01-deterministic-simulation-core
plan: 04
subsystem: simulation
tags: [bevy-ecs, fixed-point, pathfinding, combat, respawn]

# Dependency graph
requires:
  - phase: 01-02
    provides: GameMap with A* pathfinding, Unit components with stats
provides:
  - Movement system with A* path following
  - Combat system with targeting, damage, and cooldowns
  - Death and respawn systems
  - Fixed-point movement and combat calculations
affects: [01-06-tick-integration, future-agent-api]

# Tech tracking
tech-stack:
  added: []
  patterns: [ECS systems, command buffer pattern, deterministic targeting]

key-files:
  created:
    - src/systems/mod.rs
    - src/systems/movement.rs
    - src/systems/combat.rs
  modified:
    - src/lib.rs

key-decisions:
  - "A* paths include start position, skip with path_index=1"
  - "Targeting uses UnitId-sorted iteration for determinism"
  - "Respawn positions use RNG offset (0-2) from base spawn points"
  - "Movement emits events on every tick (LOD0), death/respawn at LOD1"

patterns-established:
  - "ECS systems use Query filters (With<Alive>) for lifecycle management"
  - "Command buffer pattern for component add/remove"
  - "Deterministic tiebreakers: sort by UnitId when distance/priority tied"

# Metrics
duration: 12.4min
completed: 2026-02-13
---

# Phase 01 Plan 04: Movement & Combat Summary

**Units follow A* paths at type-specific speeds, attack nearest enemies with cooldowns, die at 0 HP, and respawn after timers using fixed-point math**

## Performance

- **Duration:** 12.4 min
- **Started:** 2026-02-13T20:41:15Z
- **Completed:** 2026-02-13T20:53:35Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Movement system moves units along A* paths at type-specific speeds (Scout 0.8, Tank 0.3 cells/tick)
- Combat system targets nearest enemy within range with deterministic tiebreaking
- Death system removes Alive, adds Dead with respawn timer at 0 HP
- Respawn system revives units at team spawn points with RNG offset

## Task Commits

Each task was committed atomically:

1. **Task 1: Implement movement system with A* path following** - `82b5677` (feat)
2. **Task 2: Implement combat system with damage, death, and respawn** - `b29dda5` (feat)

## Files Created/Modified
- `src/systems/mod.rs` - Systems module with movement and combat
- `src/systems/movement.rs` - Movement system with A* path following
- `src/systems/combat.rs` - Combat, death, and respawn systems
- `src/lib.rs` - Added systems module

## Decisions Made

**A* path includes start position:**
- pathfinding library returns path including start cell
- Fixed by starting path_index at 1 when path[0] matches from position
- Prevents units from "snapping" to current position on first tick

**Deterministic targeting:**
- Sort attackers by UnitId before processing
- Sort targets by distance_squared, then UnitId for tiebreaker
- Ensures same combat outcomes across replays regardless of entity iteration order

**Respawn spawn points:**
- Team 0 spawns near (5,5), Team 1 near (59,59)
- RNG offset (0-2 cells) prevents unit stacking
- Uses SimRng (ChaCha8) for deterministic respawn positions

**Fixed-point throughout:**
- Movement uses I20F12 for positions, velocities
- Combat uses I16F16 for damage, health
- Distance calculations use distance_squared to avoid sqrt (stays in fixed-point)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

**rand_chacha RNG API:**
- Initial attempt to use `gen_range(0..3)` failed - rand::Rng trait not in scope
- Fixed by using `next_u32() % 3` with rand_chacha::rand_core::Rng trait
- Determinism preserved via ChaCha8 seeded RNG

**A* path start position:**
- Discovered pathfinding::astar includes start position in returned path
- Units were "moving" to current position on first tick (distance 0)
- Fixed by skipping first waypoint when it matches start position
- This is not a deviation - it's a discovered implementation detail

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for:**
- Tick integration (01-06): systems ready to be added to Schedule
- Agent API: movement_system and combat targeting ready for command layer

**Dependencies satisfied:**
- GameMap pathfinding (from 01-02)
- Unit components and stats (from 01-02)
- EventLog (from 01-03)
- SimRng (from 01-01)

**System ordering established:**
- movement_system → combat_system → death_system → respawn_system
- Commands must be flushed between systems for component changes to take effect

**Verification complete:**
- Zero floats in codebase
- Zero HashMaps in codebase
- All 8 tests pass (3 movement, 5 combat)
- Fixed-point math verified in all calculations

---
*Phase: 01-deterministic-simulation-core*
*Completed: 2026-02-13*
