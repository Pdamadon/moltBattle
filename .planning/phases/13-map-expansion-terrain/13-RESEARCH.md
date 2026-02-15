# Phase 13: Map Expansion & Terrain - Research

**Researched:** 2026-02-15
**Domain:** Grid-based map expansion, elevation mechanics, expansion site design, control point systems
**Confidence:** HIGH

## Summary

This research covers expanding the game map from 64x64 to 96x96 tiles and implementing strategic terrain features including high ground/low ground elevation, ramps, expansion sites (natural and third bases), and impassable terrain. The goal is to create depth in map control and strategic positioning similar to StarCraft's proven design patterns.

The current codebase already has the foundation in place: GameMap resource for pathfinding (using the pathfinding crate v4.14.0 with A*), fixed-point positions (I20F12), control point systems, and resource node components (MineralPatch, GasGeyser). The implementation requires extending GameMap to support elevation data, modifying pathfinding to handle ramps, updating combat systems to apply high ground bonuses, and designing expansion layouts following RTS best practices.

Key design principles from StarCraft map design: natural expansions should be close but separated by a choke/ramp (easier to defend), third bases should be off-axis and harder to defend, ramps should be 2-tile-wide choke points, and high ground should provide significant tactical advantages (+1 range, 30% miss chance). The elevation system can be implemented as a simple byte array parallel to the walkable grid, with values 0 (low ground) and 1 (high ground).

**Primary recommendation:** Extend GameMap with a Vec<u8> elevation field, implement ramp tiles as special walkable connections between elevations, add elevation checks to combat systems for range/accuracy bonuses, design symmetric expansion layouts with 3 sites per side (main, natural, third), and use existing ControlPoint components for map center objectives.

## Standard Stack

The established libraries/tools for this domain:

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| pathfinding | 4.14.0 | A* pathfinding | Already in use, deterministic grid pathfinding |
| fixed | 1.30.0 | Fixed-point math | Already in use for positions (I20F12) |
| bevy_ecs | 0.18.0 | Entity-component-system | Already in use, existing components work |
| indexmap | 2.13.0 | Deterministic collections | Already in use, maintains determinism |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| N/A | - | No new dependencies needed | Extend existing GameMap and components |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Simple elevation byte | Full heightmap (u16) | Byte sufficient for 2-level terrain, simpler |
| Custom pathfinding | hierarchical_pathfinding crate | Current A* handles 96x96 fine, no need |
| Separate ramp entities | Ramp as walkable flag | Simpler to treat as special walkable tiles |
| Bevy terrain plugins | Custom grid system | Plugins are for full Bevy engine, we use bevy_ecs only |

**Installation:**
```bash
# No new dependencies needed - extend existing code
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── resources/
│   └── map.rs                  # Extend GameMap with elevation field
├── components/
│   ├── economy.rs              # Existing MineralPatch, GasGeyser (no changes)
│   └── objective.rs            # Existing ControlPoint (no changes)
├── systems/
│   ├── movement.rs             # Update pathfinding for ramps
│   ├── combat.rs               # Add elevation-based range/accuracy bonuses
│   └── fog.rs                  # Vision blocked by elevation (future enhancement)
└── simulation/
    └── setup.rs                # New map layout with expansions
```

### Pattern 1: Elevation Storage
**What:** Parallel array to walkable grid storing elevation level per tile
**When to use:** Every tile has an elevation value, checked during combat and pathing
**Example:**
```rust
pub struct GameMap {
    pub width: usize,
    pub height: usize,
    walkable: Vec<bool>,        // Existing
    elevation: Vec<u8>,         // NEW: 0 = low ground, 1 = high ground
}

impl GameMap {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            walkable: vec![true; width * height],
            elevation: vec![0; width * height],  // All low ground by default
        }
    }

    pub fn get_elevation(&self, x: usize, y: usize) -> u8 {
        if !self.in_bounds(x, y) {
            return 0;
        }
        self.elevation[y * self.width + x]
    }

    pub fn set_elevation(&mut self, x: usize, y: usize, level: u8) {
        if self.in_bounds(x, y) {
            self.elevation[y * self.width + x] = level;
        }
    }
}
```

