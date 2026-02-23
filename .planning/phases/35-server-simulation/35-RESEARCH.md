# Phase 35: Server Simulation - Research

**Researched:** 2026-02-22
**Domain:** Deterministic RTS server simulation (unit collision, pathfinding occupancy, auto-attack)
**Confidence:** HIGH

## Summary

Phase 35 adds four server-side simulation features: spatial separation to prevent unit stacking (SIM-01), occupancy-aware A* pathfinding (SIM-02), auto-attack for idle units (SIM-03), and hold-position behavior for auto-attacking units (SIM-04). All four features modify the Rust/Bevy ECS simulation only -- no viewer changes are needed because the viewer already renders whatever positions and attack events the server sends.

The codebase is well-prepared for these changes. The system schedule in `tick.rs` uses explicit `.after()` ordering for deterministic execution. The `combat_system` already sorts entities by `UnitId` for determinism. The `pathfinding` crate's `astar` function already accepts weighted successor costs (currently hardcoded to 1 per step). The `AttackTarget` / `chase_target_system` / `combat_system` pipeline is clean and reusable by auto-attack. The turret auto-attack system in `construction.rs` serves as a direct reference implementation for the nearest-enemy-in-range pattern.

The primary risk is determinism. The `movement_system` does NOT sort entities by UnitId (confirmed by reading the source -- no sort call exists). Collision introduces entity-to-entity interactions in movement, so this must be fixed. All collision resolution must process entities in UnitId order to preserve deterministic replay.

**Primary recommendation:** Build in order: SIM-01 (collision separation) first, SIM-02 (A* occupancy weighting) second, SIM-03/SIM-04 (auto-attack + hold-position) third. Collision is the riskiest and provides the SpatialGrid resource that A* occupancy and auto-attack can reuse.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | 0.18.0 (pinned) | ECS framework for new systems, queries, components | Already in use; provides deterministic single-threaded Schedule |
| fixed | 1.30.0 (pinned) | Fixed-point arithmetic for collision math | Already in use; `I20F12` for FixedPos/Vel/Pos types |
| pathfinding | 4.14.0 (pinned) | A* with weighted successor costs | Already in use; `astar()` accepts `(neighbor, cost)` tuples -- cost is currently 1, needs to vary by occupancy |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| rand / rand_chacha | 0.8 / 0.3 | Deterministic RNG (if needed for collision tiebreaks) | Only if non-deterministic tiebreaks arise in collision |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-rolled spatial hash | `bevy_spatial` crate | bevy_spatial is designed for Bevy App (not headless ECS), adds complexity for a problem that needs ~200 entity pairwise checks in a 96x96 grid |
| Nudge-separation collision | `rapier` / `avian2d` physics engine | Massive overkill; fights deterministic fixed-point math; adds transitive dependencies |
| Tile-reservation model for collision | Circle-circle continuous collision | Tile reservation is simpler and compatible with the existing integer-tile A* system; continuous collision requires inventing new math that doesn't match the grid model |

**Installation:**
```bash
# No new dependencies. Zero additions to Cargo.toml.
```

## Architecture Patterns

### Current System Schedule (tick.rs)
```
fog_system
-> chase_target_system.after(fog_system)
-> movement_system.after(chase_target_system)
-> combat_system.after(movement_system)
-> unit_vs_building_combat_system.after(combat_system)
-> death_system.after(unit_vs_building_combat_system)
-> ... (channeling, resources, buffs, abilities, economy, construction, production, upgrades, win_check)
```

### New System Schedule (after Phase 35)
```
fog_system
-> auto_attack_system.after(fog_system)                    // NEW SIM-03
-> chase_target_system.after(auto_attack_system)
-> movement_system.after(chase_target_system)
-> collision_separation_system.after(movement_system)      // NEW SIM-01
-> combat_system.after(collision_separation_system)
-> unit_vs_building_combat_system.after(combat_system)
-> death_system.after(unit_vs_building_combat_system)
-> ... (rest unchanged)
```

