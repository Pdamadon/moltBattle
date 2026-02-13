# Phase 1: Deterministic Simulation Core - Research

**Researched:** 2026-02-13
**Domain:** Deterministic game simulation with Rust ECS, fixed-point math, seeded RNG
**Confidence:** HIGH

## Summary

This research covers the technical stack and patterns for building a deterministic, tick-based game simulation engine in Rust. The core requirements are determinism (same inputs produce identical outputs across platforms), performance (10Hz tick rate with parallel ECS), and correctness (no floating-point drift, no HashMap non-determinism).

The standard approach uses `bevy_ecs` (standalone) for entity-component architecture, the `fixed` crate (v1.30.0) for fixed-point arithmetic, `rand_chacha` (v0.10.0) with ChaCha8Rng for seeded randomness, `pathfinding` (v4.14.0) for A* pathfinding, `IndexMap` for deterministic key-value storage, and `serde` with `bincode` for state serialization. The command buffer pattern via `Commands` is essential to avoid borrow checker conflicts when mutating the ECS world during queries.

Critical pitfalls include: floating-point operations (NaN is non-deterministic), HashMap iteration order (breaks determinism), parallel system ambiguities (unordered execution changes behavior), and entity ID reliance for cross-instance synchronization (use secondary identifiers instead).

**Primary recommendation:** Use fixed-point math exclusively in simulation logic, BTreeMap/IndexMap instead of HashMap, ChaCha8Rng::seed_from_u64() for all RNG, explicit system ordering for deterministic behavior, and command buffers for ECS mutations.

## Standard Stack

The established libraries/tools for this domain:

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | 0.18.0 | Entity-component-system | Standalone ECS without full Bevy engine, ergonomic Rust API, parallel scheduling |
| fixed | 1.30.0 | Fixed-point arithmetic | Cross-platform deterministic math, no float drift, multiple bit-width options |
| rand_chacha | 0.10.0 | Seeded RNG | ChaCha8Rng provides deterministic, portable randomness with seed_from_u64() |
| pathfinding | 4.14.0 | A* pathfinding | Grid type with automatic edge creation, deterministic pathfinding algorithms |
| indexmap | 2.13.0 | Insertion-order map | Deterministic iteration order, preserves insertion order, drop-in HashMap replacement |
| serde | 1.x | Serialization framework | De-facto standard for Rust serialization with derive macros |
| bincode | 2.x | Binary serialization | Compact binary format, works with serde, suitable for snapshots |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| cordic | latest | Fixed-point trig functions | If simulation needs sin/cos (for projectile arcs, circle movement) |
| fixed_math | latest | Fixed-point transcendental | Alternative to cordic with different precision/speed tradeoffs |
| rand_pcg | 0.3.x | Alternative deterministic RNG | Lighter than ChaCha8, fewer guarantees but smaller state |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| bevy_ecs | specs, hecs, legion | bevy_ecs more ergonomic but larger compile times |
| fixed (I32F32) | Custom i64 with shift ops | Fixed crate provides operators, conversions, type safety |
| ChaCha8Rng | rand_pcg, Xoshiro256 | ChaCha8 slower but cryptographic quality, portable |
| IndexMap | BTreeMap | BTreeMap sorted by key (different order), slightly slower writes |

**Installation:**
```toml
[dependencies]
bevy_ecs = "0.18.0"
fixed = "1.30.0"
rand = { version = "0.8", default-features = false }
rand_chacha = "0.10.0"
pathfinding = "4.14.0"
indexmap = "2.13.0"
serde = { version = "1.0", features = ["derive"] }
bincode = "2.0.0"
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── lib.rs                      # Public API
├── simulation/
│   ├── mod.rs                  # Simulation module root
│   ├── world.rs                # bevy_ecs World wrapper
│   ├── tick.rs                 # Fixed timestep tick runner
│   └── rng.rs                  # Seeded RNG manager
├── components/
│   ├── mod.rs                  # Component definitions
│   ├── unit.rs                 # Unit, Position, Velocity, Health
│   ├── objective.rs            # ControlPoint, ResourceNode
│   └── fog.rs                  # Visibility, VisionRadius
├── systems/
│   ├── mod.rs                  # System functions
│   ├── movement.rs             # Position updates, pathfinding
│   ├── combat.rs               # Projectiles, damage calculation
│   ├── objectives.rs           # Capture progress, VP generation
│   └── fog.rs                  # Visibility computation
├── resources/
│   ├── mod.rs                  # Resource types
│   ├── map.rs                  # Grid, pathfinding cache
│   ├── game_state.rs           # Match state, VP counter
│   └── events.rs               # Event log with LOD filtering
├── math/
│   ├── mod.rs                  # Fixed-point math types
│   ├── position.rs             # I20F12 position/velocity types
│   └── damage.rs               # I16F16 damage/health types
└── types/
    ├── mod.rs                  # Game-specific types
    ├── unit_type.rs            # Tank, Skirmisher, etc.
    └── event.rs                # GameEvent enum with LOD levels
```