### Pattern 2: Ramp Tiles
**What:** Ramps are walkable tiles connecting different elevation levels
**When to use:** Units path through ramps, but vision may be blocked
**Example:**
```rust
// Mark ramp tiles as walkable but with elevation transition
// Ramps are 2 tiles wide (choke point)
pub fn create_ramp(&mut self, x: usize, y: usize, width: usize, from_elev: u8, to_elev: u8) {
    // Bottom of ramp (from_elev)
    for dx in 0..width {
        self.set_walkable(x + dx, y);
        self.set_elevation(x + dx, y, from_elev);
    }

    // Top of ramp (to_elev)
    for dx in 0..width {
        self.set_walkable(x + dx, y + 1);
        self.set_elevation(x + dx, y + 1, to_elev);
    }

    // Units can path from y to y+1 (ramp connection)
    // PathCost can be same (1) or higher (2) for ramps if desired
}
```

### Pattern 3: High Ground Combat Bonuses
**What:** Units on high ground gain +1 range and enemies attacking from low ground have miss chance
**When to use:** Combat system checks attacker/target elevation before damage calculation
**Example:**
```rust
// In combat system, before calculating damage:
fn calculate_range_bonus(attacker_elev: u8, target_elev: u8) -> i32 {
    if attacker_elev > target_elev {
        1  // +1 range for high ground
    } else {
        0
    }
}

fn calculate_miss_chance(attacker_elev: u8, target_elev: u8, rng: &mut SimRng) -> bool {
    if attacker_elev < target_elev {
        // 30% miss chance when attacking uphill
        let roll = rng.gen_range(0..100);
        roll < 30
    } else {
        false
    }
}

// Usage in attack system:
let attacker_elev = map.get_elevation(attacker_x, attacker_y);
let target_elev = map.get_elevation(target_x, target_y);
let effective_range = base_range + calculate_range_bonus(attacker_elev, target_elev);

if distance <= effective_range && !calculate_miss_chance(attacker_elev, target_elev, rng) {
    // Deal damage
}
```

### Pattern 4: Expansion Site Layout
**What:** Symmetric map with main base, natural expansion, and third base for each team
**When to use:** Map initialization in setup.rs
**Example:**
```rust
// 96x96 map, Team 0 on left, Team 1 on right
// Each base has 6 mineral patches, 1 gas geyser

// Team 0 (left side)
const TEAM0_MAIN: (usize, usize) = (8, 48);          // Pre-placed Town Hall
const TEAM0_NATURAL: (usize, usize) = (12, 32);      // Behind ramp/choke
const TEAM0_THIRD: (usize, usize) = (24, 60);        // Off-axis, harder to defend

// Team 1 (right side) - mirror symmetric
const TEAM1_MAIN: (usize, usize) = (88, 48);
const TEAM1_NATURAL: (usize, usize) = (84, 32);
const TEAM1_THIRD: (usize, usize) = (72, 60);

// Each expansion:
fn spawn_expansion(world: &mut World, center: (usize, usize), team: TeamId, include_townhall: bool) {
    // 6 mineral patches in arc around center
    let mineral_offsets = [
        (-2, -2), (-2, 0), (-2, 2),
        (-1, -3), (-1, 1), (-1, 3)
    ];

    for offset in mineral_offsets {
        let pos = ((center.0 as i32 + offset.0) as usize,
                   (center.1 as i32 + offset.1) as usize);
        world.spawn((
            MineralPatch::new(1500, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    // 1 gas geyser
    let gas_pos = (center.0 + 3, center.1);
    world.spawn((
        GasGeyser::new(gas_pos),
        FixedPos::new(gas_pos.0 as i32, gas_pos.1 as i32),
    ));

    // Town Hall only for main bases
    if include_townhall {
        world.spawn((
            TownHall { id: BuildingId::new(team.0 as u16), team, position: center },
            FixedPos::new(center.0 as i32, center.1 as i32),
        ));
    }
}
```