**Why this order:**
- `auto_attack_system` runs BEFORE `chase_target_system` so that auto-acquired targets are immediately picked up by the chase/pathfinding pipeline in the same tick
- `collision_separation_system` runs AFTER `movement_system` so that units first move along their paths, then get nudged apart. This is the standard RTS post-movement separation pattern (simpler and more stable than pre-movement avoidance)
- `combat_system` runs AFTER `collision_separation_system` so that combat range checks use the final separated positions

### Pattern 1: Spatial Hash Grid (SIM-01, SIM-02, SIM-03)
**What:** A per-tick rebuilt spatial hash that buckets alive units by their tile position. Used by collision separation, occupancy-aware pathfinding, and auto-attack target scanning.
**When to use:** Any system that needs to find nearby units efficiently.
**Why a Resource:** Rebuilt once per tick (after fog_system), shared across multiple systems. The 96x96 map with ~100-200 units makes rebuilding trivially cheap (O(n) insert, O(1) lookup per cell).

```rust
// Source: Standard game dev pattern, verified compatible with existing codebase
use bevy_ecs::prelude::{Entity, Resource};
use std::collections::HashMap;

#[derive(Resource)]
pub struct OccupancyGrid {
    /// Map from tile (x, y) to list of entities occupying that tile
    cells: HashMap<(usize, usize), Vec<Entity>>,
}

impl OccupancyGrid {
    pub fn new() -> Self {
        Self { cells: HashMap::new() }
    }

    pub fn clear(&mut self) {
        self.cells.clear();
    }

    pub fn insert(&mut self, tile: (usize, usize), entity: Entity) {
        self.cells.entry(tile).or_default().push(entity);
    }

    /// Count of entities on this tile
    pub fn count_at(&self, tile: (usize, usize)) -> usize {
        self.cells.get(&tile).map_or(0, |v| v.len())
    }

    /// All entities on this tile
    pub fn entities_at(&self, tile: (usize, usize)) -> &[Entity] {
        self.cells.get(&tile).map_or(&[], |v| v.as_slice())
    }
}
```

**Note on HashMap vs BTreeMap:** HashMap is fine for the OccupancyGrid resource itself because it is only used for O(1) lookups -- iteration order of the grid does not affect determinism. All systems that iterate entities must sort by UnitId independently of the grid's internal ordering.

### Pattern 2: Sorted Entity Processing for Determinism
**What:** Every system that creates entity-to-entity interactions must collect entities into a Vec and sort by UnitId before processing.
**When to use:** All four new systems (collision, occupancy rebuild, auto-attack).
**Reference:** `combat_system` (line 136 of combat.rs) already does this:

```rust
// Source: src/systems/combat.rs line 134-136
let mut attacker_list: Vec<_> = attackers.iter_mut().collect();
attacker_list.sort_by_key(|(_, unit, _, _, _, _, _, _, _, _, _, _)| unit.id);
```

The `movement_system` does NOT do this (confirmed by reading source -- no sort). For SIM-01, the collision separation system must sort entities by UnitId. The movement_system itself should also be patched to sort for consistency, though it currently works without sorting because units don't interact during movement.

### Pattern 3: Deferred Command Application
**What:** Collect mutations during iteration, sort by entity/UnitId, then apply via Commands.
**When to use:** Systems that insert/remove components on entities during iteration.
**Reference:** `chase_target_system` already uses this pattern:

```rust
// Source: src/systems/chase.rs lines 61, 212-236
let mut actions: Vec<(u64, ChaseAction)> = Vec::new();
// ... collect actions during iteration ...
actions.sort_by_key(|(key, _)| *key);
for (_key, action) in actions { /* apply via commands */ }
```

Auto-attack should use the same pattern: collect `InsertAttackTarget` actions, sort, apply.

