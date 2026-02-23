---
phase: 35-server-simulation
plan: 03
subsystem: simulation
tags: [auto-attack, hold-position, bevy-ecs, target-selection, determinism]

# Dependency graph
requires:
  - phase: 35-02
    provides: "Occupancy-weighted A* pathfinding, OccupancyGrid rebuilt each tick"
  - phase: 35-01
    provides: "Collision separation system, deterministic UnitId sorting patterns"
provides:
  - "auto_attack_system scans idle units every 5 ticks, assigns nearest visible enemy"
  - "HoldPosition marker component for auto-attack hold behavior"
  - "chase_target_system HoldPosition integration (drop target instead of chasing)"
  - "Agent Attack/AttackBuilding/Move commands remove HoldPosition to restore chase"
affects: ["36-fog-of-war", "37-viewer", "balance tuning"]

# Tech tracking
tech-stack:
  added: []
  patterns: ["auto-attack scan with tick guard (every 5 ticks)", "HoldPosition marker for chase behavior branching", "deferred action pattern with UnitId sort for determinism"]

key-files:
  created: ["src/systems/auto_attack.rs"]
  modified: ["src/components/unit.rs", "src/systems/mod.rs", "src/simulation/tick.rs", "src/systems/chase.rs", "src/server/orchestrator.rs"]

key-decisions:
  - "Auto-attack runs every 5 ticks (0.5s at 10Hz) for performance"
  - "HoldPosition inserted alongside AttackTarget on auto-attack; removed by agent commands"
  - "HoldPosition units drop target on out-of-range instead of chasing; auto_attack_system re-acquires"
  - "Nearest target selection with UnitId tiebreak for determinism"

patterns-established:
  - "HoldPosition marker: auto-attack inserts, chase_target_system checks, agent commands remove"
  - "Tick guard pattern: if tick.current % N != 0 { return; } for periodic systems"

# Metrics
duration: 6min
completed: 2026-02-22
---

# Phase 35 Plan 03: Auto-Attack Target Selection Summary

**auto_attack_system scans idle non-Worker units every 5 ticks, assigns nearest visible enemy with HoldPosition marker so chase_target_system drops target instead of chasing out of range**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-23T07:15:50Z
- **Completed:** 2026-02-23T07:22:12Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- Idle non-Worker units auto-attack nearest visible enemy within attack range every 5 ticks
- HoldPosition marker prevents auto-attacking units from chasing targets that leave range
- Agent Attack/AttackBuilding/Move commands remove HoldPosition to restore normal chase behavior
- Workers never auto-attack, HP<=0 targets are skipped, all processing sorted by UnitId for determinism
- 9 new tests covering auto-attack behavior and HoldPosition chase integration

## Task Commits

Each task was committed atomically:

1. **Task 1: Add HoldPosition component and auto_attack_system** - `687cef9` (feat)
2. **Task 2: Integrate HoldPosition into chase_target_system and agent commands** - `4be64c1` (feat)

## Files Created/Modified
- `src/systems/auto_attack.rs` - New auto_attack_system with 6 tests
- `src/components/unit.rs` - HoldPosition marker component
- `src/systems/mod.rs` - pub mod auto_attack registration
- `src/simulation/tick.rs` - auto_attack_system wired into schedule between rebuild_occupancy_grid and chase_target
- `src/systems/chase.rs` - HoldPosition check in out-of-range branch, RemoveHoldPosition action, 3 new tests
- `src/server/orchestrator.rs` - HoldPosition removal on agent Attack/AttackBuilding/Move commands

## Decisions Made
- Auto-attack scan interval: every 5 ticks (0.5s at 10Hz) balances responsiveness vs performance
- HoldPosition is the key SIM-04 mechanism: auto-attack inserts it, chase checks it, agent commands remove it
- On out-of-range with HoldPosition: drop both AttackTarget and HoldPosition (unit goes idle for re-scan)
- Nearest target selection with dist_sq comparison; UnitId tiebreak on equal distance for determinism

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- SIM-03 (auto-attack target selection) and SIM-04 (hold-position) are complete
- All 3 plans in Phase 35 are now finished
- Phase 35 (Server Simulation) is complete
- Pre-existing test failures remain unchanged: test_unit_serialization, test_lost_target_emits_event_on_arrival

---
*Phase: 35-server-simulation*
*Completed: 2026-02-22*