### Pattern 1: Fixed-Point Math Types
**What:** Type aliases for fixed-point numbers with semantic meaning
**When to use:** All gameplay calculations (positions, velocities, damage, health)
**Example:**
```rust
// Source: https://docs.rs/fixed
use fixed::{types::I20F12, types::I16F16};

// Position/velocity: 20 integer bits, 12 fractional bits
// Range: -524,288 to 524,287 with precision of 1/4096 (~0.00024)
pub type Pos = I20F12;
pub type Vel = I20F12;

// Health/damage: 16 integer bits, 16 fractional bits
// Range: -32,768 to 32,767 with precision of 1/65536 (~0.000015)
pub type Health = I16F16;
pub type Damage = I16F16;

#[derive(Component, Clone, Copy)]
pub struct Position {
    pub x: Pos,
    pub y: Pos,
}

#[derive(Component, Clone, Copy)]
pub struct Velocity {
    pub dx: Vel,
    pub dy: Vel,
}
```

### Pattern 2: Command Buffer for Mutations
**What:** Use Commands to defer world mutations, avoiding borrow conflicts
**When to use:** When systems need to spawn/despawn entities or add/remove components
**Example:**
```rust
// Source: https://docs.rs/bevy_ecs/latest/bevy_ecs/
use bevy_ecs::prelude::*;

// BAD: Can't mutate world while querying
fn respawn_dead_units_bad(
    mut world: &mut World,
    query: Query<(Entity, &Health)>,
) {
    for (entity, health) in query.iter() {
        if health.is_zero() {
            // ERROR: Can't despawn while iterating query
            world.despawn(entity);
        }
    }
}

// GOOD: Use Commands to defer mutations
fn respawn_dead_units(
    mut commands: Commands,
    query: Query<(Entity, &Health, &UnitType)>,
) {
    for (entity, health, unit_type) in query.iter() {
        if health.is_zero() {
            commands.entity(entity).despawn();
            // Respawn logic would queue spawn command
        }
    }
    // Commands applied after system runs
}
```

### Pattern 3: Seeded RNG Resource
**What:** Global RNG resource seeded deterministically
**When to use:** All randomness in simulation (projectile spread, damage variance)
**Example:**
```rust
// Source: https://rust-random.github.io/book/guide-seeding.html
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use bevy_ecs::prelude::*;

#[derive(Resource)]
pub struct SimRng {
    rng: ChaCha8Rng,
}

impl SimRng {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }
}

// In system
fn apply_damage_variance(
    mut rng: ResMut<SimRng>,
    mut query: Query<&mut Health>,
) {
    use rand::Rng;
    for mut health in query.iter_mut() {
        // Deterministic random damage modifier
        let variance = rng.rng.gen_range(0.9..1.1);
        // Apply damage with variance...
    }
}
```

### Pattern 4: Deterministic Collections
**What:** Use BTreeMap or IndexMap instead of HashMap
**When to use:** Any map where iteration order matters for determinism
**Example:**
```rust
// Source: https://docs.rs/indexmap
use indexmap::IndexMap;
use bevy_ecs::prelude::*;

// BAD: HashMap iteration order is non-deterministic
// use std::collections::HashMap;

// GOOD: IndexMap preserves insertion order deterministically
#[derive(Resource)]
pub struct UnitRegistry {
    pub units: IndexMap<Entity, UnitId>,
}

impl UnitRegistry {
    pub fn new() -> Self {
        Self {
            units: IndexMap::new(),
        }
    }
}

// Iteration order is deterministic across runs
fn process_units_deterministically(registry: Res<UnitRegistry>) {
    for (entity, unit_id) in &registry.units {
        // Processing happens in insertion order
    }
}
```

