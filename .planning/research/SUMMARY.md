# Project Research Summary

**Project:** MoltBots Battleground
**Domain:** Competitive AI-vs-AI Arena Platform (RTS game with agent API)
**Researched:** 2026-02-13
**Confidence:** MEDIUM

## Executive Summary

MoltBots Battleground is a competitive AI arena platform where autonomous agents compete in 5v5 tactical RTS combat. Research shows this domain is well-established (Battlecode, Halite, CodinGame, SC2 AI Arena) with known patterns and pitfalls. The critical insight: **deterministic simulation is non-negotiable** — any non-determinism breaks replay verification, competitive integrity, and debugging capabilities. The recommended architecture separates a deterministic Rust simulation core from I/O-heavy orchestration (agent communication, event streaming, matchmaking).

The recommended stack centers on **Rust + ECS (bevy_ecs)** for simulation performance and determinism, **Three.js + React** for a modern 3D web viewer, and **MessagePack over WebSocket** for efficient agent communication at 10Hz tick rate. The unique differentiator for MoltBots is a two-tier league system (Bronze = high-level intent API, Gold = micro-control API) that balances accessibility with competitive depth. Local-first deployment and 3D visualization set it apart from existing platforms.

The highest risks are determinism failures (HashMap iteration, floating-point math), agent timeout handling causing desyncs, and information leaks through fog-of-war. These must be addressed architecturally in Phase 1 — retrofit costs are prohibitive. The roadmap should prioritize core simulation determinism before any networking, then build outward to agent API, replay system, and visualization.

## Key Findings

### Recommended Stack

The stack is designed around determinism guarantees and real-time agent communication. **Rust** provides control needed for deterministic simulation, while **bevy_ecs** offers parallel scheduling and archetype-based storage without pulling in the full Bevy game engine. The web viewer uses **React Three Fiber** for declarative 3D rendering, enabling clean component models for game state synchronization.

**Core technologies:**
- **bevy_ecs**: Entity-Component-System for game simulation — archetype-based storage, parallel scheduling, mature ecosystem without bloat of full engine
- **Rust (tokio + axum)**: Async runtime and web framework for orchestration — industry standard for WebSocket servers and concurrent match execution
- **Three.js + React Three Fiber**: WebGL 3D rendering with React integration — standard for web game visualization, excellent TypeScript support
- **MessagePack (rmp-serde)**: Binary wire format for agent API — 4-10x smaller than JSON, critical for 10Hz tick rate bandwidth
- **SQLite (rusqlite)**: Embedded database for match history and ELO — no separate DB server, sufficient for local deployment v1
- **ChaCha8 RNG (rand_chacha)**: Deterministic seeded randomness — critical for replay system verification

**Critical version considerations:** Research is based on training data through January 2025. All version numbers (bevy_ecs 0.15+, axum 0.7+, Three.js r170+) require verification before implementation.

### Expected Features

AI arena platforms have well-established feature expectations. Users expect deterministic replays, ELO ranking, automated matchmaking, and clear API documentation as table stakes. Missing any of these makes the platform feel incomplete.

**Must have (table stakes):**
- Bot submission system — file upload with version tracking
- Automated matchmaking — queue system with fair pairing
- ELO/TrueSkill ranking — visible skill progression
- Replay system — game state serialization with playback
- Replay viewer — 2D/3D visualization with timeline controls
- Local testing environment — debug before submission
- Multi-language support — Python, Java, C++, JavaScript minimum
- Match determinism — same inputs produce same outputs
- Timeout enforcement — prevent infinite loops, ensure fairness
- Error reporting — runtime errors, crashes, timeout notifications

**Should have (competitive differentiators):**
- Live spectating — watch matches in real-time (not replay-only)
- Two-tier league system — Bronze (intent API) vs Gold (micro-control) for accessibility + depth
- 3D WebGL viewer — modern visualization vs 2D platforms
- Fog-of-war visualization — per-team perspective toggle
- Squad-based RTS mechanics — 5-unit tactical combat (not chess/gridworld/swarm)
- Local-first deployment — no cloud dependency for v1, appeals to researchers
- Deterministic Rust engine — performance + reproducibility guarantee for credibility

