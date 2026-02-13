# Architecture Patterns: MoltBots Battleground

**Domain:** Deterministic game server with external AI agents
**Researched:** 2026-02-13
**Confidence:** MEDIUM (based on established patterns from competitive gaming and event sourcing systems)

## Executive Summary

MoltBots Battleground requires a **three-tier architecture** with strict process boundaries:

1. **Core Simulation (Rust)** - Deterministic game engine running in isolation
2. **Orchestration Layer (Rust/Node.js)** - Match lifecycle, agent I/O, event distribution
3. **Presentation Layer (Web)** - Live spectating and replay viewers

The architecture is built around **event sourcing with deterministic replay** as the central pattern. Every match produces a complete event log that enables verification, spectating, and post-match analysis. The simulation engine is completely isolated from I/O concerns, ensuring determinism regardless of network conditions or agent latency.

**Critical architectural decision:** The simulation engine must be **I/O-free and single-threaded** to guarantee determinism. All external communication (agent requests, event streaming) happens outside the simulation loop.

## Recommended Architecture

### System Overview (ASCII Diagram)

```
┌─────────────────────────────────────────────────────────────────┐
│                        CLIENT LAYER                              │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │ Web Viewer   │  │ Web Viewer   │  │ Web Viewer   │          │
│  │ (Spectator)  │  │ (Replay)     │  │ (Player)     │          │
│  └──────┬───────┘  └──────┬───────┘  └──────┬───────┘          │
│         │ WebSocket       │ HTTP GET        │ WebSocket         │
└─────────┼─────────────────┼─────────────────┼───────────────────┘
          │                 │                 │
┌─────────┼─────────────────┼─────────────────┼───────────────────┐
│         │    ORCHESTRATION LAYER (Node.js)  │                   │
│  ┌──────▼─────────┐  ┌───▼────────┐  ┌─────▼──────┐           │
│  │ Event Streamer │  │ Replay API │  │ Matchmaker │           │
│  │ (WebSocket)    │  │            │  │            │           │
│  └───────▲────────┘  └────────────┘  └─────┬──────┘           │
│          │                                  │                   │
│  ┌───────┴────────────────────────────┬────▼──────┐           │
│  │     Match Orchestrator             │ Agent I/O │           │
│  │  - Lifecycle management            │ Manager   │           │
│  │  - Event bus                       │           │           │
│  │  - Replay writer                   │           │           │
│  └───────┬────────────────────────────┴────▲──────┘           │
│          │ FFI/IPC                          │ HTTP/WebSocket   │
└──────────┼──────────────────────────────────┼──────────────────┘
           │                                  │
┌──────────▼──────────────────────────────────┼──────────────────┐
│  SIMULATION LAYER (Rust - Deterministic)    │                  │
│  ┌─────────────────────────────────────┐    │                  │
│  │   Simulation Engine (I/O-free)      │    │                  │
│  │  ┌────────────┐  ┌────────────┐     │    │                  │
│  │  │ Tick Loop  │→ │ World State│     │    │                  │
│  │  │ (10Hz)     │  │ (Grid)     │     │    │                  │
│  │  └────┬───────┘  └────────────┘     │    │                  │
│  │       │                              │    │                  │
│  │  ┌────▼───────┐  ┌────────────┐     │    │                  │
│  │  │ Combat Sys │  │ Pathfinding│     │    │                  │
│  │  │            │  │ (A*)       │     │    │                  │
│  │  └────────────┘  └────────────┘     │    │                  │
│  │       │                              │    │                  │
│  │  ┌────▼──────────────────────┐      │    │                  │
│  │  │   Event Emitter           │      │    │                  │
│  │  │   (LOD0/1/2 filtering)    │      │    │                  │
│  │  └───────────────────────────┘      │    │                  │
│  └─────────────────────────────────────┘    │                  │
└─────────────────────────────────────────────┼──────────────────┘
                                              │
┌─────────────────────────────────────────────┼──────────────────┐
│         EXTERNAL AGENTS                     │                  │
│  ┌──────────┐  ┌──────────┐  ┌─────────────▼┐                 │
│  │ OpenClaw │  │ Python   │  │ LLM-based    │                 │
│  │ Agent    │  │ Bot      │  │ Agent        │                 │
│  └──────────┘  └──────────┘  └──────────────┘                 │
└────────────────────────────────────────────────────────────────┘
```

