# Phase 2: Agent API + Orchestration - Research

**Researched:** 2026-02-13
**Domain:** Rust async WebSocket server, agent orchestration, real-time game protocols
**Confidence:** HIGH

## Summary

This phase wraps the deterministic Phase 1 simulation engine with an async WebSocket server layer for agent connectivity. The established pattern in Rust game servers is to keep the simulation synchronous and I/O-free while wrapping it with Tokio-based async infrastructure. The standard stack combines axum (HTTP/WebSocket framework), tokio (async runtime), and serde (JSON message serialization).

**Key architectural decision**: The simulation remains single-threaded and deterministic. The WebSocket layer runs in a separate async context, buffering agent commands and feeding them to the simulation at each tick. This maintains Phase 1's determinism guarantees while adding network I/O.

The 10Hz tick rate (100ms intervals) with 50ms agent timeouts creates a tight timing constraint. Agents must receive state, process, and respond within half a tick. This requires careful timeout handling with `tokio::time::timeout` and graceful degradation (NOOP insertion) when agents fail to respond.

**Primary recommendation:** Use axum 0.7+ with native WebSocket support, tokio 1.50+ runtime, serde for JSON messages with internally-tagged enums, and jsonschema crate for input validation. Implement tick-based orchestration with mpsc channels for command collection and broadcast for state distribution.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| axum | 0.7+ | HTTP/WebSocket server framework | Built on tokio, native WebSocket support, ergonomic extractors, production-proven |
| tokio | 1.50+ | Async runtime | Industry standard, rich ecosystem, excellent time/timeout primitives, multi-threaded work-stealing scheduler |
| serde | 1.0+ | JSON serialization | De facto Rust serialization, zero-copy, strong typing with derive macros |
| serde_json | 1.0+ | JSON encoding | Official serde JSON backend, streaming support, maintains compatibility |
| bincode | 2.0+ | Binary event serialization (optional) | Compact, fast, already in Phase 1 deps |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| jsonschema | 0.27+ | JSON Schema validation | Input validation for agent messages, prevents malformed commands |
| tracing | 0.1+ | Structured logging | Production observability, async-aware, integrates with tokio |
| tracing-subscriber | 0.3+ | Log collection/formatting | Configures tracing output, JSON formatting for structured logs |
| clap | 4.5+ | CLI argument parsing | Local match runner command-line interface |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| axum | actix-web 4.x | Actix has actor model (good for isolation), but axum is simpler, better tokio integration |
| tokio | async-std | async-std is simpler API but tokio has larger ecosystem, better docs, and is industry standard (2026) |
| serde internally-tagged | externally-tagged | Externally tagged is default but internally tagged (`#[serde(tag = "type")]`) gives cleaner JSON for protocols |

**Installation:**
```bash
cargo add axum --features ws
cargo add tokio --features full
cargo add serde --features derive
cargo add serde_json
cargo add jsonschema
cargo add tracing
cargo add tracing-subscriber --features json,env-filter
cargo add clap --features derive
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── simulation/          # Phase 1: deterministic engine (NO async, NO I/O)
├── server/              # Phase 2: async WebSocket layer
│   ├── mod.rs           # Server initialization
│   ├── websocket.rs     # WebSocket upgrade handler
│   ├── protocol.rs      # Message type definitions (serde enums)
│   ├── session.rs       # Per-agent connection state machine
│   └── orchestrator.rs  # Match orchestration, tick loop
├── cli/                 # Local match runner binary
│   └── runner.rs        # Subprocess management for local agents
└── lib.rs               # Library root
```

### Pattern 1: Async Wrapper for Sync Simulation

**What:** Keep simulation synchronous, wrap with async infrastructure
**When to use:** When determinism is critical (all game servers, replays, testing)
**Example:**
```rust
// Simulation stays synchronous (Phase 1)
impl Simulation {
    pub fn tick(&mut self) { /* deterministic, no async */ }
}

// Orchestrator runs in async context (Phase 2)
async fn tick_loop(mut sim: Simulation, rx: Receiver<Commands>) {
    let mut interval = tokio::time::interval(Duration::from_millis(100));
    loop {
        interval.tick().await; // async sleep

        // Collect commands (with timeout)
        let commands = collect_commands_with_timeout(&rx, 50).await;

        // Feed to sync simulation
        apply_commands(&mut sim, commands);
        sim.tick(); // synchronous call

        // Broadcast state (async)
        broadcast_state(&sim).await;
    }
}
```

