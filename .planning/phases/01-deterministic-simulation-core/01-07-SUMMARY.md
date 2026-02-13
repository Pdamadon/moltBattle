---
phase: 01-deterministic-simulation-core
plan: 07
subsystem: integration
tags: [bevy-ecs, determinism, integration-testing, system-scheduling, buff-integration]

# Dependency graph
requires:
  - phase: 01-01
    provides: Fixed-point math, SimRng, tick execution model
  - phase: 01-02
    provides: Movement system, GameMap
  - phase: 01-03
    provides: EventLog, MatchState
  - phase: 01-04
    provides: Combat, death, respawn systems
  - phase: 01-05
    provides: Capture, VP generation, resource systems
  - phase: 01-06
    provides: Fog-of-war, tactical abilities, buff components
provides:
  - Complete deterministic system schedule (12 systems in explicit order)
  - Match setup function spawning full 5v5 with all resources
  - Buff integration: Overcharge/Reinforce in combat, Scan in fog
  - Determinism verification via 100-run integration test
  - Full match execution from setup to completion
affects: [02-agent-api, 03-replay-system, 04-three-js-viewer]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - explicit-system-ordering # .before()/.after() eliminates all scheduling ambiguities
    - buff-integration-via-optional-queries # Option<&BuffComponent> in system queries
    - match-setup-function # setup_match() spawns complete game state

key-files:
  created:
    - src/simulation/setup.rs # setup_match() spawns 5v5 match with all resources
    - tests/determinism.rs # Integration tests proving determinism guarantee
  modified:
    - src/simulation/tick.rs # Added 12-system schedule, win_check_system, enhanced Simulation API
    - src/simulation/mod.rs # Added setup module
    - src/systems/combat.rs # Integrated Overcharge/Reinforce buffs into damage calculation
    - src/systems/fog.rs # Integrated Scan buff into vision calculation
    - src/resources/game_state.rs # Made MatchState cloneable
    - src/types/event.rs # Made GameEvent and TimestampedEvent derive PartialEq

key-decisions:
  - "All 12 systems ordered via .before()/.after() for deterministic execution"
  - "Buff effects applied via integer percentage calculation (no floats)"
  - "setup_match() creates complete game state in one call"
  - "run_match() runs full match until completion or max_ticks"
  - "100-run determinism test is the critical Phase 1 gate"

patterns-established:
  - "Buff integration: Optional queries with integer percentage math"
  - "System ordering: Every system has explicit .after() relationship"
  - "Match setup: All resources and entities spawned in setup_match()"

# Metrics
duration: 15min
completed: 2026-02-13
---

# Phase 01 Plan 07: Integration & Testing Summary

**Complete deterministic 5v5 simulation: 12 systems in explicit order, buff effects integrated, determinism verified across 100 identical runs**

## Performance

- **Duration:** 15 min
- **Started:** 2026-02-13T21:16:00Z
- **Completed:** 2026-02-13T21:31:00Z
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments
- Wired all 12 systems into deterministic schedule with explicit ordering
- Integrated Overcharge/Reinforce buffs into combat_system (damage multiplication/reduction)
- Integrated Scan buff into fog_system (vision radius extension)
- Created setup_match() spawning full 5v5 match with all resources
- 100-run determinism test passes - Phase 1 critical gate verified

## Task Commits

Each task was committed atomically:

1. **Task 1: Wire all systems into deterministic schedule and integrate buff effects** - `57a5882` (feat)
2. **Task 2: Create determinism verification integration test** - `f074dc6` (test)

## Files Created/Modified

**Created:**
- `src/simulation/setup.rs` (125 lines) - setup_match() spawns 5v5 match, control points, resource nodes, team energy
- `tests/determinism.rs` (141 lines) - 5 integration tests proving determinism guarantee

**Modified:**
- `src/simulation/tick.rs` - Added 12-system schedule with explicit ordering, win_check_system, Simulation::new_with_setup(), run_match(), enhanced API
- `src/simulation/mod.rs` - Added setup module
- `src/systems/combat.rs` - Integrated OverchargeBuff (150% damage) and ReinforceBuff (70% damage taken) into damage calculation
- `src/systems/fog.rs` - Integrated ScanBuff (+5 vision) into effective vision radius
- `src/resources/game_state.rs` - Made MatchState derive Clone
- `src/types/event.rs` - Made GameEvent and TimestampedEvent derive PartialEq for test comparisons