### Process Boundaries

| Process | Technology | Responsibility | I/O Constraints |
|---------|-----------|----------------|-----------------|
| **Simulation Engine** | Rust (single-threaded) | Game logic, physics, combat | NO NETWORK, NO FILE I/O during ticks |
| **Match Orchestrator** | Rust or Node.js | Match lifecycle, agent coordination | Handles all I/O, calls simulation via API |
| **Event Streamer** | Node.js/WebSocket | Broadcast events to viewers | Receives events from orchestrator |
| **Replay Service** | Node.js/HTTP | Serve replay files, verification | Read-only access to replay storage |
| **Web Viewer** | Browser/Three.js | Rendering, UI | Receives events via WebSocket |
| **External Agents** | Any language | AI decision-making | Communicate via HTTP/WebSocket |

**Why this boundary?** Isolating the simulation engine from I/O is the only way to guarantee determinism. Network latency, file system delays, and thread scheduling are all sources of non-determinism. The engine must be a pure function: `(state, actions, seed) → (new_state, events)`.

## Component Boundaries

### 1. Simulation Engine (Rust Core)

**Responsibility:** Execute game logic deterministically

**Public API:**
```rust
pub struct SimulationEngine {
    world: WorldState,
    rng: SeededRng,
}

impl SimulationEngine {
    // Create new match with seed
    pub fn new(config: MatchConfig, seed: u64) -> Self;

    // Execute one tick with actions from all agents
    pub fn tick(&mut self, actions: Vec<AgentActions>) -> TickResult;

    // Generate observation for specific agent (fog-of-war filtered)
    pub fn observe(&self, agent_id: AgentId) -> Observation;

    // Get current tick number
    pub fn current_tick(&self) -> u64;

    // Serialize entire state (for snapshots)
    pub fn snapshot(&self) -> Vec<u8>;

    // Restore from snapshot
    pub fn restore(snapshot: &[u8]) -> Self;
}

pub struct TickResult {
    pub events: Vec<GameEvent>,
    pub match_status: MatchStatus, // Running | Complete { winner }
}
```

**Internal Components:**
- **World State:** Grid, units, control points, resources, fog-of-war
- **Combat System:** Projectile physics, damage calculation, abilities
- **Pathfinding:** A* implementation (cached between ticks for performance)
- **RNG:** Seeded PRNG (ChaCha8 recommended for speed + quality)
- **Event Emitter:** Generates events with LOD levels

**Determinism Guarantees:**
1. **No system time:** Use tick counter, not `std::time`
2. **No floating point non-associativity:** Use fixed-point math or carefully ordered operations
3. **Deterministic HashMap iteration:** Use `IndexMap` or `BTreeMap`
4. **No threading during tick:** Single-threaded execution only
5. **Explicit ordering:** Agent actions sorted by agent ID before processing

### 2. Match Orchestrator

**Responsibility:** Coordinate match lifecycle and I/O

**State Machine:**
```
[CREATED] → [LOBBY] → [COUNTDOWN] → [RUNNING] → [COMPLETE]
              ↓                         ↓
           [CANCELLED]              [ABORTED]
```

**Per-Tick Flow:**
```
1. Wait for tick time (100ms intervals for 10Hz)
2. Request actions from all agents (parallel, with timeout)
3. Collect actions, insert NOOP for timed-out agents
4. Call simulation.tick(actions)
5. Broadcast events to viewers (via event bus)
6. Write events to replay log
7. Update match state
8. If match complete: finalize replay, update ELO
```

**Agent I/O Protocol:**
```
// Every tick:
POST /agent/{agent_id}/action
Request: { "tick": 42, "observation": {...}, "time_budget_ms": 50 }
Response: { "actions": [...] }
Timeout: 50ms → NOOP

// Initial connection:
POST /agent/register
Request: { "agent_name": "...", "tier": "bronze" | "gold" }
Response: { "agent_id": "..." }
```

**Technology Choice:** Node.js recommended for orchestrator due to:
- Natural async I/O for agent requests (Promise.all with timeout)
- WebSocket support for viewer connections
- Easy FFI to Rust simulation via NAPI or child process

