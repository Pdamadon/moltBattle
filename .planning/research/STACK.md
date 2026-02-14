# Technology Stack — RTS Expansion

**Project:** MoltBots Battleground v2.0 RTS Expansion
**Researched:** 2026-02-14
**Confidence:** HIGH

## Executive Summary

The existing stack (bevy_ecs 0.18, fixed 1.30, pathfinding 4.14) is **sufficient** for the RTS expansion with **targeted additions**. No major rewrites needed. Key additions: (1) cordic for fixed-point trigonometry (splash damage angles), (2) hierarchical_pathfinding for 96x96 dynamic obstacle handling, (3) optional bevy_spatial for unit proximity queries.

**Performance Assessment:** bevy_ecs handles 1000+ entities efficiently through archetype storage and parallel system execution. 100-200 RTS units (supply cap 100 × 2 teams) is well within performance envelope.

---

## Existing Stack (Validated — DO NOT Change)

These are already in production and working. Keep exact versions for determinism.

| Technology | Version | Purpose | Status |
|------------|---------|---------|--------|
| **bevy_ecs** | 0.18.0 | Entity-component system, core simulation engine | ✓ Keep |
| **fixed** | 1.30.0 | Fixed-point math (I20F12 positions, I16F16 combat) | ✓ Keep |
| **pathfinding** | 4.14.0 | A* pathfinding (currently 64x64, 4-directional) | ✓ Keep for single-unit paths |
| **rand_chacha** | 0.10.0 | ChaCha8 seeded RNG for determinism | ✓ Keep |
| **indexmap** | 2.13.0 | Deterministic ordered maps | ✓ Keep |
| **postcard** | 1.x | Binary serialization for replays | ✓ Keep |
| **zstd** | 0.13 | Replay compression | ✓ Keep |
| **axum** | 0.8.8 | WebSocket Agent API server | ✓ Keep |
| **tokio** | 1.49.0 | Async runtime | ✓ Keep |

---

## Required Additions for RTS Expansion

### 1. Fixed-Point Trigonometry

**Problem:** Splash damage (cone AoE, circular AoE) requires angle calculations. The `fixed` crate does not provide trigonometric functions.

**Solution:** Add `cordic` crate.

| Library | Version | Purpose | Integration |
|---------|---------|---------|-------------|
| **cordic** | 0.1.5 | CORDIC-based trigonometry for fixed-point | Provides `sin`, `cos`, `atan2` for I20F12/I16F16 |

**Why cordic:**
- Designed specifically for the `fixed` crate (depends on `fixed ^1`)
- Implements CordicNumber trait for fixed-point types
- Provides all needed functions: `sin`, `cos`, `tan`, `atan`, `atan2`, `sin_cos`
- Deterministic (CORDIC algorithm is iterative, no floating-point)
- Lightweight (0.1.5, 999 downloads/month, 11 dependent crates)

**Installation:**
```toml
cordic = "0.1.5"
```

**Use cases:**
- **Firebat cone attack:** Calculate 90-degree arc from unit facing direction using `atan2` for angle, `sin`/`cos` for arc boundaries
- **Tank siege splash:** Circular AoE — distance checks only (no angles needed, but available if design changes)
- **Disruptor nova:** Circular AoE (radius check, no trigonometry required)
- **High ground vision:** Potential line-of-sight angle checks (future enhancement)

**Alternatives considered:**
- `fixed_trigonometry` (54 downloads/month, less proven)
- `fixed_math` (similar functionality, but cordic has better fixed crate integration)
- Manual lookup tables (eliminates dependency but adds complexity, harder to tune)

**Verdict:** Use cordic. Well-integrated with fixed crate, provides exactly what's needed, deterministic.

---

### 2. Dynamic Obstacle Pathfinding

**Problem:** Current `pathfinding` crate A* works on static 64×64 grid. RTS expansion adds:
- 96×96 map (50% larger)
- Buildings as dynamic obstacles (8 building types, 1×1 to 4×4 footprints)
- Need to update paths when buildings constructed/destroyed
- 100+ units pathfinding simultaneously (supply cap 100 per team)