### Anti-Patterns to Avoid

- **A* re-pathing every tick for every unit:** O(n * map_size * log(map_size)) is too expensive. Instead, use occupancy-weighted costs in A* (SIM-02) and only re-path when a unit encounters a blocked tile on its current path (with cooldown).
- **Physics engine for separation:** Rapier/avian2d introduce floating-point non-determinism and massive complexity for a problem solvable with ~50 lines of fixed-point math.
- **Modifying `movement_system` to prevent overlap:** Collision should be a post-movement pass, not integrated into the movement loop. Mixing them makes both harder to reason about and test.
- **Auto-attack checking every tick:** Scan idle units every 5 ticks (0.5s) to avoid excessive entity scanning. Use `TickCounter.current % 5 == 0` guard.
- **Auto-attack using attack_range for acquisition:** Use attack_range directly (since SIM-04 says "no chase"), but only scan visible enemies. Do NOT give auto-attack a larger "aggro range" that triggers pursuit -- SIM-04 explicitly says hold position.
- **Storing occupancy in the walkability grid:** The `GameMap.walkable` grid is for static obstacles (terrain, buildings). Unit occupancy is dynamic and should be a separate `OccupancyGrid` resource that is rebuilt each tick.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| A* pathfinding | Custom A* | `pathfinding::prelude::astar` (already in use) | The crate already supports weighted costs via the `(neighbor, cost)` tuple in the successors closure. Just change `1` to a variable cost based on occupancy. |
| Fixed-point math | f64 approximations | `fixed::types::I20F12` (already in use) | All position/velocity math must use `I20F12` for deterministic cross-platform results. The existing `Pos`, `Vel`, `FixedPos`, `FixedVel` types are correct. |
| Deterministic entity ordering | Assume ECS iteration order is stable | Sort by `UnitId` before processing | Bevy ECS does NOT guarantee iteration order across runs. Every system that creates entity-to-entity interactions must explicitly sort. |

**Key insight:** The existing codebase already has the right patterns for determinism in `combat_system` and `chase_target_system`. The new systems must follow those same patterns -- the risk is forgetting to sort, not lacking the tools to sort.

## Common Pitfalls

### Pitfall 1: Movement System Lacks Entity Sort (MUST FIX)
**What goes wrong:** The `movement_system` iterates `query.iter_mut()` without sorting by UnitId. When collision is added, the order in which units move determines who claims a tile first, which affects collision resolution. Without sorting, the simulation is non-deterministic.
**Why it happens:** The movement system was written before collision existed. Units don't interact during movement currently, so unsorted iteration was harmless.
**How to avoid:** Either (a) sort entities in `movement_system` before iterating, or (b) ensure the `collision_separation_system` operates on final positions and applies deterministic nudges regardless of movement order. Option (b) is sufficient because collision is a post-movement pass where ALL units have already moved, and separation is applied in UnitId order.
**Warning signs:** Replay verification fails sporadically; same seed produces different outcomes.
**Confidence:** HIGH -- verified by reading `movement_system` (no sort) vs `combat_system` (has sort).

### Pitfall 2: Stale A* Paths After Occupancy Changes
**What goes wrong:** `MovementTarget` stores a pre-computed path as `Vec<(usize, usize)>`. If units occupy tiles along this path after it was computed, the moving unit walks into occupied tiles and gets stuck (or worse, stacks on top of other units).
**Why it happens:** The current `assign_movement_target()` computes a path once. The `movement_system` blindly follows `target.path[target.path_index]`. There is no re-pathing mechanism for regular move commands (chase system re-paths, but move commands do not).
**How to avoid:** Add a re-pathing check in `movement_system`: when the next waypoint has high occupancy (>2 units from the OccupancyGrid), trigger a re-path with a cooldown (every 10 ticks max). Use the same weighted A* that SIM-02 introduces.
**Warning signs:** Units stop moving and appear idle despite having a `MovementTarget`; units cluster at chokepoints.
**Confidence:** HIGH -- verified `MovementTarget` stores static path and `movement_system` does not re-path.