Alternative: Pure Rust with Tokio (more complex but single-language codebase).

### 3. Event System

**Event Format:**
```typescript
interface GameEvent {
  tick: number;
  timestamp: number; // Unix millis (for replay timeline)
  type: string; // "unit_spawned", "unit_moved", "unit_died", etc.
  lod: 0 | 1 | 2; // LOD level
  data: any; // Event-specific payload
}
```

**LOD Levels:**
- **LOD0:** All events (unit moved, projectile created, damage dealt)
- **LOD1:** Key events (unit spawned/died, control point captured, ability used)
- **LOD2:** Summary only (match start/end, score updates)

**Event Bus Implementation:**
```typescript
class EventBus {
  private subscribers: Map<LOD, Set<EventListener>>;

  emit(event: GameEvent) {
    // Send to all subscribers at event.lod or higher
    for (let lod = event.lod; lod <= 2; lod++) {
      this.subscribers.get(lod)?.forEach(listener =>
        listener.onEvent(event)
      );
    }
  }

  subscribe(lod: LOD, listener: EventListener) { ... }
}
```

**Consumers:**
1. **Replay Writer:** Subscribes to LOD0 (everything)
2. **Live Viewers:** Subscribe to LOD1 or LOD2 (based on bandwidth)
3. **Match Logger:** Subscribes to LOD2 (for match history DB)

### 4. Agent API Layer

**Agent Tiers:**

| Tier | Commands | Example |
|------|----------|---------|
| Bronze | High-level intents | `{"intent": "attack", "target": "control_point_A"}` |
| Gold | Per-unit commands | `{"unit_123": {"move": [10, 20]}, "unit_456": {"attack": "unit_789"}}` |

**Observation Format (Fog-of-War Filtered):**
```json
{
  "tick": 42,
  "my_units": [
    {"id": "u123", "type": "soldier", "pos": [5, 5], "hp": 80, "max_hp": 100}
  ],
  "visible_enemy_units": [
    {"id": "u789", "type": "tank", "pos": [10, 10], "hp": 120, "max_hp": 150}
  ],
  "visible_control_points": [
    {"id": "cp_A", "pos": [15, 15], "owner": "enemy", "capture_progress": 0.5}
  ],
  "resources": {"energy": 500, "metal": 200},
  "grid_visibility": [[true, true, false, ...], ...] // Visible tiles
}
```

**Timeout Handling:**
- Agents get 50ms per tick (configurable)
- Timeout → NOOP (unit keeps previous action or stops)
- 3 consecutive timeouts → agent disconnected, match aborted

### 5. Replay System

**Storage Format: Event Log + Metadata**

```json
// replay_<match_id>.json
{
  "version": "1.0.0",
  "match_id": "m-12345",
  "seed": 9876543210,
  "config": {
    "map": "desert_valley",
    "game_mode": "conquest",
    "tick_rate": 10
  },
  "agents": [
    {"id": "a1", "name": "OpenClaw v1.2", "tier": "gold"},
    {"id": "a2", "name": "RandomBot", "tier": "bronze"}
  ],
  "events": [
    {"tick": 0, "type": "match_started", "lod": 2, "data": {}},
    {"tick": 1, "type": "unit_spawned", "lod": 1, "data": {...}},
    // ... thousands of events
    {"tick": 6000, "type": "match_ended", "lod": 2, "data": {"winner": "a1"}}
  ]
}
```

**Verification Protocol:**
1. Load replay file
2. Create new simulation with same seed + config
3. Replay all agent actions from event log
4. Compare output events with stored events
5. If mismatch → simulation version incompatibility or corruption

**Snapshot Optimization (for long matches):**
```json
{
  "snapshots": [
    {"tick": 0, "state": "<base64>"},
    {"tick": 1000, "state": "<base64>"},
    {"tick": 2000, "state": "<base64>"}
  ],
  "diffs": [
    {"tick": 1, "events": [...]}, // Ticks 1-999
    {"tick": 1000, "events": [...]}, // Ticks 1000-1999
  ]
}
```

This allows fast seeking: Jump to snapshot at tick 1000, then replay diffs from there.

