# Domain Pitfalls: Deterministic AI Game Server

**Domain:** Competitive AI-vs-AI arena with deterministic simulation, replay system, and real-time spectating
**Project:** MoltBots Battleground
**Researched:** 2026-02-13
**Confidence:** HIGH (based on well-documented patterns from Battlecode, Halite, and StarCraft II AI platforms)

## Executive Summary

Deterministic game servers for AI competitions face unique challenges that aren't present in traditional multiplayer games. The core difficulty is maintaining **perfect determinism** across platforms, versions, and replay playback while handling **untrusted external agents** that may be slow, malicious, or buggy. The three critical failure modes are:

1. **Desync Hell**: Subtle non-determinism (HashMap iteration, floating-point, timing) causes replays to diverge from live games, invalidating the entire competitive system
2. **Agent Blocking**: Slow or malicious agents freeze the game loop, creating poor spectator experience and unfair competitive conditions
3. **Information Leaks**: Poorly designed APIs or spectator systems leak hidden information through timing, allowing agents to cheat fog-of-war

These pitfalls are **preventable** but require discipline from Phase 1. Retrofitting determinism is extremely costly.

---

## Critical Pitfalls

Mistakes that cause rewrites, invalidate competitions, or break core competitive integrity.

### Pitfall 1: Non-Deterministic HashMap Iteration

**What goes wrong:**
Rust's `HashMap` and `HashSet` use randomized hashing (SipHash with random seed) for DoS protection. Iterating over HashMap keys/values produces different orders across runs, breaking determinism.

```rust
// BROKEN: iteration order is random
let mut units = HashMap::new();
for (id, unit) in units.iter() {
    unit.update(); // Different order each run!
}
```

**Why it happens:**
Developers default to `HashMap` without realizing Rust's security-focused randomization. The game runs fine in testing but replays desync mysteriously.