### Pitfall 3: Auto-Attack Targeting Dead Units in Same Tick
**What goes wrong:** `combat_system` runs before `death_system`. A unit killed by attacker A still has the `Alive` component when attacker B processes. Auto-attack makes this worse because more units will auto-engage the same target, wasting their cooldowns on a unit that's already at 0 HP.
**Why it happens:** The system schedule is: combat -> death. Within combat, attackers process in UnitId order, but all see `Alive` markers from the start of the tick. HP is updated immediately (mutable query), but `Alive` is only removed by `death_system`.
**How to avoid:** In the auto-attack target selection, skip units with `health.current <= Hp::from_num(0)`. This is a one-line check that prevents wasted attacks. The existing `combat_system` already has this issue but it's less impactful because agent-directed attacks are intentional.
**Warning signs:** Multiple DamageDealt events to the same unit in the same tick; units waste cooldowns.
**Confidence:** HIGH -- verified system schedule in `tick.rs` and combat query filters.

### Pitfall 4: Collision Separation Displacement Too Large
**What goes wrong:** If two units are exactly on the same tile, the separation vector is maximal. Without capping, a unit can be teleported several tiles in a single tick, creating jarring visual movement and potentially landing on unwalkable tiles.
**How to avoid:** Cap the maximum displacement from collision to 0.5 tiles per tick (half a tile). Clamp final positions to walkable tiles. At 10Hz, this produces smooth visible separation over 2-3 ticks.
**Warning signs:** Units visually teleport; units end up inside buildings or off the map edge.
**Confidence:** HIGH -- standard game physics capping pattern.

### Pitfall 5: Auto-Attack Interferes with Agent Commands
**What goes wrong:** An agent issues a Move command to unit A. Before unit A reaches its destination, it passes near an enemy. Auto-attack inserts an `AttackTarget`, which triggers `chase_target_system` to pathfind to the enemy, overwriting the agent's `MovementTarget`.
**How to avoid:** Only auto-attack units that have NEITHER `AttackTarget` NOR `MovementTarget`. A unit with a `MovementTarget` is executing a player command and should not be interrupted by auto-attack. Once the unit arrives (MovementTarget consumed), it becomes idle and auto-attack can trigger.
**Warning signs:** Units stop mid-path to fight random enemies instead of following orders.
**Confidence:** HIGH -- aligns with SIM-04 "hold position" requirement. Auto-attacking units should not move.

### Pitfall 6: OccupancyGrid Includes Dead Units
**What goes wrong:** Dead units (HP <= 0 but not yet despawned by `death_system`) are included in the OccupancyGrid, inflating occupancy counts and causing pathfinding to avoid tiles that are about to be cleared.
**How to avoid:** The OccupancyGrid rebuild query must filter `With<Alive>`. Dead units should not block pathfinding or trigger collision.
**Warning signs:** Units path around empty tiles where a unit just died.
**Confidence:** HIGH -- follows existing pattern of filtering by `Alive` component.

## Code Examples

### SIM-01: Collision Separation System