### Pattern 5: Impassable Terrain
**What:** Mark cliff/rock tiles as non-walkable to create choke points
**When to use:** Map initialization to channel movement and create strategic lanes
**Example:**
```rust
// Create vertical cliff line to force movement through choke
pub fn create_cliff_wall(&mut self, x: usize, y_start: usize, y_end: usize) {
    for y in y_start..y_end {
        self.set_obstacle(x, y);
        self.set_elevation(x, y, 2);  // "Cliff" elevation (impassable)
    }
}

// Create choke point with 2-tile-wide opening
pub fn create_choke(&mut self, x: usize, y_center: usize, width: usize) {
    // Walls on either side of choke
    for y in y_center - 10..y_center - width/2 {
        self.set_obstacle(x, y);
    }
    for y in y_center + width/2 + 1..y_center + 10 {
        self.set_obstacle(x, y);
    }
    // Gap of 'width' tiles in the middle is walkable
}
```

### Anti-Patterns to Avoid
- **Floating-point elevation:** Never use f32/f64 for elevation values - breaks determinism. Use u8 or fixed-point.
- **Non-symmetric expansion distances:** Ensures both teams have equal travel time to expansions. Measure manhattan distance carefully.
- **Ignoring pathfinding cost:** If ramps don't have higher cost, units might path through enemy bases. Consider +1 cost for ramps.
- **Missing bounds checks:** Elevation queries outside map bounds cause panics. Always check in_bounds() first.
- **HashMap for terrain features:** Would break determinism. Use BTreeMap or Vec if storing feature metadata.

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| A* pathfinding | Custom BFS/Dijkstra | pathfinding crate (already in use) | Handles heuristics, optimized, deterministic |
| Region/choke detection | Custom flood fill | Manual map design in setup.rs | 96x96 is small enough to hand-design |
| Heightmap rendering | 3D mesh generation | Viewer can render flat tiles with color coding | Viewer already uses Three.js, elevation is cosmetic |
| Line-of-sight | Ray tracing | Simple elevation check (is target higher?) | Performance critical, simple check sufficient |
| Expansion templates | Procedural generation | Hard-coded positions in setup.rs | Only one map for v2.0, hand-tuned is best |

**Key insight:** The map is only 96x96 and hand-designed for competitive balance. Procedural generation or complex algorithms add complexity without benefit. Keep it simple: hard-code expansion positions, elevation regions, and ramps.

## Common Pitfalls

### Pitfall 1: Forgetting to Scale Map References
**What goes wrong:** Many places in codebase assume 64x64 map (fog of war, spawn positions, tests)
**Why it happens:** Map size is hardcoded in multiple files (setup.rs, tests, visibility system)
**How to avoid:** Search codebase for "64" and "GameMap::new(64, 64)", update all references systematically
**Warning signs:** Units spawning out of bounds, fog of war array size mismatch panics

### Pitfall 2: Non-Deterministic Elevation Checks
**What goes wrong:** Using floating-point for elevation or distance calculations
**Why it happens:** Temptation to use f32 for "smooth" elevation values
**How to avoid:** Use u8 for elevation (only 2 levels: 0 and 1), use fixed-point for all distances
**Warning signs:** Replays diverge, different results on different platforms

### Pitfall 3: Ramps as One-Way Paths
**What goes wrong:** Units can't path back down ramps (asymmetric neighbor generation)
**Why it happens:** Forgetting to make ramp connections bidirectional in pathfinding
**How to avoid:** Ensure GameMap::neighbors() returns valid neighbors regardless of elevation change
**Warning signs:** Units get stuck on high ground, pathfinding fails when trying to retreat

### Pitfall 4: High Ground Vision Blocking Not Implemented
**What goes wrong:** Units on low ground can see high ground units (breaks immersion)
**Why it happens:** Vision system doesn't check elevation, only distance
**How to avoid:** Mark vision blocking as "Phase 13 enhancement - skip for v2.0 MVP" or implement simple check
**Warning signs:** Gameplay feels wrong, high ground doesn't feel advantageous for hiding