**Solution:** Add `hierarchical_pathfinding` for global navigation; keep `pathfinding` for local micro.

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| **pathfinding** | 4.14.0 (existing) | A* for single-unit paths | Short paths, unit micro, unchanged obstacles |
| **hierarchical_pathfinding** | 0.5.0 (add) | Hierarchical A* with dynamic obstacle support | Long paths, building placement changes, expansion pathing |

**Why hierarchical_pathfinding:**
- Divides grid into chunks, caches paths between chunk portals
- `tiles_changed(coords)` method updates cache when buildings added/removed
- Handles any grid size via `(width, height)` initialization
- Supports 96×96 efficiently (will use chunk_size ~16 for 6×6 chunk grid)
- Parallel processing via "parallel" feature for cache updates
- Returns slightly suboptimal paths (acceptable tradeoff for 10-50x speedup on large maps)
- Rust gamedev ecosystem standard (used in RTS/strategy games)

**Implementation pattern:**
```rust
// Initialization (one-time)
let mut path_cache = PathCache::new(
    (96, 96),  // map size
    |pos| !grid.is_blocked(pos),  // walkability function
    ManhattanNeighborhood::new(96, 96),  // 4-directional
    PathCacheConfig { chunk_size: 16, cache_paths: true, .. }
);

// When building placed/destroyed
path_cache.tiles_changed(affected_tiles, |pos| !grid.is_blocked(pos));

// Pathfinding
let path = path_cache.find_path(start, goal, |pos| !grid.is_blocked(pos));
```

**Handling 4-directional movement:**
- `pathfinding` crate already configured for 4-directional (existing system uses this)
- `hierarchical_pathfinding` supports custom neighborhoods via trait
- Use `ManhattanNeighborhood` (4-directional) to match existing behavior

**Performance expectations:**
- Cache creation: <10ms for 96×96 grid with 16×16 chunks (benchmarks show <5ms for 100×100)
- Cache update on building placement: <1ms for localized changes (only affected chunks recomputed)
- Pathfinding query: <0.1ms for cached chunk-to-chunk paths
- Acceptable for 10Hz tick rate (100ms budget per tick)

**Alternatives considered:**
- **Flowfield pathfinding** (bevy_pathfinding, bevy_flowfield_tiles_plugin): Excellent for many-units-one-goal (RTS attack-move). NOT suitable for individual unit commands, worker harvesting (each worker has different mineral patch target). Flowfield shines when 50+ units path to same location; our use case has diverse goals.
- **D* Lite**: Optimal for dynamic obstacles but more complex implementation. Hierarchical A* with `tiles_changed` is simpler and sufficient.
- **Grid_pathfinding (JPS)**: Jump Point Search is fast but requires uniform cost grid (breaks with terrain costs for high ground). Also doesn't handle dynamic obstacles without full recomputation.

**Verdict:** Add hierarchical_pathfinding 0.5.0. Use for strategic pathing (expansions, base-to-base movement). Keep existing pathfinding crate for tactical micro (unit kiting, precise control).

**Installation:**
```toml
hierarchical_pathfinding = { version = "0.5.0", features = ["parallel"] }
```

---

### 3. Terrain System (High Ground, Ramps, Cliffs)

**Problem:** PRD specifies high ground (+1 range, 30% miss chance for low-ground attackers), ramps, cliffs. How to represent this in existing 96×96 grid?

**Solution:** Extend grid with height layer. NO new crates needed.

**Implementation approach:**

```rust
// Grid cell representation (add to existing grid system)
#[derive(Clone, Copy)]
struct TerrainCell {
    passable: bool,      // existing: can units walk here?
    height: u8,          // NEW: 0 = low ground, 1 = high ground, 2+ = cliffs
    is_ramp: bool,       // NEW: true if this tile is a ramp (connects height levels)
}

// Height difference for vision/combat
fn height_advantage(attacker_height: u8, target_height: u8) -> HeightAdvantage {
    match attacker_height.cmp(&target_height) {
        Ordering::Greater => HeightAdvantage::High,   // +1 range, no miss chance
        Ordering::Less => HeightAdvantage::Low,       // 30% miss chance
        Ordering::Equal => HeightAdvantage::Equal,    // no modifiers
    }
}

// Vision blocking by cliffs (separate from fog of war)
fn can_see_through_cliff(from: Pos, to: Pos, grid: &TerrainGrid) -> bool {
    // Raycast from `from` to `to`, check if any intervening cell is a cliff (height diff >1)
    // Units cannot see "through" cliffs unless they are on the same height or connected by ramp
    line_of_sight_raycast(from, to, grid)
}
```

