# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-13)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** Phase 2: Agent API & Orchestration

## Current Position

Phase: 2 of 7 (Agent API & Orchestration)
Plan: 4 of 7 in current phase
Status: In progress
Last activity: 2026-02-13 — Completed 02-04-PLAN.md (Command Validation)

Progress: [█████████░] 92% (11 of 12 plans complete across all phases)

## Performance Metrics

**Velocity:**
- Total plans completed: 11
- Average duration: 5.6 min
- Total execution time: 1.03 hours

**By Phase:**

| Phase | Plans | Total  | Avg/Plan |
|-------|-------|--------|----------|
| 01    | 7     | 54m    | 7.7m     |
| 02    | 4     | 16m    | 4.0m     |

**Recent Trend:**
- Last 5 plans: 01-07 (15m), 02-01 (3m), 02-02 (4m), 02-03 (5m), 02-04 (4m)
- Trend: Phase 2 maintaining consistent 4min velocity - validation integration efficient

*Updated after each plan completion*

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

| Phase | Decision | Rationale |
|-------|----------|-----------|
| 02-04 | Validation accepts &mut World instead of &World | bevy_ecs queries require mutable access for iteration |
| 02-04 | Invalid actions rejected but valid ones still apply | Partial batch application prevents one bad action from blocking entire tick |
| 02-04 | Tactic names are case-insensitive | Reduces friction for agent developers (SCAN and scan both accepted) |
| 02-04 | Message size validation before JSON parsing | Catches oversized messages early without consuming parsing resources |
| 02-03 | Clone visibility grid in observation builder | Avoids holding immutable borrow during ECS queries (borrow checker conflict) |
| 02-03 | SystemTime for match seed generation | Non-deterministic match seeds are OK - simulation is deterministic given seed |
| 02-03 | Synchronous command application before each tick | Simpler than queuing, matches tick-based gameplay model |
| 02-03 | Reset timeout count on successful response | Consecutive timeout tracking forgives occasional lag spikes |
| 02-03 | Send initial observation at tick 0 | Agents see starting positions before first sim.tick() |
| 02-02 | Split socket pattern for WebSocket concurrency | Separates send/receive into concurrent tasks, enables clean bidirectional communication |
| 02-02 | mpsc channels for server->agent messages | Actor model pattern, each session has dedicated channel for outbound messages |
| 02-02 | UUID v4 for agent IDs | Server-generated IDs prevent collisions and ensure uniqueness across reconnections |
| 02-02 | Agent name validation (1-64 chars, alphanumeric + underscores) | Prevents injection attacks and ensures clean identifiers |
| 02-02 | Automatic match pairing at 2+ queue size | Simplifies orchestrator - queue management handles pairing logic |
| 02-01 | Use internally tagged serde enums for JSON protocol | Provides clean JSON with {"type": "action_name", ...fields} format that's easy for agents to parse |
| 02-01 | Snake_case JSON field names | Common in Python/JavaScript agent implementations, more ergonomic |
| 02-01 | UnitAction as separate enum nested in ClientMessage::Action | Actions deserve their own type for clarity, covers all Gold-tier commands |
| 01-07 | All 12 systems ordered via .before()/.after() for deterministic execution | Eliminates all scheduling ambiguities, ensures deterministic replay |
| 01-07 | Buff effects applied via integer percentage calculation (no floats) | Maintains determinism while allowing percentage-based modifiers |
| 01-07 | 100-run determinism test is the critical Phase 1 gate | Verifies core value proposition: same seed = same game |
| 01-06 | Fog recalculated from scratch each tick (clear + reveal) | Simpler than incremental updates, more deterministic, avoids edge cases |
| 01-06 | Smoke blocks vision for both teams | Prevents smoke from being purely advantageous, creates tactical risk/reward |
| 01-06 | Buff integration deferred to 01-07 | Cleaner separation of component lifecycle testing vs gameplay integration |
| 01-04 | A* paths include start position, skip with path_index=1 | pathfinding library returns path including start cell, prevents snap-to-current-position |
| 01-04 | Targeting uses UnitId-sorted iteration for determinism | Ensures same combat outcomes across replays regardless of entity iteration order |
| 01-04 | Respawn positions use RNG offset (0-2) from base spawn points | Prevents unit stacking, maintains determinism via ChaCha8 |
| 01-05 | Distance calculations use distance_squared (no sqrt) | Avoids floating-point operations, maintains determinism |
| 01-05 | Resource node IDs start at 10 (control points 0-2) | Leaves room for additional control points if needed |
| 01-05 | VP accumulator tracked per control point | Allows for different VP generation rates in future |
| 01-03 | Events use plain i32 (not fixed-point) for serialization | External consumers (replay files, API, viewer) need standard integer types |
| 01-03 | LOD filtering is inclusive (LOD0=all, LOD2=summary only) | Higher LOD levels filter out detail; consumers request their max detail level |
| 01-03 | Match time limit: 7200 ticks (12 min) with team 0 tiebreaker | Deterministic tiebreaker ensures replay verification |
| 01-03 | VP threshold 500 triggers immediate win | Prevents simultaneous 500 VP edge cases, clearer win condition |
| 01-02 | 64x64 default grid, 4-directional movement | Integer grid separate from fixed-point world positions; 4-directional simplifies pathfinding |
| 01-02 | Unit stats in lookup table, not ECS components | Stats are immutable per type; reduces entity memory and query overhead |
| 01-01 | Use I20F12 for positions (±524k range, 1/4096 precision) | Sufficient for 512x512 map with sub-pixel precision |
| 01-01 | Use I16F16 for combat values (±32k range, 1/65536 precision) | Handles health pools up to 32k with fine-grained damage |
| 01-01 | Pin all simulation-critical dependencies with = prefix | Guarantees determinism across builds and environments |
| 01-01 | Wrap RNG in SimRng resource instead of direct ChaCha8Rng | Enforces single source of randomness, prevents accidental ThreadRng |
| - | Deterministic simulation core must come first | Retrofit cost is critical per research |
| - | Rust chosen for simulation engine | Determinism, performance, safety |
| - | 10Hz fixed tick rate for all game logic | Replay verification |
| - | Seeded RNG with ChaCha8 for replay verification | Determinism guarantee |

### Pending Todos

None yet.

### Blockers/Concerns

**Phase 1 Status: COMPLETE ✅**
- ✅ HashMap non-determinism: RESOLVED - Zero HashMaps in codebase
- ✅ Floating-point non-determinism: RESOLVED - Zero floats in codebase
- ✅ ECS borrow checker: VALIDATED - Command buffer pattern works
- ✅ Determinism verification: PASSED - 100 identical runs from same seed
- ✅ Full match execution: VERIFIED - Matches run to completion with winner
- ✅ All Phase 1 success criteria: MET

**Phase 2 Ready:**
- Simulation API complete (new_with_setup, tick, run_match)
- EventLog provides filtered events by LOD level
- MatchState tracks VP, winner, match phase

**Phase 4 Research Needs:**
- Three.js event processing and interpolation strategies require deeper research
- Fog-of-war visualization patterns are complex

## Session Continuity

Last session: 2026-02-13 16:38 UTC
Stopped at: Completed 02-04-PLAN.md (Command Validation)
Resume file: None
Next up: 02-05-PLAN.md (Integration Testing)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-13*
