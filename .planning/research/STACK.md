# Technology Stack

**Project:** MoltBots Battleground
**Researched:** 2026-02-13
**Confidence:** MEDIUM (based on training data through Jan 2025, requires version verification)

## Recommended Stack

### Rust Simulation Engine

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| **bevy_ecs** | 0.15+ | Entity-Component-System | Best-in-class Rust ECS: archetype-based storage, parallel scheduling, mature ecosystem. Designed for game simulation. Use without full Bevy engine. |
| **serde** | 1.0+ | Serialization framework | De-facto standard for Rust serialization. Critical for deterministic replay and state snapshots. |
| **serde_json** | 1.0+ | JSON serialization | Human-readable format for debugging and replay files. Slower than binary but essential for dev. |
| **rmp-serde** | 1.3+ | MessagePack serialization | Binary format for real-time API (4-10x smaller than JSON). Use for tick data to agents. |
| **pathfinding** | 4.12+ | A* and pathfinding algorithms | Pure Rust, no dependencies. Grid-based A*, flow fields for multi-unit pathfinding. |
| **rand** + **rand_chacha** | 0.8+ | Deterministic RNG | ChaCha8 for seeded deterministic randomness. Critical for replay system. |
| **tokio** | 1.40+ | Async runtime | Industry standard async runtime. Powers WebSocket server and concurrent match execution. |
| **axum** | 0.7+ | Web framework | Modern, type-safe web framework built on tokio. Simpler than actix, better DX than warp. |
| **tokio-tungstenite** | 0.24+ | WebSocket server | WebSocket implementation on tokio. For agent API and viewer event streaming. |
| **tracing** + **tracing-subscriber** | 0.1+ | Structured logging | Best-in-class Rust logging. Spans for tick timing, debug determinism issues. |
| **thiserror** | 1.0+ | Error handling | Ergonomic error types. Clean error propagation in simulation and API layers. |

### Web Viewer (3D + UI)

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| **Three.js** | r170+ | WebGL 3D rendering | Industry standard for WebGL. Mature, performant, excellent docs. |
| **React** | 18.3+ | UI framework | De-facto standard for web UI. Excellent TypeScript support, mature ecosystem. |
| **@react-three/fiber** | 8.17+ | React renderer for Three.js | Declarative Three.js in React. Clean component model, better than imperative Three.js for UI state. |
| **@react-three/drei** | 9.114+ | Three.js helpers | Batteries-included helpers (cameras, controls, loaders). Reduces boilerplate. |
| **Zustand** | 4.5+ | Client state management | Lightweight, TypeScript-first state management. Simpler than Redux, sufficient for viewer state. |
| **TypeScript** | 5.7+ | Type system | Type safety for game state synchronization. Catch viewer/engine state mismatches at compile time. |
| **Vite** | 6.0+ | Build tool | Fast dev server, excellent HMR. Standard for modern React projects. |
| **tailwindcss** | 3.4+ | CSS framework | Utility-first CSS. Rapid UI development for spectator controls and overlays. |

### Real-Time Networking

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| **WebSocket (WS protocol)** | RFC 6455 | Agent API transport | Bi-directional, low-latency. Agents receive tick data and send commands in same connection. |
| **MessagePack** | spec | Wire format for agents | Binary, schema-less, 4-10x smaller than JSON. Fast serialization in Rust (rmp-serde) and JS (msgpack5). |
| **Server-Sent Events (SSE)** | HTML5 | Viewer event streaming | One-way server→client. Simpler than WebSocket for spectators (no commands back). Falls back gracefully. |

### Match Orchestration

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| **SQLite** | 3.47+ | Match history and ELO | Embedded database. No separate DB server for local deployment. Sufficient for single-node v1. |
| **rusqlite** | 0.32+ | SQLite bindings | Safe Rust bindings. Integrates with serde for storing match metadata. |
| **skillrating** | 0.3+ | ELO/Glicko calculation | Pure Rust rating algorithms. Supports ELO, Glicko-2, TrueSkill variants. |