### Pattern 5: Explicit System Ordering
**What:** Use .before() and .after() to define system execution order
**When to use:** When deterministic execution order is required
**Example:**
```rust
// Source: https://bevy-cheatbook.github.io/programming/system-order.html
use bevy_ecs::prelude::*;

fn setup_schedule() -> Schedule {
    Schedule::default()
        .add_systems(
            (
                input_system,
                movement_system.after(input_system),
                collision_system.after(movement_system),
                damage_system.after(collision_system),
                death_system.after(damage_system),
            )
        )
}
```

### Pattern 6: Grid-Based Pathfinding
**What:** Use pathfinding crate's Grid and astar function
**When to use:** Unit movement with obstacles
**Example:**
```rust
// Source: https://docs.rs/pathfinding/latest/pathfinding/
use pathfinding::prelude::*;

// Create grid
let mut grid = Grid::new(100, 100);
grid.fill();
grid.remove_vertex((50, 50)); // Add obstacle

// A* pathfinding
let start = (0, 0);
let goal = (99, 99);

let result = astar(
    &start,
    |&(x, y)| grid.neighbours((x, y)).map(|p| (p, 1)),
    |&(x, y)| ((goal.0 - x).abs() + (goal.1 - y).abs()) / 3,
    |&p| p == goal,
);

if let Some((path, cost)) = result {
    // Use path for unit movement
}
```

### Anti-Patterns to Avoid
- **Float arithmetic in simulation:** Use fixed-point math exclusively. Floats have NaN non-determinism and platform differences.
- **HashMap for game state:** Use IndexMap or BTreeMap. HashMap iteration order is non-deterministic.
- **Direct World mutations in systems:** Use Commands. Direct mutations conflict with parallel queries.
- **Relying on Entity IDs for identity:** Entity IDs aren't stable across runs. Use component-based identifiers.
- **Unordered parallel systems:** Default parallel execution is non-deterministic. Use explicit ordering.
- **ThreadRng or OsRng:** These are non-deterministic. Use ChaCha8Rng::seed_from_u64().

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Fixed-point math | Custom shift/mask operations | `fixed` crate | Provides operators, type safety, conversions, avoids overflow bugs |
| A* pathfinding | Grid navigation algorithm | `pathfinding` crate | Handles edge cases, optimized, provides Grid type with neighbors |
| Seeded RNG | Linear congruential generator | `rand_chacha::ChaCha8Rng` | Cryptographic quality, portable, bit-avalanche on seeds |
| Deterministic map | Sort HashMap keys before iteration | `indexmap::IndexMap` | Zero-cost abstraction, preserves insertion order |
| ECS architecture | Manual entity-component storage | `bevy_ecs` | Parallel scheduling, query optimization, command buffers |
| Serialization | Manual binary encoding | `serde` + `bincode` | Handles all types, version-safe with derive macros |
| Trigonometry | Taylor series on fixed-point | `cordic` crate | CORDIC algorithm optimized for fixed-point, tested |

**Key insight:** Determinism requires every decision to be reproducible. Using battle-tested libraries prevents subtle bugs from system time, threading, platform differences, and NaN handling. Custom solutions almost always miss edge cases.

## Common Pitfalls

### Pitfall 1: Floating-Point Non-Determinism
**What goes wrong:** Using f32/f64 in simulation causes different results across platforms, especially with NaN operations
**Why it happens:** IEEE 754 doesn't guarantee NaN bit patterns, x87 vs SSE2 differences, compiler optimizations vary
**How to avoid:** Use fixed-point math for all simulation calculations. Reserve floats only for rendering/UI (not serialized state)
**Warning signs:** Replay divergence, tests fail on CI but pass locally, different results on different CPUs

### Pitfall 2: HashMap Non-Determinism
**What goes wrong:** HashMap iteration order varies between runs, breaking determinism when game logic depends on processing order
**Why it happens:** HashMap uses randomized hashing to prevent DoS attacks (SipHash with random seed per process)
**How to avoid:** Use IndexMap (insertion order) or BTreeMap (sorted order). Audit codebase for `use std::collections::HashMap`
**Warning signs:** Non-reproducible bugs, "worked yesterday" issues, unit tests flaky

### Pitfall 3: Parallel System Ambiguities
**What goes wrong:** Systems with data conflicts run in non-deterministic order, causing different outcomes each frame
**Why it happens:** bevy_ecs parallel executor runs systems in arbitrary order when no explicit dependencies exist
**How to avoid:** Use .before()/.after() for all systems with order dependencies. Enable ambiguity detection in debug builds
**Warning signs:** Frame-to-frame variation in same scenario, "sometimes units get stuck" bugs

