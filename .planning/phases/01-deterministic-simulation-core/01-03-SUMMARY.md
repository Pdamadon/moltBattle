---
phase: 01-deterministic-simulation-core
plan: 03
subsystem: simulation-core
tags: [rust, events, lod, match-state, victory-points, bevy-ecs, serde]

# Dependency graph
requires:
  - phase: 01-01
    provides: Fixed-point types, stable identifiers (UnitId), module structure
provides:
  - GameEvent enum with 18 variants across 3 LOD levels (LOD0/LOD1/LOD2)
  - EventLog resource with timestamped events and LOD filtering
  - MatchState resource with VP tracking and win conditions
  - Match lifecycle: Setup -> Running -> Ended with three win paths
affects: [01-04-combat, 01-05-objectives, 01-06-integration, 04-viewer, 05-replay-engine]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - LOD-based event filtering for different consumers (replay=LOD0, viewer=LOD1, summary=LOD2)
    - Event timestamping with tick granularity
    - Deterministic win condition evaluation
    - Event serialization uses plain integers (not fixed-point) for external compatibility

key-files:
  created:
    - src/types/event.rs
    - src/resources/events.rs
    - src/resources/game_state.rs
  modified:
    - src/types/mod.rs
    - src/resources/mod.rs

key-decisions:
  - "Events use plain i32 for damage/hp values (not fixed-point) to ensure serialization compatibility with external consumers"
  - "LOD filtering is inclusive: LOD0 returns all events, LOD2 returns only summary events"
  - "Match time limit is 7200 ticks (12 minutes at 10Hz), with deterministic tiebreaker (team 0 wins)"
  - "VP threshold is 500 VP, triggered immediately when reached"

patterns-established:
  - "Events carry tick timestamp and are stored chronologically in EventLog"
  - "LOD classification is intrinsic to each event type via lod_level() method"
  - "Match state is centralized in MatchState resource with phase transitions"

# Metrics
duration: 3.2min
completed: 2026-02-13
---

# Phase 01 Plan 03: Event Emission & Match State Summary

**LOD-filtered event system (18 event types across 3 detail levels) with timestamped EventLog and MatchState tracking VP, win conditions, and deterministic match lifecycle**

## Performance

- **Duration:** 3.2 min
- **Started:** 2026-02-13T20:34:06Z
- **Completed:** 2026-02-13T20:37:19Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Created GameEvent enum with 18 variants classified across LOD0 (replay detail), LOD1 (viewer), LOD2 (summary)
- Built EventLog resource with tick-based timestamping, LOD filtering, and drain_since for streaming
- Implemented MatchState with VP tracking, three win conditions (500 VP threshold, 12-min time limit, forfeit), and deterministic tiebreaker
- All events use plain integers for serialization compatibility with external consumers (replays, API)

## Task Commits

Each task was committed atomically:

1. **Task 1: Create event types with LOD classification and EventLog resource** - `a87270a` (feat)
   - GameEvent enum: 9 LOD0 events (movement, damage, healing, energy, channeling, tactics), 4 LOD1 events (deaths, respawns, captures), 3 LOD2 events (match lifecycle, VP milestones)
   - EventLog: tick timestamping, LOD filtering (LOD0 returns all, LOD2 returns only summary), drain_since for streaming
   - Fixed-point to integer conversion pattern for event data

2. **Task 2: Build match state with VP tracking and win conditions** - `e5b5463` (feat)
   - MatchState phases: Setup -> Running -> Ended
   - Win conditions: 500 VP threshold, 12-min time limit with deterministic tiebreaker, forfeit
   - VP tracking per team with saturating addition
   - Match lifecycle methods: start(), add_vp(), check_time_limit(), end_match(), forfeit()

## Files Created/Modified

- `src/types/event.rs` - GameEvent enum with 18 variants, LOD classification, TimestampedEvent wrapper
- `src/resources/events.rs` - EventLog resource with tick management, LOD filtering, and streaming support
- `src/resources/game_state.rs` - MatchState resource with VP tracking, win condition evaluation, and match lifecycle
- `src/types/mod.rs` - Added event module export
- `src/resources/mod.rs` - Added events and game_state module exports

## Decisions Made

**Event serialization compatibility**
- Events use plain i32 for damage/hp/energy values instead of fixed-point types
- Rationale: Events are serialized for external consumers (replay files, API responses, viewer streams) who don't need fixed-point precision
- Pattern: Convert from I16F16 to i32 when emitting events

**LOD filtering inclusivity**
- LOD0 (replay) returns all events, LOD1 (viewer) returns LOD1+LOD2 events, LOD2 (summary) returns only LOD2 events
- Rationale: Higher LOD levels filter out detail, consumers request their maximum detail level
- Implementation: events_at_lod filters by event.lod_level() >= requested_lod

**Deterministic tiebreaker**
- At time limit with equal VP, team 0 always wins
- Rationale: Ensures deterministic match results for replay verification
- Alternative considered: Random winner via seeded RNG (rejected: adds unnecessary complexity)

**VP threshold immediate trigger**
- First team to 500 VP immediately ends match, no waiting for tick end
- Rationale: Clearer win condition, prevents simultaneous 500 VP edge cases
- Implementation: add_vp() checks threshold after each addition

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed drain_since to drain FROM tick instead of BEFORE tick**
- **Found during:** Task 1 testing (test_drain_since failed)
- **Issue:** drain_since was draining events before the specified tick instead of from it onward
- **Fix:** Changed `self.events.drain(..split_index)` to `self.events.drain(split_index..)`
- **Files modified:** src/resources/events.rs
- **Verification:** test_drain_since passes with correct event counts
- **Committed in:** a87270a (Task 1 commit)

**2. [Rule 1 - Bug] Fixed UnitId construction to use struct syntax**
- **Found during:** Task 1 compilation
- **Issue:** Used UnitId(0) tuple syntax but UnitId is a struct { team, index }
- **Fix:** Changed all UnitId(N) to UnitId::new(0, N) in tests
- **Files modified:** src/types/event.rs, src/resources/events.rs
- **Verification:** Tests compile and pass
- **Committed in:** a87270a (Task 1 commit)

**3. [Rule 3 - Blocking] Fixed bevy import to use bevy_ecs**
- **Found during:** Task 1 compilation
- **Issue:** Used `use bevy::prelude::*` but only bevy_ecs is in dependencies
- **Fix:** Changed to `use bevy_ecs::prelude::Resource`
- **Files modified:** src/resources/events.rs
- **Verification:** Compilation succeeds
- **Committed in:** a87270a (Task 1 commit)

---

**Total deviations:** 3 auto-fixed (2 bugs, 1 blocking import)
**Impact on plan:** All fixes necessary for correctness. No scope creep, tests verify behavior.

## Issues Encountered

None - plan executed smoothly after auto-fixes.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for:**
- Combat system (01-04) can emit damage, healing, projectile events at LOD0
- Objective system (01-05) can emit capture progress, VP changes, milestone events
- Integration (01-06) can use EventLog for replay generation and MatchState for win detection

**Provides:**
- Event emission interface for all simulation systems
- LOD filtering for different consumers (replay viewer needs LOD0, dashboard needs LOD2)
- Match lifecycle tracking with deterministic win conditions
- VP accumulation foundation (objectives will call add_vp)

**No blockers or concerns.**

---
*Phase: 01-deterministic-simulation-core*
*Completed: 2026-02-13*