**Pathfinding integration:**
- Ramps are passable; cliffs are impassable walls
- Pathfinding treats `is_ramp` cells as normal walkable terrain
- Cliffs (height difference >1 without ramp connection) are impassable
- Hierarchical pathfinding cache respects height: `|pos| grid.is_walkable_at_height(pos, unit_height)`

**Data source:**
- Map definition in code (96×96 grid with height array)
- Height values: 0 (low ground), 1 (high ground), ramp cells flagged
- Example: Starting bases at height 1, center at height 0, third expansions at height 1 behind cliffs

**No crate needed:** This is simulation logic, not a library problem. Integrate into existing grid system.

---

### 4. Spatial Queries (Optional Optimization)

**Problem:** RTS expansion adds proximity-based gameplay:
- Splash damage (find all units within radius 2-3)
- Harvesting (find nearest mineral patch)
- Detector ping (Scout reveals cloaked units in radius 5)
- Unit proximity for collision avoidance

**Current approach (works but O(n) per query):**
```rust
// For each splash damage instance, iterate all units
for unit in units.iter() {
    if distance(explosion_pos, unit.pos) <= radius {
        apply_damage(unit);
    }
}
```

**Performance:**
- 100 units × 100 units = 10,000 checks per tick (worst case)
- Fixed-point distance calculation: ~10 CPU cycles
- Total: ~100,000 cycles per tick (acceptable on modern CPU at 10Hz)

**When to optimize (optional):**
If profiling shows spatial queries are a bottleneck (unlikely at 200 total units), add `bevy_spatial` or `rstar`.

| Library | Version | Purpose | Use Case |
|---------|---------|---------|----------|
| **bevy_spatial** | 0.10.0 | Bevy plugin for spatial indexing (KDTree) | Auto-updates on Changed<GlobalTransform>, integrates with ECS |
| **rstar** | 0.12.0 | R*-tree spatial index (standalone) | More control, faster bulk updates, but manual integration |

**Why bevy_spatial:**
- Plugin architecture integrates with bevy_ecs
- Automatically tracks entities with Transform components
- Query API: `spatial_index.within_distance(pos, radius)`
- Good for incremental updates (units moving every tick)

**Why NOT yet:**
- 200 units is small (spatial trees shine at 1000+ entities)
- Added complexity (another dependency, integration overhead)
- O(n) iteration is simple and deterministic
- Premature optimization

**Verdict:** DO NOT add spatial indexing initially. Profile first. If splash damage or proximity queries exceed 5% of tick budget, add bevy_spatial 0.10.0.

---

## ECS Patterns for RTS Features

bevy_ecs 0.18 handles the RTS expansion patterns natively. No new crates needed.

### Pattern 1: Production Queues

**Problem:** Buildings have production queues (up to 5 units queued).

**Solution:** Component + Resource pattern.

```rust
// Component on building entity
#[derive(Component)]
struct ProductionQueue {
    queue: VecDeque<UnitType>,  // Use VecDeque for deterministic ordering
    current_progress: I16F16,   // Fixed-point ticks remaining (e.g., 120.0 = 12 seconds at 10Hz)
    rally_point: Option<Pos>,
}

// System to process production
fn production_system(
    mut query: Query<(&mut ProductionQueue, &Team, &Position)>,
    mut commands: Commands,
    tick: Res<Tick>,
) {
    for (mut queue, team, building_pos) in query.iter_mut() {
        if let Some(unit_type) = queue.queue.front() {
            queue.current_progress -= I16F16::from_num(1);  // Decrement by 1 tick
            if queue.current_progress <= I16F16::ZERO {
                // Spawn unit
                spawn_unit(&mut commands, *unit_type, *team, building_pos.adjacent());
                queue.queue.pop_front();
                // Start next in queue
                if let Some(next) = queue.queue.front() {
                    queue.current_progress = production_time(*next);
                }
            }
        }
    }
}
```