```rust
// Source: Follows pattern from combat_system (sort by UnitId) and chase_target_system (deferred actions)
pub fn collision_separation_system(
    mut units: Query<(Entity, &Unit, &mut FixedPos), With<Alive>>,
    map: Res<GameMap>,
) {
    // Collect all unit positions sorted by UnitId for determinism
    let mut unit_list: Vec<_> = units.iter_mut().collect();
    unit_list.sort_by_key(|(_, unit, _)| unit.id);

    // Build position snapshot (avoid borrow conflicts during mutation)
    let positions: Vec<(Entity, UnitId, Pos, Pos)> = unit_list.iter()
        .map(|(e, u, p)| (*e, u.id, p.x, p.y))
        .collect();

    // For each pair of units on the same tile, compute separation
    // Group by integer tile for O(n) bucket grouping
    let mut tile_groups: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (idx, (_, _, x, y)) in positions.iter().enumerate() {
        let tile = (x.to_num::<i32>().max(0) as usize, y.to_num::<i32>().max(0) as usize);
        tile_groups.entry(tile).or_default().push(idx);
    }

    // Compute separation displacements
    let mut displacements: Vec<(Pos, Pos)> = vec![(Pos::from_num(0), Pos::from_num(0)); positions.len()];

    for (_, indices) in &tile_groups {
        if indices.len() < 2 { continue; }
        for i in 0..indices.len() {
            for j in (i+1)..indices.len() {
                let idx_a = indices[i];
                let idx_b = indices[j];
                let dx = positions[idx_a].2 - positions[idx_b].2;
                let dy = positions[idx_a].3 - positions[idx_b].3;
                let dist_sq = dx * dx + dy * dy;
                let min_dist = Pos::from_num(0.8); // separation radius
                let min_dist_sq = min_dist * min_dist;

                if dist_sq < min_dist_sq && dist_sq > Pos::from_num(0) {
                    let dist = dist_sq.sqrt();
                    let overlap = min_dist - dist;
                    let half_overlap = overlap / Pos::from_num(2);
                    let nx = dx / dist;
                    let ny = dy / dist;
                    // Push each unit half the overlap distance apart
                    displacements[idx_a].0 += nx * half_overlap;
                    displacements[idx_a].1 += ny * half_overlap;
                    displacements[idx_b].0 -= nx * half_overlap;
                    displacements[idx_b].1 -= ny * half_overlap;
                }
            }
        }
    }

    // Apply displacements (capped) to actual positions
    let max_disp = Pos::from_num(0.5);
    for (idx, (entity, _, _, _)) in positions.iter().enumerate() {
        let (dx, dy) = displacements[idx];
        if dx == Pos::from_num(0) && dy == Pos::from_num(0) { continue; }

        // Clamp displacement magnitude
        let disp_sq = dx * dx + dy * dy;
        let (clamped_dx, clamped_dy) = if disp_sq > max_disp * max_disp {
            let disp = disp_sq.sqrt();
            (dx * max_disp / disp, dy * max_disp / disp)
        } else {
            (dx, dy)
        };

        // Apply to unit's FixedPos (find in query by entity)
        if let Ok((_, _, mut pos)) = units.get_mut(*entity) {
            let new_x = pos.x + clamped_dx;
            let new_y = pos.y + clamped_dy;
            // Only apply if target position is walkable
            let tile_x = new_x.to_num::<i32>().max(0) as usize;
            let tile_y = new_y.to_num::<i32>().max(0) as usize;
            if map.is_walkable(tile_x, tile_y) {
                pos.x = new_x;
                pos.y = new_y;
            }
        }
    }
}
```

**Key design notes:**
- Uses same-tile grouping (not radius-based pairwise), which is simpler and sufficient for a tile grid
- Sorts by UnitId (via sorted `unit_list`) for deterministic ordering
- Caps displacement at 0.5 tiles/tick to prevent teleportation
- Checks walkability before applying displacement to prevent pushing units into obstacles
- Units exactly on top of each other (dist_sq == 0) need special handling: use a deterministic offset based on UnitId difference (not shown above for brevity, but important)

### SIM-02: A* Occupancy-Weighted Costs