**Consequences:**
- Replays diverge from live games after first HashMap iteration
- Desync detection fires constantly
- Entire replay system is invalidated
- Competitive integrity destroyed (can't verify matches)

**Prevention:**
1. **Ban `HashMap`/`HashSet` entirely in simulation code** (use linter rule)
2. Use `BTreeMap`/`BTreeSet` for ordered iteration
3. Or use `IndexMap` (preserves insertion order, faster than BTree)
4. Never iterate over HashMap in deterministic code path
5. Add determinism test: run simulation 100 times with same seed, assert exact same final state

**Detection:**
- Replay desync occurs within first few ticks
- Desync is consistent (same seed always desyncs at same tick)
- Diff shows different unit processing order

**Phase mapping:** Phase 1 (Core Simulation) - Must establish this rule before any game logic
**Recovery cost:** HIGH - Requires auditing every collection usage, refactoring game state structures

---

### Pitfall 2: Floating-Point Non-Determinism

**What goes wrong:**
Floating-point operations are **not** guaranteed deterministic across platforms/compilers/CPU features. x86 vs ARM, different SIMD optimizations, FMA (fused multiply-add) can produce different results.

```rust
// DANGEROUS: may differ across platforms
let distance = ((dx * dx + dy * dy) as f32).sqrt();
if distance < 10.0 {
    // Branching on float comparison - desync risk!
}
```

**Why it happens:**
Developers assume IEEE 754 guarantees determinism (it doesn't - implementation is platform-specific). Rust's optimizer can reorder/fuse operations differently.

**Consequences:**
- Works perfectly on developer's machine (x86 Mac)
- Desyncs on production server (ARM Linux)
- Can't reproduce competitive matches locally
- Community loses trust ("the game is rigged against my platform")

**Prevention:**
1. **Use fixed-point arithmetic for all gameplay logic**
   - Position, velocity, damage, health: all integers scaled by 1000
   - Example: `10.5` meters = `10500` in fixed-point (millimeters)
2. Reserve floats for **display only** (never simulation)
3. If floats unavoidable: compile with `-C target-cpu=generic` (no platform-specific optimizations)
4. Test cross-platform: run same replay on x86 Mac, ARM Linux, Windows x64
5. Use determinism test suite with known edge cases (sqrt, trig, division)

**Detection:**
- Desync only occurs on some platforms
- Desync point varies (floating point error accumulates over time)
- Math-heavy operations (pathfinding, physics) involved

**Phase mapping:** Phase 1 (Core Simulation) - Architecture decision, can't retrofit
**Recovery cost:** CRITICAL - Requires rewriting entire math layer, re-balancing game

---

### Pitfall 3: Agent Timeout Handling Creates Desync

**What goes wrong:**
Agent API sets timeout (e.g., 100ms per turn). Slow agent hits timeout. Server **measures wall-clock time** to enforce timeout. Wall-clock isn't deterministic - depends on system load.

```rust
// BROKEN: wall-clock time is non-deterministic
let start = Instant::now();
let action = agent.get_action();
if start.elapsed() > Duration::from_millis(100) {
    // DESYNC: this may trigger in live game but not replay
    return Action::Forfeit;
}
```

**Why it happens:**
Natural instinct is to measure real time for timeouts. But replay playback runs at different speeds (no network delay, no actual agents), so timeouts don't trigger identically.

**Consequences:**
- Live game: agent times out, forfeits turn
- Replay: no network delay, agent doesn't timeout, takes action
- Replay diverges immediately
- Agent developers can't debug their bots (replay doesn't match what happened)

**Prevention:**
1. **Never use wall-clock time in simulation logic**
2. Timeout detection happens **outside** simulation:
   - Server waits for agent response (with real timeout)
   - If timeout: insert `Action::NoOp` into action queue
   - Simulation only sees the action/noop, never knows about timeout
3. Replay stores the actions, not the timing
4. Architecture: separate "agent manager" (non-deterministic) from "simulation" (deterministic)

**Detection:**
- Desync when slow agents involved
- Replay runs faster/slower than live game
- Desync point correlates with agent response time

**Phase mapping:** Phase 1 (Agent API Design) - Core architecture decision
**Recovery cost:** HIGH - Requires refactoring agent integration layer

---

### Pitfall 4: Spectator Synchronization Leaks Hidden Information

**What goes wrong:**
Real-time spectator receives updates via WebSocket. To reduce bandwidth, server sends delta updates. If spectator falls behind and needs full state refresh, the refresh includes **more information than incremental updates** (e.g., enemy positions visible due to serialization bug).

```rust
// BROKEN: full state includes fog-of-war leak
fn send_full_state(spectator: &Spectator, game: &GameState) {
    // Oops! Sending ALL units, not just visible ones
    spectator.send(serialize_all_units(&game.units));
}
```

**Why it happens:**
Code paths diverge: incremental updates carefully filter fog-of-war, but full state refresh forgets to apply vision rules. Testing focuses on happy path (no network issues), doesn't catch resync logic.

**Consequences:**
- Spectators can see enemy positions that should be hidden
- Clever spectators/agents can deliberately trigger resync to gain information
- Competitive integrity destroyed
- Can be exploited with spectator bot feeding info back to AI agent

**Prevention:**
1. **Single serialization path for spectator data** (never duplicate logic)
2. Always apply fog-of-war filter at serialization layer, not call site
3. Create `VisibleGameState` type that can't contain hidden info (type safety)
4. Test resync path explicitly: force spectator behind, verify no leaks
5. Log all spectator data in testing, diff against expected visibility

**Detection:**
- Spectator data contains units outside visible range
- Network hiccup triggers different data than normal
- Serialized size is suspiciously large during resync

**Phase mapping:** Phase 3 (Spectator System) - Must be in initial design
**Recovery cost:** MEDIUM - Refactor serialization layer, audit all spectator code paths

---

### Pitfall 5: Replay Version Incompatibility

**What goes wrong:**
Game logic changes between versions (balance patch, bug fix). Old replays can't be played back because simulation code changed.

```rust
// v1.0: unit speed is 5
unit.speed = 5;

// v1.1: balance patch, unit speed is 6
unit.speed = 6;  // Old replays now desync!
```

**Why it happens:**
Team doesn't version simulation logic. "We'll just keep backwards compatibility" doesn't scale. Small changes accumulate, old replays break.

**Consequences:**
- Historical replays become unplayable
- Can't verify old tournament matches
- Community loses trust (accusations of tampering)
- Legal issues if replays are used for dispute resolution

**Prevention:**
1. **Version every replay with simulation version**
   ```rust
   struct Replay {
       sim_version: (u16, u16, u16),  // e.g., (1, 2, 0)
       seed: u64,
       actions: Vec<Action>,
   }
   ```
2. **Embed simulation code version in replay**
   - Option A: Store git commit hash of simulation code
   - Option B: Replay includes full simulation WASM blob (expensive but guaranteed playback)
3. **Keep old simulation versions available**
   - Use feature flags to select sim version at runtime
   - Or containerize old versions (Docker tags per version)
4. **Immutable simulation for competitive seasons**
   - Lock simulation version for tournament
   - New features only in next season
5. **Test old replays in CI** - Regression test suite plays back historical replays

**Detection:**
- Old replay desyncs immediately
- Desync occurs in newly changed logic
- Community reports "replays stopped working after update"

**Phase mapping:** Phase 2 (Replay System) - Must be in initial design
**Recovery cost:** CRITICAL - Impossible to recover lost historical matches

---

### Pitfall 6: Agent API Allows Denial of Service

**What goes wrong:**
Agent API accepts arbitrary input from untrusted agents. Malicious agent sends massive payload, allocates memory bomb, or triggers expensive computation, crashing server.

```rust
// BROKEN: no validation
fn handle_agent_action(action: AgentAction) {
    // Agent sends 1GB JSON payload
    let parsed: Action = serde_json::from_str(&action)?;
    game.apply_action(parsed);
}
```

**Why it happens:**
Trust in competitive players - "they want to win, not crash server". But bug in agent code, or malicious actor, can trigger pathological cases.

**Consequences:**
- Server crashes mid-tournament
- Malicious agent can cause other matches to fail
- Unfair advantage (crash when losing)

**Prevention:**
1. **Validate input size before parsing**
   - Max 1KB per action (should be <100 bytes typically)
   - Reject before allocating memory
2. **Rate limit per agent**
   - Max 10 actions per second (game is 10Hz)
   - Excess actions = forfeit
3. **Schema validation**
   - Action enum with known variants
   - Reject unknown fields
4. **Resource limits per agent process**
   - Memory cap (100MB)
   - CPU time cap (100ms per turn)
   - Enforce via cgroups or OS-level limits
5. **Isolate agent connections**
   - One agent crashing doesn't affect others
   - Separate thread pool or process per agent

**Detection:**
- Server memory/CPU spikes during agent input
- Server crashes with OOM or timeout
- Specific agent always involved

**Phase mapping:** Phase 1 (Agent API Design) - Security must be initial design
**Recovery cost:** MEDIUM - Add validation layer, but requires security audit

---

### Pitfall 7: ECS Borrow Checker Hell with Mutable Game State

**What goes wrong:**
Using ECS pattern in Rust (e.g., `bevy_ecs`, `hecs`, `specs`). System needs to query units and modify other units based on queries. Borrow checker forbids mutable iteration while holding references.

```rust
// BROKEN: can't have mutable ref while iterating
for unit in query.iter() {
    if unit.can_attack(target) {
        // ERROR: can't mutably borrow game_state.units
        // while query.iter() has immutable borrow
        game_state.units.get_mut(target).take_damage(10);
    }
}
```

**Why it happens:**
Rust's borrow checker prevents many game patterns (unit affecting other units). Fighting the borrow checker leads to `RefCell`, `Arc<Mutex>`, or giving up on ECS.

**Consequences:**
- Development velocity tanks
- Code becomes unreadable (`unwrap()` chains, `RefCell` everywhere)
- Runtime panics from `RefCell` borrow violations
- Team abandons ECS, rewrites with unsafe or different pattern

**Prevention:**
1. **Use ECS with "command buffer" pattern**
   ```rust
   let mut commands = CommandBuffer::new();
   for unit in query.iter() {
       if unit.can_attack(target) {
           commands.damage(target, 10);  // Deferred
       }
   }
   commands.apply(&mut game_state);  // Execute after iteration
   ```
2. **Choose ECS that supports this pattern**
   - `bevy_ecs` has `Commands` built-in
   - `hecs` requires manual command buffer
3. **Or avoid ECS for small game**
   - Simple struct-based design may be clearer
   - ECS overhead not worth it for <1000 entities
4. **Use generational arena for entity IDs**
   - `slotmap` crate: safe handles, no borrow checker issues
5. **Test design with borrow checker early** (Phase 1 proof-of-concept)

**Detection:**
- Borrow checker errors in game logic
- Excessive `RefCell`/`Rc`/`Arc` in codebase
- Runtime panics from "already borrowed"

**Phase mapping:** Phase 1 (Core Simulation) - Architecture decision
**Recovery cost:** HIGH - Requires architectural rethink

---

## Moderate Pitfalls

Mistakes that cause delays, technical debt, or require significant refactoring.

### Pitfall 8: Spectator Lag Creates Poor UX

**What goes wrong:**
Real-time spectator connects via WebSocket. Server sends game state every tick (10Hz). Network latency varies, spectator falls behind by 500ms, game looks choppy.

**Prevention:**
- **Client-side interpolation**: spectator renders between received states
- **Buffer 3-5 ticks**: trade latency for smoothness
- **Adaptive quality**: reduce update rate or detail for slow connections
- **Heartbeat detection**: detect dead connections, clean up resources

**Phase mapping:** Phase 3 (Spectator System) - Polish/optimization
**Recovery cost:** LOW - UX improvement, not core functionality

---

### Pitfall 9: Replay Storage Bloat

**What goes wrong:**
Replay stores full game state every tick. 10Hz × 60 seconds × 5KB per state = 3MB per minute. 1000 replays = 3GB.

**Prevention:**
- **Action-based replay**: store seed + actions, regenerate state (100x smaller)
- **Compression**: zstd on action stream (another 5-10x)
- **Separate full-state snapshots**: every 10 seconds for seeking
- **Expiration policy**: delete old unranked replays after 30 days

**Phase mapping:** Phase 2 (Replay System) - Optimize after MVP
**Recovery cost:** LOW - Storage is cheap, but bandwidth costs add up

---

### Pitfall 10: WebGL Performance with Many Units

**What goes wrong:**
5v5 game has 50 units, 30 FPS × 50 draw calls = 1500 draw calls per second. Older GPUs struggle, game looks choppy in browser.

**Prevention:**
- **Instanced rendering**: batch identical units into single draw call
- **LOD system**: distant units use simpler models
- **Frustum culling**: don't render off-screen units
- **Occlusion culling**: don't render units behind terrain
- **Target 60 FPS on 5-year-old laptop** (baseline hardware)

**Phase mapping:** Phase 4 (3D Viewer) - Optimization after basic rendering works
**Recovery cost:** LOW - Rendering optimization, doesn't affect simulation

---

### Pitfall 11: Fog of War Implementation Complexity

**What goes wrong:**
Fog of war requires computing vision for each unit, handling visibility transitions, and ensuring spectator API doesn't leak. Edge cases: vision through walls, elevation, unit death while visible.

**Prevention:**
- **Visibility system separate from game logic**
  - Calculate visibility map per tick
  - Game logic queries visibility map
- **Test visibility edge cases**
  - Unit becomes visible mid-move
  - Unit destroyed while visible vs invisible
  - Vision through corners/walls
- **Use integer grid for visibility** (not raycasting - too slow, non-deterministic)
- **Cache visibility maps** (recompute only when units move)

**Phase mapping:** Phase 1 (Core Simulation) - Fog of war is core mechanic
**Recovery cost:** MEDIUM - Refactor game logic to separate visibility concerns

---

### Pitfall 12: Race Conditions in Concurrent Agent Communication

**What goes wrong:**
Server handles multiple agent connections concurrently. Agent A and Agent B send actions simultaneously. Actions processed in non-deterministic order based on thread scheduling.

**Prevention:**
- **Deterministic action ordering**
  - Collect all actions for tick
  - Sort by player ID (or other deterministic key)
  - Process in deterministic order
- **Single-threaded simulation**
  - Concurrency only for I/O (agent connections)
  - Simulation runs on single thread
- **Channel-based communication**
  - Agents send actions to channel
  - Simulation drains channel in deterministic order

**Phase mapping:** Phase 1 (Agent API) - Architecture decision
**Recovery cost:** HIGH - Threading bugs are hard to debug

---

### Pitfall 13: Ranked Ladder Smurf Accounts

**What goes wrong:**
Players create multiple accounts, lose intentionally to drop rating, then dominate low-tier matches.

**Prevention:**
- **Require account verification** (email, rate limit creation)
- **Detect rating manipulation** (intentional losses pattern)
- **Placement matches** (new accounts start at median rating)
- **Rating decay** (inactive accounts lose rating over time)
- **Community moderation** tools (report abuse)

**Phase mapping:** Phase 5 (Ranked System) - Post-launch moderation
**Recovery cost:** LOW - Moderation tooling, not core system change

---

### Pitfall 14: Balance Patches Break Existing Strategies

**What goes wrong:**
Developer nerfs a unit because it's overpowered. Agents that relied on that unit suddenly lose all matches. Community backlash.

**Prevention:**
- **Announce balance changes in advance** (1 week notice)
- **Balance patches only between seasons** (not mid-competition)
- **Small incremental changes** (5% nerfs, not 50%)
- **Community feedback loop** (beta test balance changes)
- **Statistics dashboard** (win rates per unit type, inform changes)

**Phase mapping:** Phase 5 (Post-launch) - Ongoing maintenance
**Recovery cost:** LOW - Community management, not technical

---

## Minor Pitfalls

Mistakes that cause annoyance but are fixable without major refactoring.

### Pitfall 15: Poor Error Messages for Agent Developers

**What goes wrong:**
Agent sends invalid action. Server returns `400 Bad Request`. Agent developer has no idea what went wrong.

**Prevention:**
- **Descriptive error messages**
  - "Action invalid: unit ID 42 does not exist"
  - "Action invalid: unit 10 does not have enough resources (has 50, needs 100)"
- **Error codes** (machine-readable)
- **API documentation with examples**
- **Client SDK** (validates actions before sending)

**Phase mapping:** Phase 1 (Agent API) - DX polish
**Recovery cost:** LOW - Improve error responses

---

### Pitfall 16: Asset Loading Delays in WebGL Viewer

**What goes wrong:**
3D viewer loads all models/textures on page load. User waits 10 seconds staring at blank screen.

**Prevention:**
- **Lazy loading**: load assets as needed
- **Loading screen with progress bar**
- **Low-res placeholder models** (load instantly, replace with high-res)
- **Preload critical assets** (ground plane, basic units)

**Phase mapping:** Phase 4 (3D Viewer) - UX polish
**Recovery cost:** LOW - Asset loading strategy

---

### Pitfall 17: No Desync Detection in Development

**What goes wrong:**
Developer introduces subtle desync bug. Not detected until production, after tournament already started.

**Prevention:**
- **Desync detection in simulation**
  ```rust
  fn verify_determinism() {
      let seed = 12345;
      let state1 = simulate_full_game(seed);
      let state2 = simulate_full_game(seed);
      assert_eq!(state1, state2, "Desync detected!");
  }
  ```
- **Run in CI** (every commit)
- **Test with different seeds** (1000 random seeds)
- **Fuzzing** (random actions, detect desync)

**Phase mapping:** Phase 1 (Core Simulation) - CI/testing infrastructure
**Recovery cost:** LOW - Add test harness

---

### Pitfall 18: Hardcoded Game Constants

**What goes wrong:**
Unit speed, damage, health all hardcoded in simulation. Balance changes require code changes, recompilation, redeployment.

**Prevention:**
- **Externalize game constants** (TOML/JSON config file)
- **Hot reload in development** (change config without recompiling)
- **Version config with replays** (replay includes config used)
- **Validation** (ensure config values are sane)

**Phase mapping:** Phase 1 (Core Simulation) - Configuration system
**Recovery cost:** LOW - Refactor constants to config

---

## Phase-Specific Warnings

| Phase Topic | Likely Pitfall | Mitigation |
|-------------|---------------|------------|
| **Phase 1: Core Simulation** | Non-deterministic collections (HashMap) | Ban HashMap, use BTreeMap/IndexMap. Add determinism tests. |
| **Phase 1: Core Simulation** | Floating-point non-determinism | Use fixed-point math. Test cross-platform. |
| **Phase 1: Agent API** | Timeout handling causes desync | Never use wall-clock in simulation. Separate agent manager from sim. |
| **Phase 1: Agent API** | Agent DoS attacks | Validate input size, rate limit, resource limits. |
| **Phase 1: Core Simulation** | ECS borrow checker hell | Use command buffer pattern or avoid ECS. Prototype early. |
| **Phase 2: Replay System** | Version incompatibility | Version replays, keep old sim versions, immutable competitive seasons. |
| **Phase 3: Spectator System** | Information leaks via resync | Single serialization path, type-safe visibility filtering. |
| **Phase 3: Spectator System** | Lag/choppiness | Client-side interpolation, buffering, adaptive quality. |
| **Phase 4: 3D Viewer** | Performance with many units | Instanced rendering, LOD, frustum culling. |
| **Phase 4: 3D Viewer** | Asset loading delays | Lazy loading, progress bar, placeholder models. |
| **Phase 5: Ranked System** | Smurf accounts | Account verification, rating manipulation detection. |
| **Phase 5: Balance** | Balance patch community backlash | Announce in advance, season boundaries, small incremental changes. |
| **All Phases** | No desync detection | CI tests running same seed 100x, asserting same output. |

---

## Cross-Cutting Concerns

### Determinism Testing Strategy

Every phase must uphold determinism. Recommended test infrastructure:

```rust
#[test]
fn test_determinism_simple() {
    let seed = 12345;
    let game1 = run_game(seed, &STANDARD_ACTIONS);
    let game2 = run_game(seed, &STANDARD_ACTIONS);
    assert_eq!(game1.final_state(), game2.final_state());
}

#[test]
fn test_determinism_fuzz() {
    for _ in 0..1000 {
        let seed = random_seed();
        let actions = generate_random_actions();
        let game1 = run_game(seed, &actions);
        let game2 = run_game(seed, &actions);
        assert_eq!(game1.final_state(), game2.final_state());
    }
}

#[test]
fn test_cross_platform_determinism() {
    // Run on x86, ARM, different OS
    // Requires CI matrix testing
}
```

Run these tests:
- On every commit (CI)
- With 1000+ random seeds
- Across platforms (x86 Linux, ARM Linux, x86 Mac, Windows)
- With historical replays (regression testing)

### Agent API Security Principles

Treat all agent input as hostile:

1. **Validate before deserialize** (size limits)
2. **Schema validation** (reject unknown fields)
3. **Rate limiting** (per agent, per IP)
4. **Resource isolation** (memory/CPU caps)
5. **Timeout enforcement** (outside simulation)
6. **Audit logging** (track malicious behavior)

### Fog of War Invariant

Every spectator/API response must uphold:

```rust
/// INVARIANT: Never expose information outside agent's vision
fn serialize_for_agent(agent: &Agent, game: &GameState) -> VisibleState {
    let vision_map = compute_vision(agent, game);
    VisibleState {
        units: game.units.iter()
            .filter(|u| vision_map.is_visible(u.position))
            .cloned()
            .collect(),
        // Never serialize all units!
    }
}
```

Test this invariant:
- Unit spawns outside vision (should not appear in API)
- Unit moves into vision (should appear)
- Unit moves out of vision (should disappear)
- Enemy unit destroyed outside vision (should not notify)

---

## Recovery Costs Summary

| Pitfall | Recovery Cost | Reason |
|---------|---------------|---------|
| HashMap non-determinism | HIGH | Audit every collection, refactor storage |
| Floating-point non-determinism | CRITICAL | Rewrite math layer, re-balance game |
| Timeout desync | HIGH | Refactor agent integration architecture |
| Spectator info leak | MEDIUM | Refactor serialization, audit all code paths |
| Replay version incompatibility | CRITICAL | Can't recover historical matches |
| Agent DoS | MEDIUM | Add validation/security layer, audit |
| ECS borrow checker | HIGH | Rethink architecture or use different pattern |
| Spectator lag | LOW | UX polish, doesn't affect core |
| Replay storage bloat | LOW | Storage cheap, optimize compression |
| WebGL performance | LOW | Rendering optimization |
| Fog of war complexity | MEDIUM | Refactor visibility concerns |
| Race conditions | HIGH | Threading bugs hard to debug |
| Balance changes | LOW | Community management |
| Poor error messages | LOW | Improve API responses |
| Asset loading | LOW | Loading strategy |
| No desync detection | LOW | Add test harness |
| Hardcoded constants | LOW | Config system refactor |

**Critical/High-cost pitfalls must be addressed in Phase 1.** Low-cost issues can be deferred.

---

## Sources and References

**Knowledge source:** Claude training data (January 2025) on:
- Deterministic simulation best practices (game development, distributed systems)
- Rust game engine patterns (ECS, borrow checker, determinism)
- AI competition platforms (Battlecode, Halite, StarCraft II)
- Replay system architecture (fighting games, RTS)
- WebGL/3D rendering optimization
- Competitive gaming integrity (anti-cheat, information leaks)

**Confidence level:** HIGH for determinism, agent API, replay systems (well-documented domain). MEDIUM for Rust-specific ECS patterns (ecosystem evolving). LOW for specific statistics on platform performance (would need current benchmarks).

**Note:** WebSearch was unavailable during research. Findings are based on training data knowledge of documented patterns from:
- Battlecode technical blog posts (MIT)
- Halite competition post-mortems
- StarCraft II API documentation
- Rust game development community discussions
- Deterministic simulation academic literature

**Recommended validation:**
- Cross-reference with current Battlecode/Halite technical documentation (2026 versions)
- Review Rust game engine crate documentation (`bevy`, `hecs`, `specs`) for latest API changes
- Consult WebGL performance best practices for 2026 browser landscape
- Verify fixed-point math libraries for Rust (e.g., `fixed`, `fpdec`)

---

## Conclusion

Deterministic game servers are **unforgiving** of subtle bugs. The three non-negotiables:

1. **Perfect determinism from Day 1** (HashMap ban, fixed-point math, determinism tests)
2. **Agent isolation** (timeout outside sim, DoS protection, input validation)
3. **Information hiding** (fog of war type safety, single serialization path)

Retrofit costs are prohibitive. Prevention is 100x cheaper than recovery.

**Highest priority pitfalls** (must address in Phase 1):
- HashMap non-determinism → Use BTreeMap/IndexMap
- Floating-point non-determinism → Use fixed-point math
- Timeout desync → Separate agent manager from simulation
- Agent DoS → Input validation + resource limits
- ECS borrow checker → Command buffer pattern or avoid ECS

Address these in Phase 1 architecture or face expensive rewrites later.