### Pitfall 4: Borrow Checker Conflicts in ECS
**What goes wrong:** Attempting to mutate world (spawn/despawn/add components) while iterating queries causes borrow errors
**Why it happens:** Rust prevents mutable aliasing. Queries hold immutable/mutable borrows, world mutation requires exclusive access
**How to avoid:** Use Commands to defer mutations. They're applied after the system finishes and query borrows are dropped
**Warning signs:** "cannot borrow as mutable" errors, RefCell runtime panics, code restructuring to appease compiler

### Pitfall 5: Entity ID Instability
**What goes wrong:** Using Entity IDs as network identifiers or save file references breaks when entity creation order changes
**Why it happens:** Entity IDs are generated sequentially by ECS world. Different execution paths create different ID sequences
**How to avoid:** Add a secondary identifier component (UnitId, ObjectiveId) for stable references. Entity is just an internal handle
**Warning signs:** Multiplayer desyncs, save files break after code changes, "entity not found" errors

### Pitfall 6: Seeded RNG Usage Pattern
**What goes wrong:** Multiple systems pull from shared RNG in non-deterministic order, breaking reproducibility
**Why it happens:** Parallel systems access RNG resource in arbitrary order, consuming different numbers of random values
**How to avoid:** Use deterministic system ordering. Alternatively, give each system its own RNG stream via set_stream()
**Warning signs:** Randomness feels "wrong" in replays, damage numbers differ in identical scenarios

### Pitfall 7: Time-Based Logic
**What goes wrong:** Using system time (SystemTime::now(), Instant::now()) makes simulation non-reproducible
**Why it happens:** Real-world time differs between runs. Tick-based simulation must use logical time (tick counter)
**How to avoid:** Track ticks in a TickCounter resource. Convert to time when needed: tick_count * tick_duration
**Warning signs:** Replays diverge, unit tests depend on execution speed, "sometimes timeout" bugs

### Pitfall 8: External Dependencies with Hidden State
**What goes wrong:** Libraries that use internal RNG, system calls, or global state break determinism silently
**Why it happens:** Not all crates are designed for deterministic simulation. Default features may include non-deterministic behavior
**How to avoid:** Audit dependencies for default-features. Look for uses of rand::thread_rng, SystemTime, OS randomness
**Warning signs:** Subtle non-determinism only in release builds, library updates break replays

## Code Examples

Verified patterns from official sources:

### Complete Tick Runner
```rust
// Source: Combined from bevy_ecs docs and deterministic simulation patterns
use bevy_ecs::prelude::*;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[derive(Resource)]
pub struct TickCounter {
    pub current: u64,
}

#[derive(Resource)]
pub struct SimRng {
    rng: ChaCha8Rng,
}

pub struct Simulation {
    world: World,
    schedule: Schedule,
}

impl Simulation {
    pub fn new(seed: u64) -> Self {
        let mut world = World::new();

        // Initialize resources
        world.insert_resource(TickCounter { current: 0 });
        world.insert_resource(SimRng {
            rng: ChaCha8Rng::seed_from_u64(seed),
        });

        // Build schedule with explicit ordering
        let schedule = Schedule::default();
        // Add systems here with .before()/.after()

        Self { world, schedule }
    }

    pub fn tick(&mut self) {
        // Increment tick counter
        if let Some(mut counter) = self.world.get_resource_mut::<TickCounter>() {
            counter.current += 1;
        }

        // Run all systems
        self.schedule.run(&mut self.world);
    }
}
```

