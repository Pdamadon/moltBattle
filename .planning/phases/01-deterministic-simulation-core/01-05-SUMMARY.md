---
phase: 01-deterministic-simulation-core
plan: 05
subsystem: objectives
tags: [control-points, resource-nodes, victory-points, energy, capture-mechanics]
requires: [01-02, 01-03]
provides: [capture-system, vp-generation, resource-channeling]
affects: [01-06]

tech-stack:
  added: []
  patterns: [capture-progress-tracking, respawn-timers, team-energy-resource]

key-files:
  created:
    - src/components/objective.rs
    - src/systems/objectives.rs
    - src/systems/resources.rs
  modified:
    - src/components/mod.rs
    - src/systems/mod.rs

decisions:
  - id: distance-squared-no-sqrt
    choice: Use distance_squared for capture radius checks instead of sqrt
    rationale: Avoids floating-point operations, maintains determinism
    alternatives: [sqrt with f64, fixed-point sqrt approximation]

metrics:
  duration: 9m
  completed: 2026-02-13
---

# Phase 01 Plan 05: Objectives System Summary

**One-liner:** Control points with contested capture mechanics (+1 VP/sec), resource nodes with 15-tick channeling (+25 energy), 120-tick respawn.

## What Was Built

### Control Points (3 total)
- **Position:** (16,32), (32,32), (48,32)
- **Capture mechanics:**
  - Capture progress increases/decreases based on unit count on point
  - Contested (both teams) = no progress change
  - Must neutralize before enemy can capture
  - Capture threshold: 100 progress units
  - Capture radius: 3 grid units (using distance_squared)
- **VP generation:**
  - Owned points generate +1 VP every 10 ticks (1 second)
  - Accumulator tracked per point
  - Writes to MatchState.vp array
- **Events emitted:**
  - ObjectiveCaptured (LOD1)
  - ObjectiveNeutralized (LOD1)
  - CaptureProgressChanged (LOD0)

### Resource Nodes (4 total)
- **Position:** (12,16), (52,16), (12,48), (52,48)
- **Channeling mechanics:**
  - 15 ticks to complete channeling
  - Grants +25 energy to channeling unit's team
  - Node becomes unavailable during channeling
  - 120-tick respawn timer before node becomes available again
- **TeamEnergy resource:**
  - Tracks energy per team using fixed-point Energy type (I16F16)
  - No floats - maintains determinism
- **Events emitted:**
  - ChannelingStarted (LOD0)
  - ChannelingCompleted (LOD0)
  - EnergyChanged (LOD0)

### System Architecture
- **capture_system:** Counts units near points, adjusts progress, handles ownership changes
- **vp_generation_system:** Ticks accumulator, grants VP to MatchState
- **channeling_system:** Decrements timers, grants energy on completion
- **resource_respawn_system:** Ticks respawn timers, makes nodes available
- **Helper functions:**
  - spawn_control_points: Creates 3 points at fixed positions
  - spawn_resource_nodes: Creates 4 nodes at fixed positions
  - start_channeling: Begins channeling process (for command processing)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed float usage in capture distance calculation**
- **Found during:** Task 1 verification
- **Issue:** Used `sqrt()` with f64 for distance calculation in capture radius check
- **Fix:** Changed to distance_squared comparison: `dist_squared <= radius_squared`
- **Files modified:** src/systems/objectives.rs
- **Commit:** e39dcab

**2. [Rule 3 - Blocking] Fixed movement system tests using incorrect Bevy ECS patterns**
- **Found during:** Task 1 test execution
- **Issue:** Movement tests from plan 01-04 used wrong query patterns, failed to compile
- **Fix:** Updated tests to use `run_system_once`, proper resource access, Entity queries
- **Files modified:** src/systems/movement.rs
- **Commit:** 625f7b2

**3. [Rule 1 - Bug] Fixed movement system A* path starting at current position**
- **Found during:** Task 2 test execution
- **Issue:** A* pathfinder includes starting position at index 0, causing units to "move" to current position and waste a tick
- **Fix:** Start at path_index 1 if path[0] == from position
- **Files modified:** src/systems/movement.rs, updated assign_movement_target
- **Commit:** 625f7b2 (same commit, discovered during test run)