### Pattern 2: Internally Tagged Enum Protocol

**What:** Use `#[serde(tag = "type")]` for WebSocket message discrimination
**When to use:** All WebSocket protocols where clients/servers exchange typed messages
**Example:**
```rust
// Source: https://serde.rs/enum-representations.html
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMessage {
    Register { agent_name: String, version: String },
    Queue { queue_type: String },
    Action { tick: u64, actions: Vec<UnitAction> },
    Disconnect { reason: String },
}

// JSON representation:
// {"type": "register", "agent_name": "bot_v1", "version": "1.0"}
// {"type": "action", "tick": 42, "actions": [...]}
```

### Pattern 3: Per-Connection State Machine

**What:** Each WebSocket connection is an independent state machine (Unregistered → Registered → Queued → Playing)
**When to use:** Multi-phase connection lifecycle (auth, matchmaking, gameplay)
**Example:**
```rust
enum SessionState {
    Unregistered,
    Registered { name: String },
    Queued,
    Playing { match_id: Uuid, team: u8 },
}

struct AgentSession {
    state: SessionState,
    ws_tx: SplitSink<WebSocket, Message>,
}

// Transition on message receipt
impl AgentSession {
    async fn handle_message(&mut self, msg: ClientMessage) -> Result<(), Error> {
        match (&self.state, msg) {
            (SessionState::Unregistered, ClientMessage::Register { name, .. }) => {
                self.state = SessionState::Registered { name };
                Ok(())
            }
            (SessionState::Registered { .. }, ClientMessage::Queue { .. }) => {
                self.state = SessionState::Queued;
                Ok(())
            }
            _ => Err(Error::InvalidStateTransition)
        }
    }
}
```

### Pattern 4: Command Collection with Timeout

**What:** Wait for agent responses with strict timeout, insert NOOP if agent is slow
**When to use:** Real-time systems with hard deadlines (game servers, trading systems)
**Example:**
```rust
// Source: https://tokio.rs/tokio/tutorial/channels + timeout docs
use tokio::time::{timeout, Duration};

async fn collect_commands_with_timeout(
    rx: &mut Receiver<(AgentId, Command)>,
    timeout_ms: u64
) -> HashMap<AgentId, Command> {
    let mut commands = HashMap::new();
    let deadline = Duration::from_millis(timeout_ms);

    match timeout(deadline, rx.recv()).await {
        Ok(Some((agent_id, cmd))) => { commands.insert(agent_id, cmd); }
        Ok(None) => { /* channel closed */ }
        Err(_) => { /* timeout - insert NOOP for agent */ }
    }

    commands
}
```

### Pattern 5: Split Socket for Concurrent Read/Write

**What:** Use `.split()` to separate WebSocket into sender/receiver, spawn independent tasks
**When to use:** Always, for WebSocket connections that need to read and write simultaneously
**Example:**
```rust
// Source: https://github.com/tokio-rs/axum/blob/main/examples/websockets/src/main.rs
async fn handle_socket(socket: WebSocket) {
    let (mut sender, mut receiver) = socket.split();

    // Spawn send task
    let send_task = tokio::spawn(async move {
        while let Some(msg) = state_updates_rx.recv().await {
            if sender.send(msg).await.is_err() { break; }
        }
    });

    // Spawn receive task
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            process_message(msg).await;
        }
    });

    // Coordinate with select
    tokio::select! {
        _ = send_task => { recv_task.abort(); }
        _ = recv_task => { send_task.abort(); }
    }
}
```

### Pattern 6: Subprocess Management for Local Agents