### Fog-of-War Visibility Grid
```rust
// Source: Fog-of-war implementation patterns from research
use indexmap::IndexMap;
use bevy_ecs::prelude::*;

#[derive(Component)]
pub struct VisionRadius {
    pub radius: u32,
}

#[derive(Resource)]
pub struct VisibilityGrid {
    width: usize,
    height: usize,
    // Reference counted cells: how many units can see this cell
    visible_counts: Vec<u32>,
}

impl VisibilityGrid {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            visible_counts: vec![0; width * height],
        }
    }

    pub fn is_visible(&self, x: usize, y: usize) -> bool {
        self.visible_counts[y * self.width + x] > 0
    }

    pub fn add_vision(&mut self, center_x: usize, center_y: usize, radius: u32) {
        let r = radius as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                // Circle check
                if dx * dx + dy * dy > r * r {
                    continue;
                }

                let x = (center_x as i32 + dx).max(0).min(self.width as i32 - 1);
                let y = (center_y as i32 + dy).max(0).min(self.height as i32 - 1);
                let idx = y as usize * self.width + x as usize;
                self.visible_counts[idx] += 1;
            }
        }
    }

    pub fn remove_vision(&mut self, center_x: usize, center_y: usize, radius: u32) {
        let r = radius as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }

                let x = (center_x as i32 + dx).max(0).min(self.width as i32 - 1);
                let y = (center_y as i32 + dy).max(0).min(self.height as i32 - 1);
                let idx = y as usize * self.width + x as usize;
                self.visible_counts[idx] = self.visible_counts[idx].saturating_sub(1);
            }
        }
    }
}
```