### 6. Web Viewer (Three.js)

**Architecture:**
```typescript
// Main viewer class
class BattlefieldViewer {
  scene: THREE.Scene;
  camera: THREE.Camera;
  renderer: THREE.WebGLRenderer;
  eventProcessor: EventProcessor;

  // Live mode: receive events via WebSocket
  connectLive(matchId: string) {
    const ws = new WebSocket(`ws://server/match/${matchId}/stream`);
    ws.onmessage = (msg) => {
      const event = JSON.parse(msg.data);
      this.eventProcessor.process(event);
    };
  }

  // Replay mode: load event log and simulate playback
  loadReplay(replayUrl: string) {
    fetch(replayUrl)
      .then(r => r.json())
      .then(replay => {
        this.eventProcessor.loadEvents(replay.events);
        this.startPlayback();
      });
  }
}

// Event processor translates game events to 3D updates
class EventProcessor {
  private entities: Map<string, THREE.Object3D>;

  process(event: GameEvent) {
    switch (event.type) {
      case 'unit_spawned':
        this.spawnUnit(event.data);
        break;
      case 'unit_moved':
        this.moveUnit(event.data);
        break;
      case 'unit_died':
        this.removeUnit(event.data);
        break;
      // ... handle all event types
    }
  }
}
```

**Interpolation for Smoothness:**
```typescript
// Game runs at 10Hz, but we render at 60fps
// Interpolate between tick states

class UnitEntity {
  currentPos: Vector3;
  targetPos: Vector3;
  lastTickTime: number;

  update(dt: number) {
    // Lerp toward target position
    const progress = (Date.now() - this.lastTickTime) / 100; // 100ms per tick
    this.currentPos.lerp(this.targetPos, Math.min(progress, 1.0));
    this.mesh.position.copy(this.currentPos);
  }

  onTickEvent(pos: Vector3) {
    this.targetPos = pos;
    this.lastTickTime = Date.now();
  }
}
```

### 7. Matchmaking (Simple V1)

**Queue-based matchmaking:**
```typescript
class Matchmaker {
  private queue: Agent[] = [];

  async enqueue(agent: Agent) {
    this.queue.push(agent);

    // Simple pairing: first two in queue
    if (this.queue.length >= 2) {
      const [p1, p2] = this.queue.splice(0, 2);
      await this.createMatch(p1, p2);
    }
  }

  async createMatch(a1: Agent, a2: Agent) {
    const matchId = generateId();
    const seed = generateSeed();
    const match = new MatchOrchestrator(matchId, seed, [a1, a2]);
    await match.start();
  }
}
```

**ELO Update (post-match):**
```typescript
function updateElo(winner: Agent, loser: Agent) {
  const K = 32; // ELO K-factor
  const expectedWin = 1 / (1 + Math.pow(10, (loser.elo - winner.elo) / 400));

  winner.elo += K * (1 - expectedWin);
  loser.elo += K * (0 - (1 - expectedWin));
}
```

## Data Flow Patterns

### Pattern 1: Agent Request Flow (Bronze Tier)

```
TICK START
  ↓
Orchestrator: Generate observations
  ↓
[PARALLEL] Send POST requests to all agents
  Agent A: /action → {"intent": "attack", "target": "cp_A"}
  Agent B: /action → {"intent": "defend", "target": "cp_B"}
  ↓
Collect responses (or NOOP if timeout)
  ↓
Translate intents to low-level actions (Bronze → Gold tier internally)
  ↓
Simulation.tick(actions)
  ↓
Emit events
  ↓
[PARALLEL]
  - Broadcast to viewers (WebSocket)
  - Write to replay log (append to file)
  - Update match state (DB or in-memory)
  ↓
TICK END (wait for next 100ms interval)
```

### Pattern 2: Event Streaming Flow

```
Simulation emits event
  ↓
Event Bus.emit(event)
  ↓
[FAN-OUT]
  ├─→ Replay Writer: Append to replay file
  ├─→ Viewer 1 (LOD0): Send full event
  ├─→ Viewer 2 (LOD1): Send only if lod <= 1
  └─→ Match Logger: Send only if lod = 2