**What:** Use `std::process::Command` to spawn local agent binaries, capture stdin/stdout
**When to use:** Local testing, CLI match runner, development workflow
**Example:**
```rust
// Source: https://doc.rust-lang.org/std/process/struct.Command.html
use std::process::{Command, Stdio};

fn spawn_local_agent(agent_binary: &str) -> Result<Child, Error> {
    Command::new(agent_binary)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())  // Log to console
        .spawn()
}

// Communicate via pipes (alternative to WebSocket for local-only)
async fn send_to_agent(child: &mut Child, msg: &str) -> Result<(), Error> {
    let stdin = child.stdin.as_mut().unwrap();
    stdin.write_all(msg.as_bytes()).await?;
    stdin.write_all(b"\n").await?;
    Ok(())
}
```

### Anti-Patterns to Avoid

- **Mixing async into simulation**: Never add async/await to simulation systems. Breaks determinism and Phase 1 guarantees.
- **Unbounded channels**: Always use bounded channels (e.g., `mpsc::channel(100)`) to prevent memory exhaustion from slow consumers.
- **Blocking in async**: Never call `sim.tick()` directly in async handler. Use `tokio::task::spawn_blocking` or run simulation in dedicated thread.
- **Global mutable state**: Use channels/message passing instead of Arc<Mutex<T>> for agent-to-orchestrator communication. Easier to reason about, better async performance.
- **Ignoring backpressure**: If broadcast channel is full, agent consumer is too slow. Drop connection or buffer with limits, don't block tick loop.

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| JSON validation | Manual field checks | `jsonschema` crate | Handles nested objects, arrays, format validation, size limits. Edge cases: optional fields, union types, recursive schemas. |
| Message framing | Custom length-prefix protocol | WebSocket built-in | WebSocket handles framing, compression, control frames (ping/pong). Custom protocols miss: backpressure, close handshake, compression negotiation. |
| Timeout orchestration | Manual future racing | `tokio::time::timeout` | Correctly cancels futures, handles cleanup, integrates with runtime. Manual racing: forget to cancel, resource leaks. |
| CLI parsing | String splitting | `clap` crate | Type-safe argument parsing, validation, help generation, subcommands. Edge cases: quotes, escaping, boolean flags, arrays. |
| Structured logging | `println!` debugging | `tracing` crate | Async-aware spans, structured fields, filtering, pluggable backends. `println!` doesn't correlate across async tasks. |
| Process spawning | Raw `fork()`/`exec()` | `std::process::Command` | Cross-platform, stdio piping, env handling, exit codes. Raw syscalls: platform-specific, unsafe, hard to test. |

**Key insight:** Rust async ecosystem is mature (2026). Use battle-tested crates instead of reinventing. Common failure mode: underestimating complexity of concurrent systems (deadlocks, resource leaks, cancellation).

## Common Pitfalls

### Pitfall 1: Blocking the Tick Loop

**What goes wrong:** Agent command collection blocks indefinitely, tick loop stalls, game freezes
**Why it happens:** Waiting for agent response without timeout, or using synchronous I/O in async context
**How to avoid:**
- Always use `tokio::time::timeout` when waiting for agent input
- Set timeout to < tick interval (e.g., 50ms timeout for 100ms ticks)
- Insert NOOP commands for agents that timeout
- Never call blocking functions (file I/O, sync channels) in tick loop

**Warning signs:**
- Tick intervals drift (not consistently 100ms)
- Server stops responding when one agent disconnects
- `cargo test` hangs on async tests

### Pitfall 2: WebSocket Deadlock on Shutdown

**What goes wrong:** Server hangs on graceful shutdown, connections don't close cleanly
**Why it happens:** Read half waits for message while write half tries to send close frame, but neither can proceed
**How to avoid:**
- Use `tokio::select!` to coordinate read/write tasks
- Abort peer task when one side exits (see Pattern 5)
- Use `tokio_util::sync::CancellationToken` for graceful shutdown signaling
- Set socket close timeout (e.g., 5 seconds) before force-close

**Warning signs:**
- `CTRL+C` doesn't stop server immediately
- Zombie WebSocket connections in logs
- Client sees connection close timeout