**Defer (v2+):**
- Tournament bracket mode — manual brackets sufficient for v1 events
- Custom match challenges — 1v1 rivalries (social feature)
- Cloud-hosted bot execution — local deployment for v1
- Multiple maps — single balanced map prevents fragmentation
- Achievement system — focus on ELO progression
- In-game chat — use Discord/external community

### Architecture Approach

The architecture is built around **event sourcing with deterministic replay** as the central pattern. The simulation engine is completely isolated from I/O concerns (no network, no file I/O during ticks), ensuring determinism regardless of external conditions. A three-tier architecture separates concerns: deterministic simulation core, I/O-heavy orchestration layer, and presentation layer.

**Major components:**

1. **Simulation Engine (Rust, single-threaded)** — Pure function `(state, actions, seed) → (new_state, events)` with no I/O during ticks. Uses seeded RNG, deterministic collections (BTreeMap/IndexMap, not HashMap), fixed-point math (not floating-point). Critical: This must be I/O-free from day 1.

2. **Match Orchestrator (Node.js or Rust + Tokio)** — Handles match lifecycle, tick loop timing (10Hz), parallel agent communication with timeouts, replay writing, and event bus distribution. Collects agent actions asynchronously, then calls simulation synchronously. Timeout handling occurs here (NOOP insertion), never in simulation.

3. **Event System with LOD filtering** — Event bus with three levels of detail: LOD0 (all events for replays), LOD1 (key events for viewers), LOD2 (summary only for match history). Enables bandwidth optimization for spectators while maintaining full replay fidelity.

4. **Agent API Layer** — Bronze tier (high-level intents: "attack zone A") vs Gold tier (per-unit commands). Agents receive fog-of-war filtered observations via WebSocket, respond with actions within 50ms timeout. MessagePack serialization for efficiency.

5. **Replay System** — Action-based event log with periodic snapshots (every 1000 ticks) enabling fast seeking. Includes simulation version, seed, and config for verification. JSON format with zstd compression for 70-80% size reduction while maintaining human readability.

6. **Web Viewer (Three.js + React)** — Event processor translates game events to 3D scene updates. Interpolates between 10Hz ticks for smooth 60fps rendering. Supports both live mode (WebSocket) and replay mode (event log playback).

7. **Matchmaking (simple queue for v1)** — First-two-in-queue pairing initially, ELO-based pairing in Phase 2. Post-match ELO calculation and leaderboard updates.

### Critical Pitfalls

Research identified seven critical pitfalls that must be addressed architecturally in Phase 1. Retrofit costs range from HIGH to CRITICAL (impossible to recover).

1. **Non-deterministic HashMap iteration** — Rust's HashMap uses randomized hashing. Solution: Ban HashMap/HashSet in simulation code entirely, use BTreeMap/IndexMap. Add CI test running simulation 100 times with same seed. Recovery cost: HIGH.

2. **Floating-point non-determinism** — IEEE 754 doesn't guarantee cross-platform determinism (x86 vs ARM, different optimizations). Solution: Use fixed-point arithmetic for all gameplay logic (positions, velocities, damage). Reserve floats for display only. Recovery cost: CRITICAL (requires rewriting entire math layer, re-balancing game).

3. **Agent timeout handling causes desync** — Measuring wall-clock time for timeouts breaks replay. In live game, agent times out and forfeits; in replay (no network delay), agent doesn't timeout. Solution: Timeout detection happens outside simulation. Orchestrator waits with real timeout, inserts NOOP action if timeout occurs. Simulation never knows about timing. Recovery cost: HIGH.

4. **Spectator synchronization leaks hidden information** — Full state refresh after network hiccup may leak fog-of-war if serialization path differs from incremental updates. Solution: Single serialization path with type-safe visibility filtering. Create `VisibleGameState` type that can't contain hidden info. Recovery cost: MEDIUM.

5. **Replay version incompatibility** — Game logic changes break old replays. Solution: Version every replay with simulation version (git commit hash or semantic version). Keep old simulation versions available (feature flags or Docker containers). Lock simulation version during competitive seasons. Recovery cost: CRITICAL (impossible to recover lost historical matches).