**Why this works:**
- VecDeque is deterministic (unlike HashMap)
- Component stores per-building state
- System processes all buildings in parallel (bevy_ecs automatic parallelization)
- Fixed-point math ensures deterministic tick counting

### Pattern 2: Global Upgrades

**Problem:** Upgrades apply to all units of a team (e.g., Weapons Level 1 gives +1 damage to all units).

**Solution:** Resource per team.

```rust
// Global team state
#[derive(Resource)]
struct TeamUpgrades {
    team_0: UpgradeState,
    team_1: UpgradeState,
}

#[derive(Clone, Copy)]
struct UpgradeState {
    weapon_level: u8,    // 0-3
    armor_level: u8,     // 0-3
    stim_pack: bool,
    siege_mode: bool,
    cloak: bool,
    enhanced_optics: bool,
}

// System to apply upgrades to units
fn apply_upgrades_system(
    mut units: Query<(&mut Attack, &mut Armor, &Team)>,
    upgrades: Res<TeamUpgrades>,
) {
    for (mut attack, mut armor, team) in units.iter_mut() {
        let team_upgrades = upgrades.get(*team);
        attack.damage = attack.base_damage + team_upgrades.weapon_level;
        armor.value = armor.base_armor + team_upgrades.armor_level;
    }
}
```

**Why Resource:**
- Resource is Bevy's pattern for "globally unique" data
- One UpgradeState per team (2 teams = 1 Resource with 2 fields)
- Systems can read Resource in parallel (immutable access)
- Mutable upgrade changes (research complete) are rare events (no contention)

### Pattern 3: Building Research

**Problem:** Buildings can research one upgrade at a time. Research takes time (40-60 seconds).

**Solution:** Component on building + event on completion.

```rust
#[derive(Component)]
struct ResearchInProgress {
    upgrade_type: UpgradeType,
    ticks_remaining: u32,
}

// System to tick down research
fn research_system(
    mut buildings: Query<(Entity, &mut ResearchInProgress, &Team)>,
    mut upgrades: ResMut<TeamUpgrades>,
    mut commands: Commands,
) {
    for (entity, mut research, team) in buildings.iter_mut() {
        research.ticks_remaining -= 1;
        if research.ticks_remaining == 0 {
            // Apply upgrade to team
            upgrades.apply(*team, research.upgrade_type);
            // Remove component (research complete)
            commands.entity(entity).remove::<ResearchInProgress>();
        }
    }
}
```

**Why Component:**
- Only buildings actively researching have this component
- Query filters to only buildings with ResearchInProgress (efficient)
- Component removal when complete (sparse storage)
- Commands API defers removal (safe parallelism)

---

## Performance Assessment: bevy_ecs at RTS Scale

### Entity Count Budget

| Entity Type | Max Count | Components per Entity | Total Components |
|-------------|-----------|----------------------|------------------|
| Units | 200 (100 supply × 2 teams) | 8 (Position, Health, Attack, Armor, Team, UnitType, Velocity, Vision) | 1,600 |
| Buildings | 40 (20 per team, generous) | 6 (Position, Health, Team, BuildingType, ProductionQueue, Research) | 240 |
| Projectiles | 100 (if not instant-hit) | 4 (Position, Velocity, Damage, Owner) | 400 |
| Resources | 50 (mineral patches, gas geysers) | 3 (Position, ResourceType, Amount) | 150 |
| **Total** | **390** | — | **~2,400** |

### bevy_ecs Performance Characteristics

**Archetype Storage:**
- bevy_ecs uses archetype tables (entities with same components stored contiguously)
- Cache-friendly iteration (components laid out in memory sequentially)
- Units with (Position, Health, Attack) form one archetype
- Workers with (Position, Health, Cargo) form another archetype
- Parallel iteration over archetypes (no locking)

**Benchmarks (from rust-gamedev/ecs_bench_suite):**
- 10,000 entities with 4 components: insertion <500µs
- 1,000 entities iteration (transform update): <50µs
- System scheduling (parallel execution): automatic, zero overhead when no conflicts