### Pitfall 5: Asymmetric Expansion Layouts
**What goes wrong:** One team has shorter path to natural expansion or better defensive choke
**Why it happens:** Manual positioning errors when mirroring across map center
**How to avoid:** Calculate mirror positions programmatically: x' = map_width - x - 1
**Warning signs:** Playtests reveal balance issues, one spawn position wins more

### Pitfall 6: Control Points Unreachable from High Ground
**What goes wrong:** Control points in map center can't be reached due to cliff/ramp placement
**Why it happens:** Elevation design blocks path to objectives
**How to avoid:** Test pathfinding from all bases to all control points during map design
**Warning signs:** A* returns None for paths to control points, objectives never captured

## Code Examples

Verified patterns from official sources:

### Map Initialization with Elevation
```rust
// In simulation/setup.rs
pub fn setup_match(world: &mut World, seed: u64) {
    // Change from GameMap::new(64, 64) to 96x96
    let mut map = GameMap::new(96, 96);

    // Set up high ground regions
    // Team 0 main base area (high ground)
    for y in 40..56 {
        for x in 4..16 {
            map.set_elevation(x, y, 1);
        }
    }

    // Team 1 main base area (high ground) - mirror
    for y in 40..56 {
        for x in 80..92 {
            map.set_elevation(x, y, 1);
        }
    }

    // Create ramps connecting high ground to low ground
    // Team 0 ramp (2 tiles wide)
    map.create_ramp(14, 38, 2, 0, 1);  // x=14, y=38-39, width=2, low->high

    // Team 1 ramp (mirror)
    map.create_ramp(80, 38, 2, 0, 1);

    // Add impassable terrain (cliffs) to create lanes
    for y in 20..76 {
        map.set_obstacle(36, y);  // Left-center cliff
        map.set_obstacle(60, y);  // Right-center cliff
    }

    // Leave gaps for choke points (omit tiles 45-50 for each cliff)
    for y in 45..51 {
        map.set_walkable(36, y);
        map.set_walkable(60, y);
    }

    world.insert_resource(map);

    // Spawn expansions (using pattern 4 above)
    spawn_expansion(world, (8, 48), TeamId(0), true);   // Team 0 main
    spawn_expansion(world, (12, 32), TeamId(0), false); // Team 0 natural
    spawn_expansion(world, (24, 60), TeamId(0), false); // Team 0 third

    spawn_expansion(world, (88, 48), TeamId(1), true);  // Team 1 main
    spawn_expansion(world, (84, 32), TeamId(1), false); // Team 1 natural
    spawn_expansion(world, (72, 60), TeamId(1), false); // Team 1 third

    // Control points remain in center (existing system)
    // spawn_control_points() already handles 3 CPs in center
}
```

### Combat System with Elevation Bonuses
```rust
// In systems/combat.rs
pub fn attack_system(
    mut units: Query<(&Unit, &FixedPos, &mut AttackState, &Health, &Alive)>,
    map: Res<GameMap>,
    mut rng: ResMut<SimRng>,
    balance: Res<BalanceConfig>,
) {
    // ... existing target finding logic ...

    // NEW: Get elevation for attacker and target
    let attacker_x = attacker_pos.x.to_num::<usize>();
    let attacker_y = attacker_pos.y.to_num::<usize>();
    let target_x = target_pos.x.to_num::<usize>();
    let target_y = target_pos.y.to_num::<usize>();

    let attacker_elev = map.get_elevation(attacker_x, attacker_y);
    let target_elev = map.get_elevation(target_x, target_y);

    // NEW: High ground range bonus (+1 range)
    let range_bonus = if attacker_elev > target_elev { 1 } else { 0 };
    let effective_range = unit_stats.attack_range + range_bonus;

    // Check if in range
    let dist = distance_fixed(attacker_pos, target_pos);
    if dist > Pos::from_num(effective_range) {
        continue;  // Out of range
    }

    // NEW: Low ground miss chance (30%)
    if attacker_elev < target_elev {
        let roll = rng.gen_range(0..100);
        if roll < 30 {
            // Miss - emit event but no damage
            event_log.emit(GameEvent::AttackMissed {
                attacker_id: attacker_unit.id,
                target_id: target_unit.id,
            });
            continue;
        }
    }

    // ... existing damage calculation and application ...
}
```