### Replay System

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| **JSON (zstd compressed)** | - | Replay file format | JSON for human readability + zstd for 70-80% compression. Enables replay editing and debugging. |
| **zstd** | 0.13+ | Replay compression | Fastest compression with good ratio. Streaming compression for live replay recording. |

### Development Tools

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| **cargo-watch** | 8.5+ | Auto-rebuild | Watch mode for Rust. Faster dev loop. |
| **cargo-nextest** | 0.9+ | Test runner | Faster test execution (parallel by default). Better output formatting. |
| **insta** | 1.40+ | Snapshot testing | Snapshot testing for game state. Verify determinism by snapshotting tick outputs. |
| **criterion** | 0.5+ | Benchmarking | Statistical benchmarking. Measure tick performance, pathfinding cost. |
| **Playwright** | 1.48+ | E2E testing | Browser automation for viewer testing. Verify WebGL rendering, UI interactions. |

## Alternatives Considered

| Category | Recommended | Alternative | Why Not |
|----------|-------------|-------------|---------|
| **ECS** | bevy_ecs | hecs | Hecs is lighter but lacks parallel scheduling. Bevy's scheduler is critical for complex simulation. |
| **ECS** | bevy_ecs | specs | Specs is mature but maintenance mode. Bevy has better ergonomics and active development. |
| **ECS** | bevy_ecs | Full Bevy engine | Full Bevy includes rendering, windowing we don't need. Using just bevy_ecs keeps binary size small. |
| **Web framework** | axum | actix-web | Actix is faster but more complex API. Axum's simplicity and type safety wins for this use case. |
| **Web framework** | axum | warp | Warp's macro-heavy API is harder to debug. Axum has better error messages. |
| **Wire format** | MessagePack | JSON | JSON is 4-10x larger. At 10Hz tick rate, bandwidth matters for agent API. |
| **Wire format** | MessagePack | FlatBuffers | FlatBuffers requires schema compilation. MessagePack is schema-less, faster iteration. |
| **Wire format** | MessagePack | Protocol Buffers | Protobuf requires .proto files. MessagePack is simpler, sufficient performance for 10Hz. |
| **UI framework** | React | Svelte | Svelte has smaller bundle but React has better Three.js integration (@react-three/fiber). |
| **UI framework** | React | Vue | Vue is fine but React dominates WebGL gamedev ecosystem. More examples, better tooling. |
| **State management** | Zustand | Redux Toolkit | Redux is overkill for viewer. Zustand is sufficient and much simpler. |
| **State management** | Zustand | Jotai | Jotai is atomic, harder to model nested game state. Zustand's single store is clearer. |
| **Database** | SQLite | PostgreSQL | Postgres requires separate server. SQLite is embedded, perfect for local deployment v1. |
| **Database** | SQLite | In-memory only | Need persistence for match history, leaderboards. SQLite provides this with minimal setup. |
| **Replay format** | JSON (zstd) | Raw MessagePack | MessagePack isn't human-readable. Debugging replays requires readability. |
| **Replay format** | JSON (zstd) | Uncompressed JSON | Replay files would be massive (10Hz × 60s × state size). Compression is essential. |
| **Compression** | zstd | gzip | Zstd is faster with similar compression. Better for real-time replay recording. |
| **Pathfinding** | pathfinding crate | Custom A* | Don't reinvent the wheel. pathfinding crate is battle-tested and includes flow fields. |

## Installation

### Rust Dependencies (Cargo.toml)

```toml
[dependencies]
# Core simulation
bevy_ecs = "0.15"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
rmp-serde = "1.3"
pathfinding = "4.12"
rand = "0.8"
rand_chacha = "0.8"

# Networking and async
tokio = { version = "1.40", features = ["full"] }
axum = { version = "0.7", features = ["ws"] }
tokio-tungstenite = "0.24"

# Database and storage
rusqlite = { version = "0.32", features = ["bundled"] }
zstd = "0.13"

# Game logic
skillrating = "0.3"

# Utilities
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
thiserror = "1.0"

[dev-dependencies]
cargo-watch = "8.5"
cargo-nextest = "0.9"
insta = "1.40"
criterion = "0.5"
```

