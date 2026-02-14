---
phase: 02-agent-api-orchestration
plan: 03
subsystem: server-orchestration
tags: [bevy_ecs, tokio, async, websocket, fog-of-war, matchmaking]

# Dependency graph
requires:
  - phase: 01-deterministic-simulation-core
    provides: Simulation API, TeamVisibility fog-of-war, EventLog LOD filtering
  - phase: 02-02
    provides: WebSocket handler, AgentSession state machine, AppState with match_tx channel
provides:
  - Match orchestrator with 100ms tick loop
  - Fog-of-war filtered observation builder
  - Agent command application to ECS world (Move, Attack, Hold, UseTactic)
  - Match lifecycle management (MatchStart, tick observations, MatchEnd)
  - Timeout tracking and forfeit handling (3 consecutive timeouts = forfeit)
affects: [02-04-command-forwarding, 02-05-integration-tests, 03-replay-system]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - Async orchestrator calling sync simulation (sim.tick() in async context)
    - Fog-of-war filtering by cloning visibility grid to avoid borrow conflicts
    - Per-tick observation broadcasting to both agents
    - Command timeout tracking with consecutive count (3 strikes = forfeit)
    - SystemTime-based seed generation (non-deterministic match seeds)

key-files:
  created:
    - src/server/observation.rs
    - src/server/orchestrator.rs
  modified:
    - src/server/mod.rs
    - src/main.rs

key-decisions:
  - "Clone visibility grid in observation builder to avoid holding immutable borrow during ECS queries"
  - "Use SystemTime for match seed generation (non-deterministic seeds, deterministic simulation)"
  - "Apply commands synchronously before each tick rather than queuing"
  - "Track consecutive timeouts per team (reset on successful response)"
  - "Send initial observation at tick 0 before first sim.tick()"

patterns-established:
  - "Observation builder pattern: takes &mut World, returns ServerMessage::Observe"
  - "Command application pattern: validate unit ownership, check alive status, then mutate ECS"
  - "Match orchestration pattern: MatchStart → tick loop → MatchEnd lifecycle"

# Metrics
duration: 5min
completed: 2026-02-14
---

# Phase 02 Plan 03: Match Orchestrator Summary

**Fog-of-war observation builder and 100ms tick loop orchestrator bridging async WebSocket agents with deterministic ECS simulation**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-14T00:07:05Z
- **Completed:** 2026-02-14T00:12:24Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Fog-of-war filtered observation builder extracting ECS state (units, control points, VP, energy, events)
- Match orchestrator running 100ms tick loop with 50ms command collection timeout
- Agent command application to ECS (Move with A* pathfinding, Attack, Hold, UseTactic stubs)
- Match lifecycle from MatchStart to MatchEnd with timeout forfeit handling
- Orchestrator loop spawned in main.rs listening for MatchRequests

## Task Commits

Each task was committed atomically:

1. **Task 1: Build fog-of-war filtered observation builder** - `9eb814c` (feat)
   - Created `src/server/observation.rs` with `build_observation` function
   - Extract units, control points, VP, energy, events from ECS World
   - Filter units by TeamVisibility (own team always visible, enemy only if fog-visible)
   - Control points always visible (strategic information)
   - Events filtered at LOD1 level with team visibility checks
   - 4 unit tests: own units visible, enemy fog-filtered, control points visible, dead units included

2. **Task 2: Build match orchestrator with tick loop** - `29568d4` (feat)
   - Created `src/server/orchestrator.rs` with `MatchOrchestrator` struct
   - Match lifecycle: MatchStart → 100ms tick loop → MatchEnd
   - 50ms command collection timeout per tick
   - Consecutive timeout tracking (3 = forfeit per AGENT-07)
   - Apply agent commands to ECS: Move (A* pathfinding), Attack (validation only), UseTactic (logged), Hold (remove MovementTarget)
   - Send fog-of-war filtered observations each tick via `build_observation`
   - `run_orchestrator_loop` listening for MatchRequests
   - Wired orchestrator into main.rs with `tokio::spawn`

## Files Created/Modified
- `src/server/observation.rs` - Fog-of-war filtered observation builder from ECS World
- `src/server/orchestrator.rs` - Match orchestrator with tick loop and command application
- `src/server/mod.rs` - Added observation and orchestrator modules
- `src/main.rs` - Spawn orchestrator loop listening for match requests

## Decisions Made
- **Clone visibility grid in observation builder:** Avoids holding immutable borrow during ECS queries (borrow checker conflict)
- **SystemTime for match seeds:** Non-deterministic seed generation is OK here - the simulation itself is deterministic given the seed
- **Synchronous command application:** Apply commands to ECS immediately before each tick rather than queuing (simpler, matches tick-based gameplay)
- **Reset timeout count on success:** Consecutive timeout tracking resets when agent responds (forgives occasional lag spikes)
- **Initial observation at tick 0:** Send observation before first sim.tick() so agents see starting positions

## Deviations from Plan

None - plan executed exactly as written.

Minor implementation notes:
- Fixed borrow checker conflict by cloning visibility grid (necessary for ECS query pattern)
- Used SystemTime instead of rand::random (rand crate has default-features=false, no std_rng available)
- Attack command validation only (targeting system not yet implemented in simulation)
- UseTactic logged only (tactical abilities deferred to later plans)

## Issues Encountered

**Borrow checker conflict in observation builder:**
- Holding immutable reference to TeamVisibility resource prevented ECS queries
- Solution: Clone the visibility grid for the specific team before querying
- Performance impact negligible (64x64 bool grid = 4KB per clone, happens twice per tick)

**rand::random unavailable:**
- rand crate compiled with default-features=false (required for deterministic simulation)
- Solution: Use SystemTime::now().duration_since(UNIX_EPOCH).as_nanos() for match seeds
- Acceptable: Match seeds SHOULD be non-deterministic; simulation is deterministic given seed

## Next Phase Readiness

**Ready for Phase 02 Plan 04 (Command Forwarding):**
- Orchestrator loop running and listening for MatchRequests
- Command channel exists but not yet wired from AgentSession
- Need to forward ClientMessage::Action to orchestrator's command_rx

**Blockers:** None

**Concerns:** None - orchestrator tested by compilation, observation builder has 4 passing unit tests

---
*Phase: 02-agent-api-orchestration*
*Completed: 2026-02-14*