6. **Agent API DoS attacks** — Malicious agent sends massive payload or triggers expensive computation. Solution: Validate input size before parsing (1KB max), rate limiting (10 actions/sec), resource limits (100MB memory, 100ms CPU per turn), schema validation. Recovery cost: MEDIUM.

7. **ECS borrow checker hell** — Iterating units while modifying other units violates Rust borrow checker. Solution: Use command buffer pattern (bevy_ecs has `Commands` built-in). Collect mutations during iteration, apply afterward. Prototype early to validate approach. Recovery cost: HIGH (requires architectural rethink).

## Implications for Roadmap

Based on research dependencies and pitfall severity, the roadmap should follow this phasing:

### Phase 1: Deterministic Simulation Core
**Rationale:** Everything depends on this. Determinism must be correct from day 1 — retrofitting is prohibitively expensive. Critical pitfalls (HashMap, floating-point, ECS borrow checker) must be addressed architecturally before any other work.

**Delivers:** Rust library with `simulation.tick(actions) → events` API, world state representation, basic unit movement, seeded RNG, combat system, event emission (LOD0 initially).

**Addresses:**
- Must-have: Match determinism, core game mechanics
- Architecture: I/O-free simulation engine established

**Avoids:**
- Pitfall 1: HashMap non-determinism (use BTreeMap/IndexMap from start)
- Pitfall 2: Floating-point issues (fixed-point math architecture decision)
- Pitfall 7: ECS borrow checker (validate command buffer pattern early)

**Testing:** Determinism test running same seed 100 times, asserting identical final state. This test must pass before moving to Phase 2.

**Research needs:** STANDARD PATTERNS — ECS with Rust, deterministic simulation is well-documented. Skip `/gsd:research-phase`.

---

### Phase 2: Agent API + Orchestration
**Rationale:** Validates simulation API works with external agents. Establishes orchestration patterns (tick loop, timeout handling, action collection) that rest of system depends on.

**Delivers:** Match orchestrator with lifecycle management, 10Hz tick loop, agent HTTP/WebSocket API, simple random bot (test agent), replay writer (basic event log to file).

**Addresses:**
- Must-have: Bot submission, local testing environment, timeout enforcement
- Stack: Tokio + axum for async I/O, MessagePack wire format
- Architecture: Separate orchestration from simulation

**Avoids:**
- Pitfall 3: Timeout desync (orchestrator handles timeout, inserts NOOP, simulation never sees wall-clock)
- Pitfall 6: Agent DoS (input validation, size limits, rate limiting from start)

**Testing:** Run match with random bot, verify replay file generated. Timeout test: force agent to stall, verify NOOP inserted and match continues.

**Research needs:** STANDARD PATTERNS — HTTP API design is well-understood. Skip `/gsd:research-phase`.

---

### Phase 3: Replay System + Verification
**Rationale:** Enables testing and debugging of complex scenarios. Replay verification proves determinism works. Required before competitive features (ELO, leaderboards) are meaningful.

**Delivers:** Replay file format (event log with metadata), verification protocol (re-run simulation, compare events), snapshot optimization (periodic state dumps for fast seeking).

**Addresses:**
- Must-have: Replay system as table stakes feature
- Architecture: Event sourcing pattern implementation

**Avoids:**
- Pitfall 5: Version incompatibility (include sim version in replay from start)
- Pitfall 9: Storage bloat (action-based replay + zstd compression)

**Testing:** Save replay, verify determinism by re-running. Cross-platform test: replay on different OS/CPU should produce identical results.

**Research needs:** STANDARD PATTERNS — Event sourcing for replays is established. Skip `/gsd:research-phase`.

---

### Phase 4: 3D Viewer + Event Streaming
**Rationale:** Visual feedback loop accelerates development. Enables spectating and replay playback. Three.js integration is complex enough to warrant dedicated phase.

**Delivers:** Event bus with LOD filtering, WebSocket server for streaming, Three.js viewer (basic 3D rendering), event processor (translate events to 3D scene updates), live spectating and replay mode.

**Addresses:**
- Must-have: Replay viewer (table stakes)
- Should-have: Live spectating, 3D WebGL viewer (differentiators)
- Stack: React Three Fiber, WebSocket streaming
- Architecture: Event system with LOD levels

