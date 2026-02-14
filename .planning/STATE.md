# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-13)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** Phase 4: 3D Viewer + Event Streaming

## Current Position

Phase: 4 of 7 (3D Viewer + Event Streaming) — IN PROGRESS
Plan: 6 of 7 complete
Status: In progress
Last activity: 2026-02-14 — Completed 04-06-PLAN.md

Progress: [████████████████████░] 95% (21 of 22 plans complete across phases 1-4)

## Performance Metrics

**Velocity:**
- Total plans completed: 21
- Average duration: 8.5 min
- Total execution time: 2.96 hours

**By Phase:**

| Phase | Plans | Total  | Avg/Plan |
|-------|-------|--------|----------|
| 01    | 7     | 54m    | 7.7m     |
| 02    | 5     | 91m    | 18.2m    |
| 03    | 3     | 17m    | 5.7m     |
| 04    | 6     | 17m    | 2.8m     |

**Recent Trend:**
- Last 5 plans: 04-02 (6m), 04-03 (3m), 04-04 (2m), 04-05 (2m), 04-06 (2m)
- Trend: Phase 4 maintaining exceptional velocity - clean architecture paying dividends

*Updated after each plan completion*

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

| Phase | Decision | Rationale |
|-------|----------|-----------|
| 04-06 | Drei Html for health bars | DOM-based health bars simplest for 10 units; can optimize to sprite-based later if needed |
| 04-06 | HP color thresholds (green >50%, yellow 25-50%, red <25%) | Clear visual health state at a glance; standard gaming convention |
| 04-06 | Perspective change via reconnect | Server filters per-connection; reconnecting is simpler than dynamic filtering |
| 04-06 | Replay full view only (Phase 4) | Team perspective filtering requires separate per-team replay exports; deferred optimization |
| 04-06 | Team colors in scoreboard (blue/red) | Matches unit rendering colors for visual consistency and instant team recognition |
| 04-05 | Replay snapshot-based playback | Replay advances through snapshots (not individual ticks); replay-export produces periodic snapshots (every 100 ticks), playback iterates at configurable speed |
| 04-05 | Shared rendering pipeline for live and replay | Replay feeds data through same store.updateFromObservation as WebSocket; zero rendering code duplication |
| 04-05 | RAF-based playback loop | ReplayPlayer uses requestAnimationFrame independent of R3F useFrame; precise control over speed/pause |
| 04-05 | Connection panel auto-hide | ConnectionPanel hides when connected or replay loaded; clean UX, panel only needed for mode selection |
| 04-04 | Instanced meshes group units by type | One InstancedMesh per unit type (tank/skirmisher/disruptor/scout) for efficient rendering vs individual meshes per unit |
| 04-04 | Type-specific geometries for unit types | Tank=Box(0.7×0.7×0.9), Skirmisher=Box(0.5×0.5×0.7), Disruptor=Octahedron(0.45), Scout=Sphere(0.35) for instant visual recognition |
| 04-04 | Standard team colors blue/red with gray for dead | Team 0=#3b82f6 (blue), Team 1=#ef4444 (red), dead=#666666 (gray) provides high contrast and clear state indication |
| 04-04 | Control points show ownership via cylinder color | Cylinder (1.2r, 0.3h) with ring indicator (2.0r) at 0.2 opacity shows capture radius |
| 04-04 | Resource nodes use emissive glow for active state | Active nodes green (#48bb78) with 0.3 emissive, depleted gray (#4a5568) no emissive, channeling shows team ring |
| 04-03 | 150ms render delay for interpolation buffer | Balances network jitter buffer (prevents stuttering) with acceptable spectator latency |
| 04-03 | Units indexed by 'team_index' key | ${unit.unit_id.team}_${unit.unit_id.index} enables O(1) lookups in store and interpolator |
| 04-03 | Linear interpolation for 10Hz snapshots | Sufficient for grid-based movement, simpler than cubic/hermite |
| 04-03 | Clamped alpha (0-1) in interpolation | Prevents extrapolation beyond latest snapshot, avoids predicting future positions |
| 04-02 | team=255 represents full view in build_observation | Need special team value for spectators/replay that bypasses fog-of-war; shows all units, energy=0 |
| 04-02 | Spectator identified by UUID, not channel address | Raw pointer comparison across await violates Send trait; UUID enables clean thread-safe cleanup |
| 04-02 | Spectator perspective via first message | WebSocket upgrade doesn't support query params easily; JSON message pattern flexible and extensible |
| 04-02 | Replay export outputs to stdout | Unix philosophy - pipe to jq, redirect to file; keeps CLI simple and composable |
| 04-02 | Snapshot conversion to viewer format | Raw ECS UnitStateData with fixed-point bits not viewer-friendly; deserialize and map to clean JSON types |
| 04-01 | TypeScript types mirror Rust protocol exactly (manual mirroring, not auto-generated) | Keeps build simple, types are stable, manual sync ensures understanding |
| 04-01 | React 19 for latest features and performance | Latest stable with R3F 9 compatibility |
| 04-01 | Grid positioned at [32, 0, 32] to center 64x64 battlefield | Aligns with 0-based indexing, camera target centered |
| 04-01 | OrbitControls maxPolarAngle prevents camera from going underground | Better UX, prevents confusing inverted views |
| 03-03 | Backward seeking via reset + replay from 0 | Simple implementation, acceptable for 7200-tick match (<1 sec in release); snapshot optimization deferred |
| 03-03 | apply_single_action made public | ReplayPlayer needs to re-apply actions during playback; shared logic with orchestrator |
| 03-03 | verify_replay checks all snapshots | Hash comparison at every snapshot tick proves determinism at multiple checkpoints |
| 03-03 | SnapshotCheck with per-snapshot diagnostics | Shows expected vs actual hash for each tick; clear debugging when determinism breaks |
| 03-02 | ReplayRecorder is passive (never modifies state) | Zero risk of affecting match outcomes or determinism; only observes via cloned actions |
| 03-02 | Optional output_path in recorder | Flexibility for in-memory testing; finish_to_replay() vs finish() pattern |
| 03-02 | Recorder owned by MatchOrchestrator | Opt-in replay recording; zero overhead when None |
| 03-02 | Snapshots at tick 0 + every 100 + final | Tick 0 = initial state, periodic = seeking support, final = match end capture |
| 03-01 | Sort all ECS collections by ID before serialization | Ensures deterministic hashing - ECS iteration order is non-deterministic |
| 03-01 | MBRS magic bytes with version field | Fast file format detection without decompressing, supports future format upgrades |
| 03-01 | WorldStateData as serializable ECS representation | bevy_ecs::World cannot be directly serialized; need custom types for snapshot |
| 03-01 | Serialize fixed-point as raw i32 bits | Ensures exact reproduction of fixed-point values via .to_bits() |
| 03-01 | zstd level 3 for replay compression | Balance of compression ratio and speed; replays aren't written in hot path |
| 03-01 | Postcard for replay serialization | Deterministic, schema evolution support, smaller size than bincode |
| 02-05 | Match assignments registry for command routing | Maps agent_id to (match_id, team, command_tx) for routing commands from sessions to correct orchestrator |
| 02-05 | Lazy state transition from Queued to Playing | Session transitions on first Action message, handles timing between match start and agent readiness |
| 02-05 | Simple LCG for dummy agent randomness | Avoids std_rng dependency, acceptable for agent-side (not simulation) randomness |
| 02-05 | Clap subcommands: serve vs match | Separates persistent server mode from ephemeral local match testing |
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

**Phase 2 Status: COMPLETE ✅**
- ✅ Agent connects via single WebSocket through match lifecycle
- ✅ Agent receives fog-of-war filtered observations every 100ms tick
- ✅ Agent sends Gold-tier commands, simulation executes them
- ✅ Agent timeout handling: >50ms inserts NOOP, 3 consecutive = forfeit
- ✅ Invalid actions return descriptive errors
- ✅ CLI runner executes local matches with dummy agents
- ✅ Command flow wired: Session -> Match Assignments -> Orchestrator
- ✅ Integration tests validate full agent lifecycle
- ✅ All 80 Phase 1 tests still passing (zero regressions)

**Phase 3 Status: COMPLETE ✅**
- ✅ Plan 01 complete: Replay file format with postcard, zstd, blake3
- ✅ Plan 02 complete: ReplayRecorder captures matches, CLI --replay-out flag added
- ✅ Plan 03 complete: ReplayPlayer re-executes replays, verify_replay proves determinism
- ✅ Matches produce compressed .mbreplay files with MBRS header
- ✅ ReplayPlayer with snapshot-based seeking (forward and backward)
- ✅ Verification checks all snapshots, detects tampering
- ✅ Full roundtrip determinism proof: same seed + actions = same hash
- ✅ Phase verified: 21/21 must-haves confirmed against codebase
- ✅ All 111 tests passing (103 lib + 5 determinism + 3 integration)

**Phase 4 Status: IN PROGRESS**
- ✅ Plan 01 complete: Viewer foundation with Vite + React + R3F, TypeScript protocol types, 64x64 grid scene
- ✅ Plan 02 complete: ResourceNodeSnapshot in observations, /spectate endpoint, replay-export CLI
- ✅ Plan 03 complete: WebSocket client, Zustand stores, interpolation buffer (10Hz to 60fps)
- ✅ Plan 04 complete: 3D entity rendering with instanced meshes, control points, resource nodes
- ✅ Plan 05 complete: Replay playback with timeline scrubber, speed controls, connection panel
- ✅ Plan 06 complete: HUD overlays with fog-of-war toggle, health bars, scoreboard
- Frontend project scaffolded with modern tooling
- TypeScript types match Rust ServerMessage protocol exactly
- 3D battlefield renders with OrbitControls
- Spectator endpoint at /spectate with full/team perspective support
- Resource nodes included in all Observe messages
- replay-export CLI converts .mbreplay to viewer JSON
- Data pipeline ready: WebSocket → Store → Interpolator
- gameStore indexes units by team_index, CPs/resource nodes by id
- InterpolationBuffer lerps positions with 150ms render delay
- Units render with type-specific shapes (box/octahedron/sphere) and team colors (blue/red)
- Control points show ownership with cylinders and capture rings
- Resource nodes display active (green emissive) vs depleted (gray) states
- Instanced mesh rendering optimizes performance
- Replay playback loads JSON files, plays at 0.5x-4x speed, supports timeline seeking
- Connection panel provides mode selection (live spectating vs replay)
- HUD overlay system with scoreboard (VP, tick, winner), health bars (HP-based colors), fog-of-war toggle
- Perspective switching (Full/Team A/Team B) via WebSocket reconnect
- Drei Html component for 3D health bar overlays above units
- Next: Plan 07 (spectator broadcasting from orchestrator)

**Blockers:** None

**Concerns:**
- Spectator broadcasting from orchestrator not yet implemented (viewer HUD complete, ready for live integration)
- All 103 library tests passing, zero regressions

## Session Continuity

Last session: 2026-02-14
Stopped at: Completed 04-06-PLAN.md
Resume file: None
Next up: Plan 04-07 (spectator broadcasting from orchestrator)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-14 — Plan 04-06 complete*