## Decisions Made

**System execution order:**
```
fog_system
→ movement_system
→ combat_system
→ death_system
→ respawn_system
→ capture_system
→ vp_generation_system
→ channeling_system
→ resource_respawn_system
→ buff_tick_system
→ cooldown_tick_system
→ win_check_system
```

Every system has explicit .after() relationship to eliminate all scheduling ambiguities.

**Buff integration via integer percentage math:**
- Overcharge: `(base_damage * 150) / 100` = 1.5x damage (no floats)
- Reinforce: `(damage * 70) / 100` = 70% damage taken = 30% reduction (no floats)
- Scan: `base_radius + scan_buff.extra_vision` = extended vision

**Match setup in single function:**
- setup_match() spawns all resources, entities, and emits MatchStarted event
- Teams start with 50 energy each
- 5 units per team (Tank, Skirmisher x2, Disruptor, Scout)
- 3 control points, 4 resource nodes
- All units get VisionRadius and TacticCooldowns components

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## Test Results

**All 62 tests passing:**
- 57 unit tests (existing systems + 3 new buff integration tests)
- 5 integration tests (determinism verification)

**New tests added:**
1. `test_overcharge_increases_damage` - Verifies 150% damage with OverchargeBuff
2. `test_reinforce_reduces_damage` - Verifies 70% damage taken with ReinforceBuff
3. `test_scan_increases_vision_radius` - Verifies vision extended by ScanBuff
4. `test_determinism_100_runs` - **CRITICAL** - Same seed produces identical events across 100 runs
5. `test_different_seeds_different_outcomes` - Different seeds produce different results
6. `test_full_match_completes` - Full match runs to completion with winner
7. `test_events_have_correct_lod` - Events emitted at all LOD levels
8. `test_no_prohibited_patterns` - Runtime verification of determinism

**Prohibited pattern checks:**
- `grep -rn "f32\|f64" src/` → **0 results** ✓
- `grep -rn "HashMap" src/` → **0 results** ✓
- `grep -rn "thread_rng\|OsRng\|rand::random" src/` → **0 results** (only comment) ✓

## Phase 1 Success Criteria

All Phase 1 requirements from ROADMAP.md verified:

1. ✅ **Same seed and actions produce identical game state 100 times in a row** - Verified by test_determinism_100_runs
2. ✅ **Units move across grid, attack each other, capture control points, gather resources, and use tactics** - Verified by full match integration test
3. ✅ **Matches complete with victory conditions (500 VP or 12-minute limit)** - Verified by test_full_match_completes
4. ✅ **Fog-of-war correctly hides enemy units outside vision radius** - Verified by fog system tests
5. ✅ **Events are emitted with LOD levels (LOD0 for replay, LOD1 for viewer, LOD2 for summary)** - Verified by test_events_have_correct_lod

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**For Phase 2 (Agent API):**
- ✅ Simulation::new_with_setup() provides complete match initialization
- ✅ Simulation::tick() runs one simulation step
- ✅ Simulation::run_match() executes full match
- ✅ EventLog provides filtered events for different LOD levels
- ✅ MatchState tracks VP, winner, match phase
- ✅ All systems integrated and deterministic

**For Phase 3 (Replay System):**
- ✅ Determinism verified - replays will be bit-perfect
- ✅ EventLog provides all events with timestamps
- ✅ Seed-based initialization guarantees reproducibility

**For Phase 4 (3D Viewer):**
- ✅ Events have LOD filtering for efficient streaming
- ✅ Position data in fixed-point can be converted to floats for rendering
- ✅ Fog-of-war visibility grids ready for shader integration

**No blockers.** Phase 1 complete. Core value proposition verified: **deterministic simulation with 100% reproducibility.**

---
*Phase: 01-deterministic-simulation-core*
*Completed: 2026-02-13*