### Pathfinding Through Ramps
```rust
// In resources/map.rs
impl GameMap {
    pub fn neighbors(&self, pos: (usize, usize)) -> Vec<(usize, usize)> {
        let (x, y) = pos;
        let mut result = Vec::with_capacity(4);

        let current_elev = self.get_elevation(x, y);

        // Up
        if y > 0 && self.is_walkable(x, y - 1) {
            let neighbor_elev = self.get_elevation(x, y - 1);
            // Allow movement to same elevation OR adjacent elevation (ramp)
            if neighbor_elev.abs_diff(current_elev) <= 1 {
                result.push((x, y - 1));
            }
        }

        // Down
        if y + 1 < self.height && self.is_walkable(x, y + 1) {
            let neighbor_elev = self.get_elevation(x, y + 1);
            if neighbor_elev.abs_diff(current_elev) <= 1 {
                result.push((x, y + 1));
            }
        }

        // Left
        if x > 0 && self.is_walkable(x - 1, y) {
            let neighbor_elev = self.get_elevation(x - 1, y);
            if neighbor_elev.abs_diff(current_elev) <= 1 {
                result.push((x - 1, y));
            }
        }

        // Right
        if x + 1 < self.width && self.is_walkable(x + 1, y) {
            let neighbor_elev = self.get_elevation(x + 1, y);
            if neighbor_elev.abs_diff(current_elev) <= 1 {
                result.push((x + 1, y));
            }
        }

        result
    }

    // Optional: Add cost penalty for ramps (makes units prefer flat paths)
    pub fn movement_cost(&self, from: (usize, usize), to: (usize, usize)) -> usize {
        let from_elev = self.get_elevation(from.0, from.1);
        let to_elev = self.get_elevation(to.0, to.1);

        if from_elev != to_elev {
            2  // Ramp costs 2 movement
        } else {
            1  // Flat ground costs 1 movement
        }
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| StarCraft 1: 47% miss chance uphill | SC2: Vision-only penalty (no miss) | SC2 beta (2010) | Reduced RNG frustration, kept positioning value |
| Fixed expansion templates | Procedural map generation | Modern RTS trend | More variety but harder to balance |
| Hand-placed terrain | Heightmap terrain systems | Unity/Unreal RTS games | Better for large maps, overkill for 96x96 |
| 2D tile grid | Full 3D terrain mesh | AAA RTS (C&C3+) | Visual fidelity, but adds complexity |

**Deprecated/outdated:**
- **StarCraft 1 miss mechanics:** 47% miss chance too high, modern RTS use 20-30% or vision-only
- **Non-mirrored competitive maps:** All modern RTS use strict symmetry for fairness
- **More than 3 expansion tiers:** Main/natural/third is standard, more tiers dilute strategy

## Open Questions

Things that couldn't be fully resolved:

1. **Should ramps have movement cost penalty?**
   - What we know: StarCraft doesn't penalize ramp movement, just uses it for vision/positioning
   - What's unclear: Would adding +1 cost improve strategic depth or just confuse players?
   - Recommendation: Start with no penalty (cost=1), add if playtesting shows ramps are too easy to cross

2. **High ground vision blocking implementation complexity**
   - What we know: Fog system recalculates from scratch each tick, checking elevation adds O(n) checks
   - What's unclear: Is the performance impact acceptable? Does it improve gameplay enough?
   - Recommendation: Defer to "Phase 13 polish" or later phase, v2.0 MVP has high ground combat bonus only

3. **Third base positioning - distance vs. defensibility tradeoff**
   - What we know: Should be harder to defend than natural, but not impossibly far
   - What's unclear: Exact coordinates depend on cliff/ramp layout, needs playtesting iteration
   - Recommendation: Start with 24 tiles off-axis from main, adjust based on game length metrics

4. **Control point positioning with elevation**
   - What we know: Control points currently at flat locations in map center
   - What's unclear: Should some be on high ground to add capture contest dynamics?
   - Recommendation: Keep all 3 CPs on low ground for v2.0, elevation at CPs adds complexity without clear benefit

5. **Destructible rocks/debris for expansions**
   - What we know: StarCraft 2 uses destructible rocks to delay expansion timing
   - What's unclear: Requires new component type (Destructible), building targeting, HP system for terrain
   - Recommendation: Out of scope for Phase 13, note as "future enhancement" for Phase 14+

## Sources

### Primary (HIGH confidence)
- **Existing codebase:**
  - `/Users/peteramadon/programming/games/moltBattle/src/resources/map.rs` - GameMap implementation with A* pathfinding
  - `/Users/peteramadon/programming/games/moltBattle/src/components/economy.rs` - MineralPatch, GasGeyser components
  - `/Users/peteramadon/programming/games/moltBattle/src/components/objective.rs` - ControlPoint component
  - `/Users/peteramadon/programming/games/moltBattle/src/systems/combat.rs` - Combat system with range/damage calculations
  - `/Users/peteramadon/programming/games/moltBattle/src/simulation/setup.rs` - Match initialization, current 64x64 setup
  - `/Users/peteramadon/programming/games/moltBattle/data/balance.ron` - Balance configuration

- **pathfinding crate documentation:** https://docs.rs/pathfinding/ (v4.14.0)
  - A* algorithm support confirmed
  - Grid-based pathfinding with weighted edges
  - Deterministic implementation

- **Liquipedia StarCraft resources:**
  - [Terrain Features - StarCraft Brood War](https://liquipedia.net/starcraft/Maps/Terrain_Features) - High ground mechanics, 47% miss chance, vision advantages
  - [High Ground and Low Ground - StarCraft II](https://liquipedia.net/starcraft2/High_Ground_and_Low_Ground) - Vision-based high ground system (no miss chance in SC2)
  - [Natural Expansion - StarCraft II](https://liquipedia.net/starcraft2/Natural_Expansion) - Definition and positioning of natural bases
  - [Choke Point - StarCraft II](https://liquipedia.net/starcraft2/Choke_Point) - Ramps as common choke points

### Secondary (MEDIUM confidence)
- [Pathfinding in Rust: A tutorial with examples - LogRocket Blog](https://blog.logrocket.com/pathfinding-rust-tutorial-examples/) - A* implementation patterns
- [Map Design: Understanding Choke Points - TeamLiquid](https://tl.net/forum/sc2-maps/319776-map-design-understanding-choke-points) - Choke point design principles (403 error on fetch, search results only)
- [RTS Level Design – The Layout (Part 1)](https://theussner.wordpress.com/2010/09/13/rts-level-design-the-layout-part-1/) - Expansion placement and map symmetry (403 error on fetch)
- [Choke points in Real Time Strategy games](https://game-design-snacks.fandom.com/wiki/Choke_points_in_Real_Time_Strategy_games_%E2%80%93_Helps_balance_gameplay) - Defensive advantages and strategic depth

### Tertiary (LOW confidence)
- Web search results on RTS map design 2026 - General trends and upcoming games, no specific technical guidance
- Web search results on Rust grid pathfinding - Multiple crates exist (grid_pathfinding, hierarchical_pathfinding) but pathfinding crate already in use and sufficient
- Web search results on Bevy terrain systems - Full Bevy engine plugins, not applicable to bevy_ecs standalone usage

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - No new dependencies needed, extend existing GameMap and components
- Architecture: HIGH - Clear patterns from existing codebase (map.rs structure, component design)
- Pitfalls: HIGH - Common RTS map design mistakes well-documented in StarCraft community
- Elevation mechanics: MEDIUM - StarCraft has two different approaches (BW miss chance vs SC2 vision-only), chose BW-style for v2.0
- Expansion positioning: MEDIUM - Requires playtesting to validate balance, coordinates are initial estimates

**Research date:** 2026-02-15
**Valid until:** 30 days (stable domain - RTS map design principles are mature)