## Test Results

All 8 tests passing (4 objectives + 4 resources):

**Objectives:**
- ✅ test_capture_with_one_team: 2 units near point for 100 ticks → captured
- ✅ test_contested_no_progress: Both teams near point → no progress change
- ✅ test_vp_generation: Owned point for 10 ticks → 1 VP added
- ✅ test_neutralization_before_capture: Enemy units must neutralize before capturing

**Resources:**
- ✅ test_channeling_completes: 15 ticks → energy granted, Channeling removed
- ✅ test_resource_respawn: 120 ticks → node available again
- ✅ test_channeling_grants_energy: +25 energy to correct team
- ✅ test_node_unavailable_during_respawn: available=false between use and respawn

**Overall:** 31/31 lib tests passing

## Verification

- ✅ `cargo test` — all pass
- ✅ `grep -r "f32\|f64" src/` — zero (fixed float usage)
- ✅ `grep -r "HashMap" src/` — zero

## Integration Points

**Links to MatchState (src/resources/game_state.rs):**
- vp_generation_system calls `match_state.add_vp(team, 1)` every 10 ticks per owned point
- MatchState checks VP threshold (500) and ends match if reached

**Links to EventLog (src/resources/events.rs):**
- capture_system emits ObjectiveCaptured, ObjectiveNeutralized, CaptureProgressChanged
- channeling_system emits ChannelingStarted, ChannelingCompleted, EnergyChanged
- All events properly classified by LOD level

**Links to Unit components (src/components/unit.rs):**
- capture_system queries (Unit, FixedPos, Alive) to count units on points
- channeling_system queries (Entity, Unit, Channeling) to track channeling units
- TeamEnergy grants energy based on Unit.team

## Next Phase Readiness

**For 01-06 (Tactics System):**
- ✅ TeamEnergy resource ready to track energy costs/generation
- ✅ Energy type uses I16F16 fixed-point (no floats)
- ✅ Resource nodes generate +25 energy every 15+120 ticks
- ✅ Event system ready for TacticUsed events

**Potential concerns:**
- Tactics system will need to consume energy from TeamEnergy
- May need energy validation checks (sufficient energy before tactic use)
- Tactics may target control points (need position-based targeting)

## Decisions Made

**Distance calculation without floats:**
- Used distance_squared for all distance checks
- Avoids sqrt, maintains determinism
- Pattern: `dist_squared <= radius_squared` instead of `dist <= radius`

**Resource node IDs start at 10:**
- Control points: 0-2
- Resource nodes: 10-13
- Leaves room for more control points if needed (3-9)

**Capture progress is bidirectional:**
- Positive progress = team 0 capturing
- Negative progress = team 1 capturing
- Neutral = progress at 0
- Must cross zero (neutralize) before enemy can capture

**VP accumulator per point:**
- Each point tracks its own VP generation tick count
- Grants 1 VP every 10 ticks (not global timer)
- Allows for different VP generation rates in future (bonus points, etc.)

## Files Modified

**Created:**
- src/components/objective.rs (60 lines) — ControlPoint, ResourceNode, Channeling components
- src/systems/objectives.rs (260 lines) — capture_system, vp_generation_system, spawn_control_points
- src/systems/resources.rs (296 lines) — channeling_system, resource_respawn_system, TeamEnergy resource

**Modified:**
- src/components/mod.rs — added `pub mod objective`
- src/systems/mod.rs — added `pub mod objectives` and `pub mod resources`
- src/systems/movement.rs — fixed A* path indexing, updated tests

## Performance Notes

- Capture system iterates all units × all control points each tick (O(n×m))
  - With 3 points and ~20 units, this is ~60 comparisons/tick
  - Distance_squared avoids expensive sqrt
- VP generation only iterates 3 control points per tick (O(1) effectively)
- Channeling system only iterates active channeling units (typically 0-4)
- Resource respawn system iterates 4 nodes per tick (O(1) effectively)

## Follow-up Items

None. Plan executed as specified.