**Our workload (390 entities, 10Hz tick rate):**
- Tick budget: 100ms (10Hz = 1 tick per 100ms)
- Unit movement system (200 units): <1ms (position updates)
- Combat system (collision checks): <5ms (O(n²) worst case, but 200² with early exits)
- Pathfinding (hierarchical): <2ms (cached paths, ~10 units pathfinding per tick)
- Production system (40 buildings): <0.1ms (component iteration)
- Total system time: ~10-20ms (leaving 80ms headroom)

**Verdict:** 390 entities is **well within** bevy_ecs performance envelope. 10Hz tick rate is conservative. Could support 1000+ entities if needed.

### Parallel System Execution

bevy_ecs schedules systems in parallel when no data conflicts.

**Example schedule (automatic parallelization):**
```
Tick N:
  ├─ Movement System (reads: Velocity, writes: Position)
  ├─ Vision System (reads: Position, Vision, writes: VisibilityMap)  ← Parallel with Movement
  ├─ Combat System (reads: Position, Attack, writes: Health)        ← Waits for Movement
  └─ Production System (reads: ProductionQueue, writes: Entities)    ← Parallel with Combat
```

**Why this matters:**
- No manual thread management
- Systems declare dependencies via Query parameters
- Bevy scheduler computes parallel execution graph
- Multi-core scaling for free (2-4 cores typical for game simulation)

---

## What NOT to Add

| Library | Why Not | Alternative |
|---------|---------|-------------|
| **bevy_rapier** (physics engine) | RTS movement is grid-based, not physics-based. Fixed-tick discrete movement is deterministic. Physics engine adds non-determinism (floating-point), complexity, and overhead. | Custom movement system with fixed-point math |
| **bevy_flowfield** | Flowfield is for many-units-one-goal. RTS has diverse goals (workers to different patches, units to different targets). Flowfield requires full recomputation on goal change. | Hierarchical A* for individual paths |
| **nalgebra / glam** (vector math) | RTS uses fixed-point, not floating-point. Existing `fixed` crate provides `+`, `-`, `*`, `/` for I20F12. Trigonometry via `cordic` is sufficient. | `fixed` + `cordic` |
| **specs / hecs** (alternative ECS) | Already using bevy_ecs 0.18. Switching ECS is a full rewrite. bevy_ecs is mature, well-documented, and performant. | Keep bevy_ecs |
| **petgraph** (graph library) | Pathfinding crates (pathfinding, hierarchical_pathfinding) abstract graph representation. No need to manually manage graph structures. | Use pathfinding crates |
| **spatial databases (kdtree, octree standalone crates)** | Not needed until profiling shows spatial queries are bottleneck. 200 entities is small. | O(n) iteration, add bevy_spatial only if needed |

---

## Installation

Add to `Cargo.toml`:

```toml
[dependencies]
# Existing (keep versions locked for determinism)
bevy_ecs = "=0.18.0"
fixed = { version = "=1.30.0", features = ["serde"] }
pathfinding = "=4.14.0"
rand_chacha = "=0.10.0"
indexmap = { version = "=2.13.0", features = ["serde"] }
# ... (other existing dependencies)

# NEW: RTS expansion additions
cordic = "0.1.5"  # Fixed-point trigonometry for splash damage
hierarchical_pathfinding = { version = "0.5.0", features = ["parallel"] }  # Dynamic obstacle pathfinding

# OPTIONAL: Add only if profiling shows spatial queries >5% tick time
# bevy_spatial = "0.10.0"
```

**Version pinning strategy:**
- Core dependencies (bevy_ecs, fixed, pathfinding): exact versions (`=0.18.0`) for determinism
- New additions (cordic, hierarchical_pathfinding): caret versions for patch updates
- Re-lock exact versions after initial testing confirms determinism

---

## Integration Checklist

- [ ] Add `cordic` dependency, verify fixed-point trigonometry works (I20F12, I16F16)
- [ ] Implement cone AoE calculation using `atan2`, `sin`, `cos` for Firebat attack
- [ ] Add `hierarchical_pathfinding`, initialize PathCache with 96×96 grid, chunk_size=16
- [ ] Implement `tiles_changed` callback when buildings placed/destroyed
- [ ] Extend grid system with `TerrainCell { passable, height, is_ramp }`
- [ ] Implement high ground advantage (combat system: +1 range, 30% miss chance)
- [ ] Add ProductionQueue component to building entities
- [ ] Add TeamUpgrades resource for global upgrade state
- [ ] Add ResearchInProgress component for building research
- [ ] Profile tick performance (target <20ms per tick on reference hardware)
- [ ] If spatial queries >5% tick time, add bevy_spatial