```rust
// Source: Extends existing GameMap::find_path in src/resources/map.rs
// The pathfinding crate's astar() already accepts (neighbor, cost) tuples

pub fn find_path_weighted(
    &self,
    start: (usize, usize),
    goal: (usize, usize),
    occupancy: &OccupancyGrid,
) -> Option<(Vec<(usize, usize)>, usize)> {
    if !self.is_walkable(start.0, start.1) || !self.is_walkable(goal.0, goal.1) {
        return None;
    }

    astar(
        &start,
        |&pos| {
            self.neighbors(pos)
                .into_iter()
                .map(|neighbor| {
                    // Base cost = 1
                    // Add penalty for occupied tiles: +5 per unit on that tile
                    let occupants = occupancy.count_at(neighbor);
                    let cost = 1 + occupants * 5;
                    (neighbor, cost)
                })
                .collect::<Vec<_>>()
        },
        |&(x, y)| {
            let dx = if x > goal.0 { x - goal.0 } else { goal.0 - x };
            let dy = if y > goal.1 { y - goal.1 } else { goal.1 - y };
            dx + dy
        },
        |&pos| pos == goal,
    )
}
```

**Key design notes:**
- Does NOT make occupied tiles unwalkable (that would block all paths through clusters)
- Instead, adds a cost penalty proportional to occupancy count
- Penalty of 5 per unit means a tile with 2 units costs 11 vs 1 for empty -- enough to route around but not impassable
- The existing `find_path` method should be kept for backward compatibility; `find_path_weighted` is a new method
- Both `assign_movement_target` and `chase_target_system` should call `find_path_weighted` when an `OccupancyGrid` is available
- The heuristic (Manhattan distance) is still admissible because added costs only increase actual path cost, never decrease it

### SIM-03/SIM-04: Auto-Attack System (Hold Position)

```rust
// Source: Follows pattern from turret_attack_system in construction.rs (nearest enemy in range)
pub fn auto_attack_system(
    mut commands: Commands,
    idle_units: Query<
        (Entity, &Unit, &FixedPos, &AttackState),
        (With<Alive>, Without<AttackTarget>, Without<MovementTarget>),
    >,
    potential_targets: Query<(Entity, &Unit, &FixedPos, &Health), With<Alive>>,
    visibility: Res<TeamVisibility>,
    tick: Res<TickCounter>,
) {
    // Only check every 5 ticks (0.5s at 10Hz) to reduce scan cost
    if tick.current % 5 != 0 {
        return;
    }

    // Collect and sort idle units by UnitId for determinism
    let mut idle_list: Vec<_> = idle_units.iter().collect();
    idle_list.sort_by_key(|(_, unit, _, _)| unit.id);

    // Collect deferred actions
    let mut actions: Vec<(UnitId, Entity, Entity, UnitId)> = Vec::new();

    for (entity, unit, pos, _attack_state) in &idle_list {
        // Skip workers -- they don't auto-attack
        if unit.unit_type == UnitType::Worker {
            continue;
        }

        let team_idx = unit.team.0 as usize;
        let attack_range = unit.unit_type.stats().attack_range;
        let range_sq = attack_range * attack_range;

        // Find nearest visible enemy within attack range
        let mut best_target: Option<(Entity, UnitId, Pos)> = None;

        for (t_entity, t_unit, t_pos, t_health) in potential_targets.iter() {
            // Must be enemy
            if t_unit.team == unit.team { continue; }
            // Must have HP > 0 (Pitfall 3: skip dying units)
            if t_health.current <= Hp::from_num(0) { continue; }
            // Must be in attack range
            let dist_sq = pos.distance_squared(t_pos);
            if dist_sq > range_sq { continue; }
            // Must be visible to this unit's team
            let tx = t_pos.x.to_num::<i32>().max(0) as usize;
            let ty = t_pos.y.to_num::<i32>().max(0) as usize;
            if !visibility.grids[team_idx].is_visible(tx, ty) { continue; }

            // Check if this is the closest target so far
            if let Some((_, _, best_dist)) = best_target {
                if dist_sq < best_dist {
                    best_target = Some((t_entity, t_unit.id, dist_sq));
                }
            } else {
                best_target = Some((t_entity, t_unit.id, dist_sq));
            }
        }

        if let Some((target_entity, target_unit_id, _)) = best_target {
            actions.push((unit.id, *entity, target_entity, target_unit_id));
        }
    }

    // Apply deferred actions (already sorted by attacker UnitId)
    for (_, entity, target_entity, target_unit_id) in actions {
        commands.entity(entity).insert(AttackTarget::Unit {
            target_entity,
            target_unit_id,
        });
        // NOTE: Do NOT insert MovementTarget -- SIM-04 says hold position
    }
}
```