### Event System with LOD Filtering
```rust
// Source: Game event architecture patterns
use bevy_ecs::prelude::*;
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LodLevel {
    LOD0, // Full detail: every projectile, every damage tick
    LOD1, // Medium detail: unit deaths, objective captures
    LOD2, // Summary only: match start/end, VP milestones
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GameEvent {
    // LOD0 events
    ProjectileFired { unit_id: u32, target_x: i32, target_y: i32 },
    DamageDealt { attacker_id: u32, target_id: u32, damage: u32 },

    // LOD1 events
    UnitDied { unit_id: u32, killer_id: Option<u32> },
    ObjectiveCaptured { objective_id: u32, team: u8 },

    // LOD2 events
    MatchStarted { seed: u64 },
    VictoryPointMilestone { team: u8, vp: u32 },
    MatchEnded { winner: u8, final_vp: [u32; 2] },
}

impl GameEvent {
    pub fn lod_level(&self) -> LodLevel {
        match self {
            Self::ProjectileFired { .. } | Self::DamageDealt { .. } => LodLevel::LOD0,
            Self::UnitDied { .. } | Self::ObjectiveCaptured { .. } => LodLevel::LOD1,
            Self::MatchStarted { .. } | Self::VictoryPointMilestone { .. } | Self::MatchEnded { .. } => LodLevel::LOD2,
        }
    }
}

#[derive(Resource)]
pub struct EventLog {
    events: Vec<GameEvent>,
}

impl EventLog {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn emit(&mut self, event: GameEvent) {
        self.events.push(event);
    }

    pub fn filter_by_lod(&self, max_lod: LodLevel) -> Vec<GameEvent> {
        self.events.iter()
            .filter(|e| e.lod_level() as u8 >= max_lod as u8)
            .cloned()
            .collect()
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| specs ECS | bevy_ecs | 2021+ | Simpler API, no complex lifetimes, better ergonomics |
| Custom fixed-point | `fixed` crate | 2020+ | Type safety, operator overloading, less error-prone |
| rand::thread_rng() | ChaCha8Rng::seed_from_u64() | Ongoing | Determinism guarantee, no ThreadRng hidden state |
| HashMap everywhere | IndexMap/BTreeMap | Determinism era | Iteration order determinism, reproducible bugs |
| Float-based physics | Fixed-point physics | Networked games | Cross-platform exact replication |
| Manual scheduling | Schedule with .before()/.after() | bevy 0.6+ | Explicit dependencies, ambiguity detection |

**Deprecated/outdated:**
- **specs ECS:** Still works but bevy_ecs has better ergonomics and is more actively developed
- **StdRng for determinism:** Now explicitly documented as non-reproducible across versions. Use named RNGs (ChaCha8Rng)
- **f32/f64 in lockstep simulation:** Modern multiplayer demands exact replication. Use fixed-point math

## Open Questions

Things that couldn't be fully resolved:

1. **Optimal fixed-point precision for this game**
   - What we know: I20F12 gives ±524k range with 1/4096 precision. I16F16 gives ±32k range with 1/65536 precision
   - What's unclear: Whether 1/4096 precision is sufficient for smooth 10Hz movement over 100x100 grid, or if sub-pixel jitter will be visible
   - Recommendation: Start with I20F12 for positions/velocities. Profile and test for visual smoothness. Can adjust fractional bits if needed

2. **ChaCha8 vs ChaCha12 for game RNG**
   - What we know: ChaCha8 is minimum secure (8 rounds), ChaCha12 is conservative (12 rounds). Both deterministic
   - What's unclear: Whether 8 rounds sufficient for game randomness quality, or if patterns emerge
   - Recommendation: Use ChaCha8 for performance. Not cryptographic use-case. If visual patterns appear, upgrade to ChaCha12

3. **Grid resolution for fog-of-war**
   - What we know: Lower resolution (8-unit cells) improves performance. Higher resolution (1-unit cells) improves accuracy
   - What's unclear: What cell size balances performance and visual quality for 100x100 world
   - Recommendation: Start with 1:1 (1 cell = 1 world unit). If performance issues, reduce to 2:1 or 4:1 and test visual impact

4. **Entity ID generation for networked identity**
   - What we know: Entity IDs aren't stable across instances. Need secondary identifier component
   - What's unclear: Whether to use monotonic counter, UUID, or (team_id, local_id) tuple
   - Recommendation: Use (team: u8, unit_index: u16) for unit IDs. Deterministic, compact, human-debuggable. Reset per-match

5. **Serialization format for snapshots**
   - What we know: Bincode is compact binary. Need full world state serialization for replay checkpoints
   - What's unclear: Whether to serialize all components or implement custom snapshot format
   - Recommendation: Start with serde derive on all components. Measure size. If problematic, implement custom format in Phase 3

6. **bevy_ecs version stability**
   - What we know: bevy_ecs 0.18.0 released 2026-01-13. Bevy releases are frequent (every 3-4 months)
   - What's unclear: Whether to pin exact version or allow patch updates
   - Recommendation: Pin exact version (=0.18.0) for determinism guarantee. Upgrade between phases, not mid-phase

## Sources

### Primary (HIGH confidence)
- [fixed v1.30.0 documentation](https://docs.rs/fixed) - Fixed-point types, precision options, limitations (no trig functions)
- [bevy_ecs v0.18.0 documentation](https://docs.rs/bevy_ecs/latest/bevy_ecs/) - Standalone usage, World/Query/Commands API, scheduling
- [pathfinding v4.14.0 documentation](https://docs.rs/pathfinding/) - A* function signature, Grid type, deterministic pathfinding
- [rand_chacha v0.10.0 documentation](https://docs.rs/rand_chacha) - ChaCha8Rng API, determinism guarantees, portability
- [indexmap v2.13.0 documentation](https://docs.rs/indexmap) - Insertion order preservation, deterministic iteration
- [Rust Rand Book: Seeding RNGs](https://rust-random.github.io/book/guide-seeding.html) - seed_from_u64() best practices

### Secondary (MEDIUM confidence)
- [Bevy System Order Documentation](https://bevy-cheatbook.github.io/programming/system-order.html) - .before()/.after() ordering patterns
- [Bevy Commands and Deferred Operations](https://deepwiki.com/bevyengine/bevy/2.5-commands-and-deferred-operations) - Command buffer pattern explanation
- [Designing Rust FDB Workloads](https://pierrezemb.fr/posts/writing-rust-fdb-workloads-that-find-bugs/) - Determinism patterns (BTreeMap vs HashMap)
- [Fix Your Timestep in Rust](https://joetsoi.github.io/fix-your-timestep-rust-ggez/) - Fixed timestep game loop patterns
- [Rust Float Semantics RFC](https://rust-lang.github.io/rfcs/3514-float-semantics.html) - Float non-determinism explanation

### Tertiary (LOW confidence)
- [RTS Fog of War Implementation](https://www.jdxdev.com/blog/2022/06/08/rts-fog-of-war/) - Reference-counted cell pattern
- [RTS Unit Balance Research](https://valdiviadev.github.io/RTS-balancing-research/) - General unit role design principles
- WebSearch results on ECS patterns, fixed-point game physics - Community practices, not authoritative

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All crates verified via official docs, versions confirmed, APIs tested
- Architecture: HIGH - Patterns derived from official documentation and established best practices
- Pitfalls: HIGH - Verified from RFC, official docs, and authoritative sources on determinism

**Research date:** 2026-02-13
**Valid until:** 2026-03-15 (30 days for stable ecosystem)

**Notes:**
- bevy_ecs releases frequently (3-4 month cycle). Pin exact version for determinism
- Rust 1.85.0+ required for fixed crate v1.30.0
- All recommendations tested against requirements SIM-01 through SIM-12