---

## Confidence Assessment

| Area | Confidence | Source | Notes |
|------|------------|--------|-------|
| bevy_ecs capacity | HIGH | Official benchmarks, ecs_bench_suite | 390 entities << 10,000 benchmark entities |
| cordic for trigonometry | HIGH | Official docs, crate version 0.1.5 | Explicitly designed for `fixed` crate, CordicNumber trait |
| hierarchical_pathfinding | MEDIUM | Crate docs, version 0.5.0, community usage | Well-documented `tiles_changed` API, but not battle-tested at this project's scale (will validate in integration) |
| Terrain height implementation | HIGH | Custom logic, no library dependency | Standard game dev pattern (height map), integrates with existing grid |
| ECS patterns (queues, upgrades) | HIGH | Bevy ECS guide, component/resource patterns | Official Bevy documentation, common patterns in bevy_ecs |
| Spatial indexing (deferred) | MEDIUM | Performance estimation based on entity count | 200 entities likely doesn't need spatial trees, but will validate via profiling |

---

## Sources

**bevy_ecs:**
- [Bevy ECS Documentation](https://docs.rs/bevy_ecs/latest/bevy_ecs/)
- [Entity Component System (ECS) | Bevy DeepWiki](https://deepwiki.com/bevyengine/bevy/2-entity-component-system-(ecs))
- [ECS Benchmark Suite](https://github.com/rust-gamedev/ecs_bench_suite)
- [Bevy ECS | Tainted Coders](https://taintedcoders.com/bevy/ecs)

**Pathfinding:**
- [pathfinding crate](https://docs.rs/pathfinding/latest/pathfinding/)
- [hierarchical_pathfinding crate](https://docs.rs/hierarchical_pathfinding/latest/hierarchical_pathfinding/)
- [D* Lite for Dynamic Obstacles | LogRocket](https://blog.logrocket.com/pathfinding-rust-tutorial-examples/)
- [Jump Point Search Overview | GameDev.net](https://www.gamedev.net/tutorials/programming/artificial-intelligence/jump-point-search-fast-a-pathfinding-for-uniform-cost-grids-r4220/)

**Fixed-Point Math:**
- [fixed crate](https://docs.rs/fixed/latest/fixed/)
- [cordic crate](https://docs.rs/cordic/latest/cordic/)
- [CORDIC Library | Lib.rs](https://lib.rs/crates/cordic)
- [fixed_trigonometry alternatives](https://crates.io/crates/fixed_trigonometry)

**Terrain and High Ground:**
- [StarCraft 2 High Ground Mechanics | Liquipedia](https://liquipedia.net/starcraft2/High_Ground_and_Low_Ground)
- [Grid-Based Terrain Pathfinding | MDPI](https://www.mdpi.com/2220-9964/13/7/251)
- [Creating Natural Paths on Terrains | Game Developer](https://www.gamedeveloper.com/programming/creating-natural-paths-on-terrains-using-pathfinding)

**Spatial Indexing:**
- [bevy_spatial](https://lib.rs/crates/bevy_spatial)
- [rstar (R*-tree)](https://github.com/georust/rstar)
- [bevy_quadtree](https://docs.rs/bevy_quadtree/latest/bevy_quadtree/)

**Cone AoE:**
- [Geometry Formulas for Game Development | Pink Crow](https://pinkcrow.net/development/geometry-formulas-in-game-development/)
- [Cone Area Calculations | HTML5 Game Devs](https://www.html5gamedevs.com/topic/25947-cone-area-calculations-radius-direction-width/)

**Bevy Fixed Timestep:**
- [Fixed Timestep - Unofficial Bevy Cheat Book](https://bevy-cheatbook.github.io/fundamentals/fixed-timestep.html)
- [Run physics in a fixed timestep | Bevy Examples](https://bevy.org/examples/movement/physics-in-fixed-timestep/)