**Key design notes:**
- Query filters `Without<AttackTarget>, Without<MovementTarget>` ensure auto-attack only affects truly idle units (Pitfall 5)
- `Without<MovementTarget>` is critical for SIM-04: auto-attacking units hold position -- they fire at targets in range but do not chase
- Inserts `AttackTarget::Unit` but NOT `MovementTarget` -- this means `chase_target_system` will see the AttackTarget, check if target is in range, and if so, let `combat_system` handle damage. If the target leaves range, `chase_target_system` would normally pathfind to chase, but we need to prevent this
- **Critical SIM-04 implementation detail:** `chase_target_system` currently pathfinds when target is out of range. For auto-acquired targets, we need to either (a) remove `AttackTarget` when target leaves range instead of chasing, or (b) add an `AutoAttack` marker component that tells `chase_target_system` to remove `AttackTarget` instead of pathfinding. Option (b) is cleaner.
- The 5-tick interval (0.5s) prevents excessive scanning while ensuring responsive engagement

### SIM-04: Hold-Position Marker for Auto-Attack

```rust
// New marker component
#[derive(Component)]
pub struct HoldPosition;

// In auto_attack_system: insert both AttackTarget and HoldPosition
commands.entity(entity).insert(AttackTarget::Unit { ... });
commands.entity(entity).insert(HoldPosition);

// In chase_target_system: check for HoldPosition
// When target is out of range AND unit has HoldPosition:
//   -> Remove AttackTarget (stop attacking)
//   -> Remove HoldPosition
// When target is out of range AND unit does NOT have HoldPosition:
//   -> Pathfind to target (existing behavior)
```

This cleanly separates auto-attack behavior from agent-commanded attacks without modifying the agent command pipeline.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| A* with uniform cost 1 | A* with occupancy-weighted costs | Phase 35 | Units route around clusters instead of through them |
| No collision | Post-movement spatial separation | Phase 35 | Units visibly spread out, never permanently stack |
| No auto-attack | Idle units engage nearest visible enemy | Phase 35 | Units respond to threats without agent commands |
| Chase on attack | Hold position for auto-attacks | Phase 35 | Auto-attacking units stay put; agent attacks still chase |

**Deprecated/outdated:**
- Nothing deprecated -- this phase adds new capability on top of existing systems.

## Open Questions

### 1. Separation Radius Value
- **What we know:** Units move at speeds from 0.125 (Tank) to 0.375 (Scout) tiles/tick. A separation radius of 0.8 tiles means two units within 0.8 tiles of each other get pushed apart. The exact value affects visual density of unit groups.
- **What's unclear:** The "right" value depends on how clustered units should look. Too small = units still visually overlap. Too large = units form loose, unrealistic formations.
- **Recommendation:** Start with 0.8 tiles. This is slightly less than 1 full tile, allowing units on adjacent tiles to coexist without separation. Tune after visual testing.

### 2. Exact Zero-Distance Tiebreaking
- **What we know:** When two units are exactly at the same FixedPos (distance = 0), the separation direction is undefined (division by zero in normalization).
- **What's unclear:** How often does this actually occur? Units spawned at the same position? Multiple units pathing to the same exact tile?
- **Recommendation:** When distance is exactly 0, use a deterministic offset based on UnitId: the unit with the lower UnitId gets pushed in the +x direction, the higher in -x. This is arbitrary but deterministic. Use a small fixed nudge (0.1 tiles) rather than a direction-based calculation.