```

### Pattern 3: Replay Verification Flow

```
Load replay file
  ↓
Extract: seed, config, agent_actions_per_tick
  ↓
Create fresh simulation(seed, config)
  ↓
FOR each tick:
  sim.tick(actions_from_replay[tick])
  compare sim.events with replay.events[tick]
  ↓
  IF mismatch:
    FAIL: "Replay corrupted or version mismatch"
  ↓
END FOR
  ↓
SUCCESS: Replay verified
```

## Anti-Patterns to Avoid

### Anti-Pattern 1: Simulation-Driven I/O

**What:** Having the simulation engine directly call agent APIs or write to disk

**Why bad:**
- Network delays introduce non-determinism
- File I/O can block or fail, breaking determinism
- Testing becomes impossible (can't mock network in pure simulation)

**Instead:** Orchestrator handles ALL I/O, simulation is a pure function

**Example (BAD):**
```rust
// Inside simulation tick
fn tick(&mut self) {
    for agent in &self.agents {
        let action = self.request_action_from_agent(agent.url); // NETWORK CALL!
        self.apply_action(action);
    }
}
```

**Example (GOOD):**
```rust
// Orchestrator collects actions first
let actions = orchestrator.collect_agent_actions().await;
let result = simulation.tick(actions); // Pure function
```

### Anti-Pattern 2: Floating-Point Determinism Assumptions

**What:** Assuming floating-point math is deterministic across platforms

**Why bad:**
- Different CPUs may optimize FP operations differently
- Associativity issues: `(a + b) + c != a + (b + c)` for floats
- Library updates can change math implementations

**Instead:** Use fixed-point math or enforce strict FP ordering

**Example (BAD):**
```rust
let damage = (unit.attack * distance_multiplier * random_factor).round();
```

**Example (GOOD):**
```rust
// Fixed-point with explicit ordering
let damage_fixed = (unit.attack_fixed * distance_multiplier_fixed) / FIXED_SCALE;
let damage_with_rng = (damage_fixed * random_factor_fixed) / FIXED_SCALE;
let damage = damage_with_rng / FIXED_SCALE; // Final conversion
```

### Anti-Pattern 3: Event Sourcing Without Snapshots

**What:** Storing only events, requiring full replay from tick 0 for any verification

**Why bad:**
- Long matches (10 minutes = 6000 ticks) take minutes to verify
- Seeking in replay viewer is slow
- Storage grows unbounded

**Instead:** Periodic snapshots + delta events

**Example (BAD):**
```json
// 10-minute match = 6000 events, must replay all
{"events": [/* 6000 events */]}
```

**Example (GOOD):**
```json
{
  "snapshots": [
    {"tick": 0, "state": "..."},
    {"tick": 1000, "state": "..."},
    {"tick": 2000, "state": "..."}
  ],
  "events": [/* Only events since last snapshot */]
}
```

### Anti-Pattern 4: Unbounded Agent Timeout

**What:** Waiting indefinitely for agent responses

**Why bad:**
- Slow/crashed agents block entire match
- No fairness (fast agents penalized by slow opponents)
- DDoS vulnerability

**Instead:** Strict per-tick timeout with NOOP fallback

**Example (BAD):**
```javascript
const action = await fetch(agentUrl); // No timeout!
```

**Example (GOOD):**
```javascript
const controller = new AbortController();
const timeout = setTimeout(() => controller.abort(), 50);
try {
  const action = await fetch(agentUrl, { signal: controller.signal });
} catch (err) {
  return NOOP_ACTION; // Timeout or error
}
```

### Anti-Pattern 5: Shared State Between Matches

**What:** Reusing simulation engine instance across multiple matches

**Why bad:**
- State leakage between matches
- RNG seed corruption
- Makes parallel match execution impossible

**Instead:** Fresh simulation instance per match

**Example (BAD):**
```rust
// Global simulation reused
static mut SIMULATION: Option<SimulationEngine> = None;