**Sources:**
- [Graceful Shutdown issues](https://users.rust-lang.org/t/how-do-i-shutdown-warp-websocket-server-gracefully/108503)
- [Axum graceful shutdown](https://github.com/tokio-rs/axum/issues/3003)
- [Cancellation patterns](https://www.slingacademy.com/article/cancellation-and-graceful-shutdown-in-rust-async-applications/)

### Pitfall 3: Agent State Desynchronization

**What goes wrong:** Agent thinks it's on tick 42, server is on tick 45, commands rejected as "late"
**Why it happens:** Network delays, agent timeout recovery, clock skew between agent and server
**How to avoid:**
- Include tick number in every observation message
- Accept commands for current tick AND next tick (1-tick buffer)
- Agent should resync on every observation (don't trust local clock)
- Log tick mismatches at WARN level for debugging

**Warning signs:**
- Agent logs "command rejected: wrong tick"
- Some agents work, others constantly timeout
- Works locally but fails over network

### Pitfall 4: Memory Leak from Event Accumulation

**What goes wrong:** EventLog grows unbounded, server OOMs after long matches
**Why it happens:** LOD0 events accumulate (UnitMoved, DamageDealt) without cleanup, each tick adds hundreds of events
**How to avoid:**
- For real-time agents, only send events since last observation (use `drain_since`)
- Clear old events after broadcasting (agents have consumed them)
- Consider sliding window (keep last N ticks) instead of full history
- Use LOD2 for agents (summary events only), LOD0 for replays

**Warning signs:**
- Server memory grows linearly with match duration
- Late-game performance degradation
- Serialization takes longer as match progresses

### Pitfall 5: Unbounded Channel Backpressure

**What goes wrong:** Slow agent doesn't read state updates, channel fills, server blocks or panics
**Why it happens:** Using unbounded broadcast channel, agent consumer is slower than producer
**How to avoid:**
- Use bounded broadcast channel with explicit capacity (e.g., `broadcast::channel(16)`)
- Handle `RecvError::Lagged` gracefully (agent missed updates, resync needed)
- Implement agent health check: if lagging > 3 ticks, disconnect
- Prefer dropping old messages (lossy) over blocking tick loop

**Warning signs:**
- Server tick loop occasionally stalls
- `RecvError::Lagged` in agent logs
- Memory usage spikes with slow agents

**Sources:**
- [Tokio channels guide](https://tokio.rs/tokio/tutorial/channels)
- [Backpressure handling](https://oneuptime.com/blog/post/2026-01-25-scalable-websocket-server-tokio-rust/view)

## Code Examples

Verified patterns from official sources:

### WebSocket Upgrade Handler (Axum)
```rust
// Source: https://docs.rs/axum/latest/axum/extract/ws/index.html
use axum::{
    extract::{ws::{WebSocket, WebSocketUpgrade}, State},
    response::Response,
    routing::get,
    Router,
};

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(app_state): State<AppState>,
) -> Response {
    ws.on_upgrade(|socket| handle_socket(socket, app_state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (sender, receiver) = socket.split();

    // Spawn tasks for concurrent read/write
    let send_task = tokio::spawn(send_loop(sender, state.clone()));
    let recv_task = tokio::spawn(recv_loop(receiver, state));

    // Coordinate shutdown
    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }
}
```

### Tick Loop with Command Collection
```rust
// Orchestrator pattern for game tick with agent timeouts
async fn tick_loop(
    mut sim: Simulation,
    agent_rx: mpsc::Receiver<AgentCommand>,
    state_tx: broadcast::Sender<GameState>,
) {
    let mut interval = tokio::time::interval(Duration::from_millis(100));

    loop {
        interval.tick().await;

        // Collect commands with timeout (50ms for 100ms tick)
        let commands = timeout(
            Duration::from_millis(50),
            collect_all_agent_commands(&mut agent_rx)
        ).await.unwrap_or_default(); // NOOP on timeout

        // Apply to simulation (synchronous)
        apply_commands(&mut sim, commands);
        sim.tick();

        // Broadcast state (async)
        let state = serialize_game_state(&sim);
        let _ = state_tx.send(state); // Ignore lagged receivers

        // Check win condition
        if sim.is_match_ended() {
            break;
        }
    }
}
```

### Internally Tagged Message Protocol
```rust
// Source: https://serde.rs/enum-representations.html
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMessage {
    Register {
        agent_name: String,
        version: String,
    },
    Queue {
        queue_type: String, // "casual", "ranked", "challenge"
    },
    Action {
        tick: u64,
        actions: Vec<UnitAction>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerMessage {
    Registered {
        agent_id: String,
    },
    Queued {
        position: usize,
    },
    MatchStart {
        match_id: String,
        team: u8,
        seed: u64,
    },
    Observe {
        tick: u64,
        state: GameState,
        events: Vec<GameEvent>,
    },
    Error {
        code: String,
        message: String,
    },
}
```

### JSON Schema Validation
```rust
// Source: https://docs.rs/jsonschema
use jsonschema::{Draft, JSONSchema};
use serde_json::json;

fn validate_agent_message(msg: &serde_json::Value) -> Result<(), String> {
    let schema = json!({
        "type": "object",
        "required": ["type"],
        "properties": {
            "type": {"type": "string", "enum": ["register", "queue", "action"]},
            "agent_name": {"type": "string", "maxLength": 64},
            "actions": {
                "type": "array",
                "maxItems": 100,  // Prevent DoS
                "items": {"type": "object"}
            }
        }
    });

    let compiled = JSONSchema::options()
        .with_draft(Draft::Draft7)
        .compile(&schema)
        .expect("Invalid schema");

    match compiled.validate(msg) {
        Ok(_) => Ok(()),
        Err(errors) => {
            let msg = errors.map(|e| e.to_string()).collect::<Vec<_>>().join(", ");
            Err(format!("Validation failed: {}", msg))
        }
    }
}
```

### Structured Logging Setup
```rust
// Source: https://tokio.rs/tokio/topics/tracing
use tracing::{info, warn, error, instrument};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

fn init_logging() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into())
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();
}

#[instrument(skip(socket))]
async fn handle_agent_connection(agent_id: String, socket: WebSocket) {
    info!("Agent connected");

    // Tracing automatically includes agent_id in all logs within this span
    match process_messages(socket).await {
        Ok(_) => info!("Agent disconnected gracefully"),
        Err(e) => error!("Agent connection error: {}", e),
    }
}
```

## State of the Art

| Old Approach | Current Approach (2026) | When Changed | Impact |
|--------------|-------------------------|--------------|--------|
| ws-rs library | axum native WebSocket | 2022-2023 | Axum integrated WebSocket support, simpler stack, better tokio integration |
| Manual JSON parsing | serde + jsonschema | Established 2020+ | Type safety, validation, less boilerplate |
| println! debugging | tracing + structured logs | 2021+ | Async-aware, queryable logs, production observability |
| async-std | tokio | 2023+ | Tokio ecosystem dominance, async-std development stalled |
| Actix actor model | Axum extractors + channels | 2023-2024 | Simpler mental model, less indirection, still excellent for complex state machines |
| Global state with Arc<Mutex> | Message passing (mpsc/broadcast) | Ongoing best practice | Fewer deadlocks, better async performance, clearer ownership |

**Deprecated/outdated:**
- **ws-rs**: Unmaintained, use tungstenite or axum instead
- **websocket-rs**: Outdated, lacks async support
- **async-std for new projects**: Use tokio for new projects (2026 consensus), better ecosystem
- **Manual WebSocket framing**: Use library support (axum, tungstenite)

## Open Questions

Things that couldn't be fully resolved:

1. **Local CLI agent communication method**
   - What we know: WebSocket works but adds overhead for local-only. Could use stdio pipes with JSON-lines protocol.
   - What's unclear: Best tradeoff between "same protocol as production" (WebSocket) vs. "simpler for local" (pipes)
   - Recommendation: Start with WebSocket (consistency), optimize to pipes later if needed

2. **Event filtering strategy for agents**
   - What we know: LOD2 (summary) is sufficient for most agents. Full replay needs LOD0.
   - What's unclear: Should agents receive ALL events (even enemy fog-of-war filtered) or only team events?
   - Recommendation: Send fog-of-war filtered events at LOD1 (deaths, captures). Agent already gets state via observations.

3. **Reconnection handling**
   - What we know: AGENT-07 requires disconnect detection (3 consecutive timeouts). No mention of reconnection.
   - What's unclear: Should agents be able to reconnect mid-match? Or is disconnect = forfeit?
   - Recommendation: Phase 2 scope is disconnect = forfeit. Reconnection is enhancement for later phase.

4. **Rate limiting necessity**
   - What we know: Best practices recommend rate limiting for production. Local-only in v1.
   - What's unclear: Is rate limiting in scope for Phase 2 (local-only) or defer to cloud phase?
   - Recommendation: Implement basic message size limits (AGENT-06), defer per-second rate limiting to cloud phase.

## Sources

### Primary (HIGH confidence)
- [Tokio Channels Tutorial](https://tokio.rs/tokio/tutorial/channels) - Channel types and usage
- [Tokio Timeout Documentation](https://docs.rs/tokio/latest/tokio/time/fn.timeout.html) - Timeout behavior
- [Serde Enum Representations](https://serde.rs/enum-representations.html) - Tagged enum patterns
- [Axum WebSocket Documentation](https://docs.rs/axum/latest/axum/extract/ws/index.html) - WebSocket handling
- [Axum WebSocket Example](https://github.com/tokio-rs/axum/blob/main/examples/websockets/src/main.rs) - Concurrent read/write
- [std::process::Command](https://doc.rust-lang.org/std/process/struct.Command.html) - Subprocess management
- [jsonschema crate](https://docs.rs/jsonschema) - JSON validation

### Secondary (MEDIUM confidence)
- [WebSocket Implementation in Rust | WebSocket.org](https://websocket.org/guides/languages/rust/) - Library comparison
- [Creating WebSocket Servers in Axum](https://www.ruststepbystep.com/creating-websocket-servers-in-axum-a-hands-on-rust-guide/) - Practical patterns
- [How to Build a Scalable WebSocket Server with Tokio](https://oneuptime.com/blog/post/2026-01-25-scalable-websocket-server-tokio-rust/view) - Backpressure handling
- [Rust Observability with Tracing](https://dasroot.net/posts/2026/01/rust-observability-opentelemetry-tokio/) - Structured logging
- [How to Create Structured JSON Logs with tracing](https://oneuptime.com/blog/post/2026-01-25-structured-json-logs-tracing-rust/view) - Logging setup
- [Unit Testing with Tokio](https://tokio.rs/tokio/topics/testing) - Async test patterns
- [Cancellation and Graceful Shutdown](https://www.slingacademy.com/article/cancellation-and-graceful-shutdown-in-rust-async-applications/) - Shutdown patterns

### Tertiary (LOW confidence)
- [Deterministic Simulation Testing](https://s2.dev/blog/dst) - DST patterns (not directly applicable but informative)
- [FOSDEM 2026 DST Talk](https://fosdem.org/2026/schedule/event/GNTZDT-rust-deterministic-simulation-testing/) - Future trends
- GitHub issues on graceful shutdown, WebSocket deadlocks (community discussions, not authoritative)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All libraries are mature, widely adopted, official documentation verified
- Architecture: HIGH - Patterns verified from official examples and production use cases
- Pitfalls: MEDIUM - Based on community discussions and issue trackers, some from experience reports
- Local CLI orchestration: MEDIUM - subprocess patterns well-established, but agent communication method has design choices

**Research date:** 2026-02-13
**Valid until:** 2026-04-13 (60 days - stable ecosystem, slow-moving best practices)

## Research Notes

**What was NOT found:**
- Specific "game server tick loop" examples (generic async patterns apply)
- Agent-specific timeout handling at exactly 50ms (tokio::time::timeout is general-purpose)
- Rust-specific fog-of-war filtering patterns (application logic, not library concern)

**Assumptions made:**
- Phase 1 simulation API (tick(), get_events(), get_match_state()) exists and is accessible
- Fog-of-war filtering is handled by Phase 1 (TeamVisibility grids exist per requirements)
- Local-only means no authentication, no cloud deployment, no horizontal scaling

**Key decisions supported by research:**
- Tokio over async-std: Industry standard in 2026, larger ecosystem
- Axum over actix-web: Simpler for WebSocket-focused server, better tokio integration
- Internally tagged enums: Cleaner JSON for human-readable protocols
- mpsc for commands, broadcast for state: Standard async channel patterns
- Bounded channels: Prevent memory exhaustion from backpressure