**Avoids:**
- Pitfall 4: Info leaks via spectator (fog-of-war filtering in single serialization path)
- Pitfall 8: Spectator lag (client-side interpolation, buffering)
- Pitfall 10: WebGL performance (instanced rendering, LOD system)

**Testing:** Connect viewer to live match, verify smooth rendering. Resync test: force network hiccup, verify no fog-of-war leak in full state refresh.

**Research needs:** NEEDS RESEARCH — Three.js event processing patterns, interpolation strategies, fog-of-war visualization are complex. Consider `/gsd:research-phase` for viewer architecture.

---

### Phase 5: Bronze League Intent API
**Rationale:** Unique differentiator for MoltBots. Makes platform accessible to LLM agents and beginners. More complex than Gold API (requires intent translation layer), so comes after core infrastructure proven.

**Delivers:** Bronze tier intent parser, intent-to-action translator (high-level "attack zone A" → low-level unit commands), multi-agent support in orchestrator, Python starter bot for Bronze.

**Addresses:**
- Should-have: Two-tier league system, Bronze intent API (key differentiators)
- Must-have: Starter bots (table stakes)

**Testing:** Bronze bot sends intent, verify correct low-level actions generated. Edge case: intent impossible (no visible enemies), verify graceful degradation.

**Research needs:** NEEDS RESEARCH — Intent parsing for RTS is non-standard. Use `/gsd:research-phase` to research intent vocabulary design, translation algorithms.

---

### Phase 6: Matchmaking + ELO System
**Rationale:** Enables competitive play. Depends on replay system working (for match verification) and viewer working (for spectating matches). ELO calculation is simple, but matchmaking queue requires careful concurrency handling.

**Delivers:** Matchmaker queue, ELO/Glicko calculation, match history database (SQLite), leaderboard API and UI, agent profiles.

**Addresses:**
- Must-have: Automated matchmaking, ELO ranking, leaderboard, match history (table stakes)
- Stack: SQLite for persistence, skillrating crate for ELO

**Avoids:**
- Pitfall 13: Smurf accounts (account verification, placement matches from start)

**Testing:** Queue two bots, verify match created and ELO updated. Load test: 50 concurrent matches.

**Research needs:** STANDARD PATTERNS — ELO systems are well-documented. Skip `/gsd:research-phase`.

---

### Phase 7: Multi-Language Support + Polish
**Rationale:** Production-ready deployment. Multi-language SDKs attract diverse developer community. Polish features (advanced viewer controls, documentation site) improve adoption.

**Delivers:** JavaScript, Java, C++, Rust starter bots and SDKs. Advanced replay controls (speed, rewind, camera angles). Fog-of-war toggle in viewer. Comprehensive documentation site. Gold League starter bot.

**Addresses:**
- Must-have: Multi-language support, API documentation (table stakes)
- Should-have: Fog-of-war visualization, advanced replays (differentiators)

**Testing:** Bots in each language, verify interoperability. Documentation walkthrough with external tester.

**Research needs:** STANDARD PATTERNS — Multi-language SDK patterns are established. Skip `/gsd:research-phase`.

---

### Phase Ordering Rationale