### 3. Interaction Between SIM-04 (Hold Position) and Existing Agent Attack Commands
- **What we know:** Agent Attack commands insert `AttackTarget::Unit` and the chase system handles pursuit. Auto-attack also inserts `AttackTarget::Unit` with a `HoldPosition` marker.
- **What's unclear:** If an agent sends an Attack command to a unit that already has auto-attack's `AttackTarget + HoldPosition`, should the agent command replace the auto-attack target AND remove `HoldPosition`? (Yes -- agent commands should override auto-attack.)
- **Recommendation:** The command processing code (in `server/validation.rs` or `server/orchestrator.rs`) should remove `HoldPosition` when processing an explicit Attack command. This ensures agent commands always take priority.

### 4. Re-Pathing Cooldown for SIM-02
- **What we know:** Units following pre-computed paths may encounter occupied tiles. Re-pathing is needed but expensive if done every tick.
- **What's unclear:** How often should re-pathing trigger? Too frequent = performance concern at 200 units. Too infrequent = units stuck for long durations.
- **Recommendation:** Re-path at most every 10 ticks (1 second). Also add a "stuck" detector: if a unit has a `MovementTarget` but hasn't advanced its `path_index` for 15 ticks, force a re-path. This handles edge cases the occupancy-weighted A* misses.

## Sources

### Primary (HIGH confidence)
- Direct codebase analysis: `src/systems/movement.rs` (no entity sort, A* path following)
- Direct codebase analysis: `src/systems/combat.rs` (entity sort by UnitId, target selection with distance sort)
- Direct codebase analysis: `src/systems/chase.rs` (AttackTarget lifecycle, re-pathing pattern)
- Direct codebase analysis: `src/systems/construction.rs` lines 160-253 (turret_attack_system -- reference auto-attack pattern)
- Direct codebase analysis: `src/resources/map.rs` (A* with `pathfinding::prelude::astar`, neighbors function, cost=1 per step)
- Direct codebase analysis: `src/simulation/tick.rs` (system schedule ordering)
- Direct codebase analysis: `src/components/unit.rs` (UnitStats, AttackTarget enum, MovementTarget, Alive marker)
- Direct codebase analysis: `src/math/position.rs` (FixedPos, I20F12 types)
- Direct codebase analysis: `src/resources/visibility.rs` (TeamVisibility, VisibilityGrid::is_visible)
- Direct codebase analysis: `src/types/ids.rs` (UnitId derives Ord for sorting)
- Prior project research: `.planning/research/ARCHITECTURE.md` (system schedule, collision separation pattern)
- Prior project research: `.planning/research/PITFALLS.md` (13 pitfalls with mitigations)
- Prior project research: `.planning/research/STACK.md` (zero new dependencies confirmed)

### Secondary (MEDIUM confidence)
- pathfinding crate API: `astar()` accepts `impl FnMut(&N) -> impl IntoIterator<Item = (N, C)>` -- C is the cost type, verified compatible with `usize`
- RTS collision patterns (gamedev.net, HowToRTS) -- spatial hash + separation pass is industry standard
- Deterministic RTS patterns (HORU moddb) -- fixed-point math + entity sorting for lockstep determinism

### Tertiary (LOW confidence)
- None -- all findings are grounded in direct codebase analysis or verified prior research

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- zero new dependencies needed, verified against Cargo.toml
- Architecture: HIGH -- system schedule integration points verified by reading tick.rs; new systems follow established patterns from combat.rs and chase.rs
- Pitfalls: HIGH -- all pitfalls verified by reading actual source code (movement has no sort, A* paths are static, combat runs before death)
- Code examples: HIGH -- follow patterns already in use in the codebase; validated against pathfinding crate's `astar` API

**Research date:** 2026-02-22
**Valid until:** Indefinite (server simulation patterns are stable; no external dependencies to age)