### Web Viewer Dependencies (package.json)

```json
{
  "dependencies": {
    "react": "^18.3.0",
    "react-dom": "^18.3.0",
    "three": "^0.170.0",
    "@react-three/fiber": "^8.17.0",
    "@react-three/drei": "^9.114.0",
    "zustand": "^4.5.0",
    "msgpack5": "^6.0.0",
    "tailwindcss": "^3.4.0"
  },
  "devDependencies": {
    "typescript": "^5.7.0",
    "vite": "^6.0.0",
    "@playwright/test": "^1.48.0",
    "@types/react": "^18.3.0",
    "@types/react-dom": "^18.3.0",
    "@types/three": "^0.170.0"
  }
}
```

## Architecture Integration

### Agent API Flow
```
Agent → WebSocket → axum server → bevy_ecs simulation
         ↑ MessagePack ↑
         Tick data (10Hz)
```

### Viewer Flow
```
Viewer → SSE → axum server → bevy_ecs simulation
         ↑ JSON (for debugging) or MessagePack (for production)
         State snapshots + events
```

### Replay Flow
```
bevy_ecs → serde_json → zstd → .replay file
                              ↓
                         SQLite (metadata)
```

## Anti-Recommendations

**What NOT to add:**

| Anti-Pattern | Why Avoid |
|--------------|-----------|
| **Full Bevy engine** | Includes windowing, rendering, input systems you don't need. Bloats binary size. Use bevy_ecs only. |
| **GraphQL for agent API** | Overkill for simple command/response. WebSocket + MessagePack is simpler and faster. |
| **Microservices** | V1 is local deployment. Single binary is simpler. Microservices add deployment complexity for no gain. |
| **Kubernetes/Docker** | V1 doesn't need container orchestration. Native binary is sufficient for local deployment. |
| **Real-time database sync** | Don't sync every tick to DB. Write match results at end only. Reduces I/O overhead. |
| **WebAssembly for simulation** | Rust simulation should run natively. WASM adds overhead and debugging complexity. |
| **React Three Fiber for everything** | Use R3F for 3D scene, but keep UI (controls, overlays) as regular React + Tailwind. Mixing 3D and 2D UI in R3F is awkward. |

## Version Verification Needed

**CONFIDENCE ALERT:** These versions are based on training data through January 2025. Verify current versions before implementation:

- [ ] Bevy ECS (check for 0.15+ or newer)
- [ ] Axum (check for 0.7+ or newer)
- [ ] Three.js (check for r170+ or newer)
- [ ] React Three Fiber (check for 8.17+ or newer)
- [ ] Vite (check for 6.0+ or newer)
- [ ] TypeScript (check for 5.7+ or newer)

**Verification commands:**
```bash
# Rust crates
cargo search bevy_ecs
cargo search axum

# NPM packages
npm view three version
npm view @react-three/fiber version
npm view vite version
```

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Rust core libraries | HIGH | bevy_ecs, serde, tokio are stable and mature. Unlikely to change significantly. |
| Rust async/web | HIGH | axum + tokio-tungstenite is current best practice for Rust web services. |
| Three.js ecosystem | HIGH | React Three Fiber is standard for React + Three.js integration. |
| MessagePack choice | MEDIUM | Good choice but FlatBuffers worth reconsidering if schemas stabilize. |
| Version numbers | LOW | Based on Jan 2025 training data. Verify versions in Feb 2026. |

## Sources

**Training data through January 2025.** Unable to verify with web search or Context7. Recommendations based on:
- Rust ecosystem patterns for game simulation
- WebGL/Three.js best practices
- Real-time networking patterns for game APIs
- Industry-standard choices for each category

**Action required:** Verify all version numbers and check for newer alternatives before implementation.