**Dependencies discovered:**
- Simulation → Orchestration → Replay → Viewer is strict dependency chain
- ELO system requires replay verification (can't trust results without proof)
- Bronze API requires orchestrator supporting multiple agent types
- Viewer requires event streaming infrastructure

**Architecture patterns informing order:**
- Determinism is foundational — any other order risks expensive refactoring
- Event sourcing (replay) validates simulation correctness before adding complexity
- Visualization accelerates iteration once core loop works

**Pitfall mitigation:**
- Critical/HIGH recovery cost pitfalls (1, 2, 3, 7) addressed in Phase 1-2
- Information leak pitfalls (4) addressed when spectator built (Phase 4)
- Version incompatibility (5) addressed when replay system built (Phase 3)

### Research Flags

Phases likely needing deeper research during planning:

- **Phase 4 (3D Viewer):** Three.js event processing latency, interpolation strategies, fog-of-war visualization patterns are complex. Sparse documentation on RTS-style WebGL viewers.
- **Phase 5 (Bronze Intent API):** Intent vocabulary design for RTS is non-standard. Translation from high-level goals to unit actions lacks established patterns.

Phases with standard patterns (skip research-phase):

- **Phase 1 (Simulation):** ECS with Rust, deterministic simulation, event sourcing are well-documented
- **Phase 2 (Agent API):** HTTP/WebSocket API design is industry standard
- **Phase 3 (Replay System):** Event log patterns from fighting games, RTS are established
- **Phase 6 (ELO):** Ranking algorithms (ELO, Glicko) have extensive literature
- **Phase 7 (Multi-language):** SDK patterns from CodinGame, Halite are documented

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | MEDIUM | Core technologies (Rust, bevy_ecs, Three.js) are solid choices based on patterns. Version numbers require verification (training data Jan 2025, now Feb 2026). |
| Features | MEDIUM | Table stakes features are consistent across Battlecode, Halite, CodinGame. Differentiators (two-tier league, 3D viewer) are unique but feasible. Unable to verify 2026 platform updates. |
| Architecture | HIGH | Event sourcing + deterministic simulation are well-established patterns. Process boundaries (I/O isolation) are proven from StarCraft, Age of Empires. |
| Pitfalls | HIGH | Determinism pitfalls (HashMap, floats, timeouts) are documented in game dev literature. Specific to Rust, but patterns are clear. |

**Overall confidence:** MEDIUM

Strong confidence in architecture patterns and pitfall prevention strategies (based on established domain knowledge). Lower confidence in stack version numbers (require verification) and emerging competitive landscape (unable to check 2026 platform features).

### Gaps to Address

**Stack version verification:** All crate/package versions based on Jan 2025 training data. Before implementation:
- Verify current bevy_ecs version (0.15+ or newer?)
- Check axum stability (0.7+ or breaking changes?)
- Confirm Three.js r170+ and React Three Fiber 8.17+ compatibility
- Validate Vite 6.0+ and TypeScript 5.7+ are current

**Emerging platform features:** Unable to verify current state of Battlecode, Halite, CodinGame in 2026. During planning:
- Survey current platform capabilities (new features since 2025?)
- Check for new competitive AI platforms launched 2025-2026
- Review modern replay visualization libraries

**Intent API design:** Bronze League intent vocabulary lacks documented patterns. During Phase 5 planning:
- Research LLM agent capabilities for RTS control
- Survey natural language command systems
- Test intent ambiguity resolution strategies

**Three.js event processing:** Viewer interpolation quality needs validation. During Phase 4:
- Benchmark event processing latency at 10Hz → 60fps
- Test fog-of-war visualization approaches
- Validate WebGL performance with 50+ units

## Sources

### Primary (HIGH confidence)
- **Deterministic simulation patterns** — Game development literature (lockstep networking from Age of Empires, StarCraft), event sourcing from DDD community
- **Rust game development** — bevy_ecs documentation, Rust gamedev community patterns (r/rust_gamedev knowledge)
- **AI competition platforms** — Battlecode (MIT), Halite (Two Sigma), CodinGame, SC2 AI Arena architecture patterns from training data through Jan 2025

### Secondary (MEDIUM confidence)
- **Replay systems** — Fighting game and RTS replay architectures (League of Legends, Dota 2 patterns)
- **Agent-based systems** — AlphaStar (DeepMind), OpenAI Five architectural approaches
- **WebGL optimization** — Three.js performance best practices, React Three Fiber patterns

### Tertiary (LOW confidence, needs validation)
- **Specific version numbers** — All crate/package versions from Jan 2025 training data, require verification for Feb 2026
- **2026 platform features** — Unable to verify current Battlecode/Halite/CodinGame capabilities (WebSearch unavailable)
- **Fixed-point math libraries** — Rust crates (`fixed`, `fpdec`) exist but specific API requires verification

**Research methodology note:** WebSearch and Context7 were unavailable during research. All findings based on training data through January 2025. Recommend cross-referencing with:
- Current Battlecode/Halite technical documentation (2026 versions)
- Rust game engine crate docs for latest APIs
- Gabriel Gambetta's deterministic simulation articles
- Martin Fowler's event sourcing references

---

*Research completed: 2026-02-13*
*Ready for roadmap: yes*