fn start_match(config: MatchConfig) {
    unsafe { SIMULATION.as_mut().unwrap().reset(config); } // BAD!
}
```

**Example (GOOD):**
```rust
fn start_match(config: MatchConfig, seed: u64) -> MatchOrchestrator {
    let simulation = SimulationEngine::new(config, seed); // Fresh instance
    MatchOrchestrator::new(simulation)
}
```

## Scalability Considerations

| Concern | At 10 Users | At 100 Users | At 1000 Users |
|---------|------------|--------------|---------------|
| **Concurrent Matches** | 5 matches | 50 matches | 500 matches |
| **Approach** | Single process | Multi-process on one machine | Distributed (future) |
| **Database** | SQLite | PostgreSQL | Sharded PostgreSQL |
| **Replay Storage** | Local filesystem | Local filesystem + CDN cache | S3 + CDN |
| **Viewer Connections** | Direct WebSocket | WebSocket with load balancing | Viewer server cluster |
| **Agent Latency** | 50ms timeout OK | 50ms timeout OK | May need geographic regions |

**V1 Constraints (Local Deployment):**
- Single machine (8-core CPU, 16GB RAM)
- ~50 concurrent matches (assuming 100ms tick, 20ms agent latency)
- SQLite for match history
- Local filesystem for replays
- Single orchestrator process

**Future Scaling (V2+):**
- Match servers: Kubernetes pods, one match per pod
- Replay storage: S3 with CloudFront CDN
- Viewer cluster: Separate WebSocket servers
- Database: PostgreSQL with read replicas

## Project Structure

```
moltBattle/
├── simulation/           # Rust simulation engine (crate)
│   ├── src/
│   │   ├── lib.rs       # Public API
│   │   ├── world.rs     # World state
│   │   ├── combat.rs    # Combat system
│   │   ├── pathfinding.rs
│   │   ├── events.rs    # Event generation
│   │   └── rng.rs       # Seeded RNG
│   ├── tests/
│   │   └── determinism_tests.rs  # Critical!
│   └── Cargo.toml
│
├── orchestrator/        # Match orchestration (Node.js or Rust)
│   ├── src/
│   │   ├── match_orchestrator.ts
│   │   ├── agent_io.ts
│   │   ├── event_bus.ts
│   │   ├── replay_writer.ts
│   │   └── matchmaker.ts
│   ├── ffi/             # Bindings to Rust simulation
│   └── package.json
│
├── web/                 # Web viewer (Three.js)
│   ├── src/
│   │   ├── viewer.ts
│   │   ├── event_processor.ts
│   │   ├── entities/
│   │   │   ├── unit.ts
│   │   │   ├── projectile.ts
│   │   │   └── effects.ts
│   │   └── ui/
│   └── package.json
│
├── server/              # HTTP/WebSocket server
│   ├── src/
│   │   ├── main.ts
│   │   ├── routes/
│   │   │   ├── matches.ts
│   │   │   ├── agents.ts
│   │   │   └── replays.ts
│   │   └── websocket/
│   │       └── stream.ts
│   └── package.json
│
├── agents/              # Example agents
│   ├── random_bot/
│   ├── openclaw_adapter/
│   └── llm_agent/
│
├── replays/             # Replay storage
│   └── *.json
│
└── .planning/
    └── research/
        └── ARCHITECTURE.md  # This file
```

## Build Order (Dependency-Based)

### Phase 1: Core Simulation
**Goal:** Deterministic engine that can run matches without I/O

**Components:**
1. World state representation
2. Basic unit movement
3. Seeded RNG
4. Combat system
5. Event emission (LOD0 only initially)
6. Determinism tests

**Deliverable:** Rust library with `simulation.tick(actions) -> events`

**Why first:** Everything depends on this. Must be deterministic from day 1.

### Phase 2: Orchestrator + Simple Agent
**Goal:** Run a match with one hard-coded agent

**Components:**
1. Match orchestrator (lifecycle management)
2. Tick loop (10Hz timing)
3. Agent I/O (HTTP API)
4. Simple random bot (test agent)
5. Replay writer (basic event log)

**Deliverable:** Can run a match, agent receives observations, replay saved

**Why next:** Validates simulation API, establishes orchestration patterns

### Phase 3: Event Streaming + Basic Viewer
**Goal:** See matches in real-time

**Components:**
1. Event bus
2. WebSocket server
3. Three.js viewer (basic 3D rendering)
4. Event processor (translate events to 3D)
5. Live spectating

**Deliverable:** Browser connects to match, sees units move in 3D

**Why next:** Visual feedback loop accelerates development

### Phase 4: Replay System
**Goal:** Record and playback matches

**Components:**
1. Replay file format
2. Replay API endpoint
3. Viewer replay mode
4. Verification protocol

**Deliverable:** Can save match, load in viewer, verify determinism

**Why next:** Enables testing and debugging of complex scenarios

### Phase 5: Agent Tiers + Bronze API
**Goal:** High-level intent API for simpler agents

**Components:**
1. Bronze tier intent parser
2. Intent → low-level action translator
3. Multiple agent support in orchestrator
4. Agent timeout handling

**Deliverable:** Agent can send `{"intent": "attack"}` instead of unit commands

**Why next:** Makes agent development easier, enables LLM agents

### Phase 6: Matchmaking + ELO
**Goal:** Automatic match pairing with ranking

**Components:**
1. Matchmaker queue
2. ELO calculation
3. Match history database
4. Agent profiles

**Deliverable:** Agents can join queue, get matched, earn ELO

**Why next:** Enables competitive play

### Phase 7: Polish + Production
**Goal:** Production-ready deployment

**Components:**
1. LOD1/LOD2 event levels
2. Snapshot-based replays
3. Viewer UI (controls, scoreboard, etc.)
4. Error handling and recovery
5. Monitoring and logging

**Deliverable:** Stable, usable product

## Confidence Assessment

**Overall Confidence: MEDIUM**

Confidence based on established patterns from competitive gaming (StarCraft, Dota 2), event sourcing systems, and deterministic simulation literature. However, specific implementation details (Rust FFI performance, Three.js event processing latency) require validation.

| Aspect | Confidence | Reasoning |
|--------|-----------|-----------|
| **Deterministic Simulation** | HIGH | Well-understood problem, established patterns (lockstep, event sourcing) |
| **Agent I/O Pattern** | MEDIUM | HTTP request/response is standard, but timeout handling needs testing |
| **Event Streaming** | HIGH | WebSocket fan-out is proven pattern, used by live sports streaming |
| **Replay Verification** | HIGH | Event sourcing guarantees this works if simulation is deterministic |
| **Three.js Viewer** | MEDIUM | Standard web 3D stack, but interpolation quality needs tuning |
| **Process Boundaries** | MEDIUM | Node.js/Rust FFI is established but adds complexity vs pure Rust |
| **Scalability** | LOW | Single-machine constraints are clear, but actual limits need profiling |

## Sources

**Confidence Level:** MEDIUM - Based on training data (as of January 2025)

This architecture is synthesized from established patterns in:
- **Deterministic simulation:** Lockstep networking (Age of Empires, StarCraft)
- **Event sourcing:** CQRS/ES patterns from DDD community
- **Replay systems:** Multiplayer game replays (League of Legends, Dota 2)
- **Agent-based systems:** AlphaStar (DeepMind), OpenAI Five architectures

**Note:** No external verification performed (WebSearch unavailable). Patterns are from training data and may not reflect 2026 best practices. Recommend verifying with:
- Rust game development community (r/rust_gamedev)
- Event sourcing references (Martin Fowler's work)
- Deterministic simulation papers (Gabriel Gambetta's articles)

## Critical Success Factors

1. **Determinism Tests First:** Write tests that run same match 100 times, verify identical output
2. **I/O Isolation:** Never let simulation touch network/filesystem
3. **Event Sourcing Discipline:** Every match must be fully reproducible from replay
4. **Agent Timeout Enforcement:** Hard 50ms limit, no exceptions
5. **Version Tagging:** Every replay includes simulation version for compatibility checking

## Open Questions for Phase-Specific Research

- **Rust FFI Performance:** Should orchestrator be Rust (Tokio) or Node.js (easier async)?
- **Snapshot Frequency:** Every 1000 ticks? Every 5 minutes? Tune based on replay size vs seek speed
- **Three.js Optimization:** How many units before FPS drops? May need LOD for unit models
- **Agent Protocol:** HTTP request/response or persistent WebSocket? Latency tradeoffs?
- **Database Choice:** SQLite sufficient for V1 or jump to PostgreSQL immediately?
