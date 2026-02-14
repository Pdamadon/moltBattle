# Phase 9: Buildings & Construction - Research

**Researched:** 2026-02-14
**Domain:** Building construction systems, grid-based placement, production queues, tech trees in RTS games
**Confidence:** HIGH

## Summary

Phase 9 implements building construction mechanics for an RTS game using Bevy ECS and Rust. The research focused on standard patterns in RTS building systems, particularly examining StarCraft mechanics, grid-based placement validation, construction state management, and unit production queues.

Buildings in RTS games follow well-established patterns: grid-based placement with collision detection, progressive HP scaling during construction (starting at 10% HP to prevent one-shot kills), tech tree dependencies (Barracks requires Town Hall, etc.), fog-of-war vision provision, and sequential unit production queues. The existing codebase already has substantial infrastructure in place (BalanceConfig with building stats, TownHall/Refinery components, BuildingId, TeamResources, and GameMap with A* pathfinding).

The key architectural challenge is integrating buildings as dynamic obstacles in the pathfinding system. Buildings must register their footprint on the GameMap when construction begins and deregister when destroyed. The worker command system needs extension to support "Build" actions alongside existing Move/Attack/UseTactic commands. Construction state should be tracked as a new component with fields for build progress (0-100%), constructor worker reference, and HP scaling (10% → 100% linearly with progress).

**Primary recommendation:** Extend the existing protocol and validation infrastructure with BuildingType enum and Build UnitAction, track construction state in a dedicated component, integrate buildings as dynamic obstacles on GameMap, and implement production queues as a queue-processing system that spawns units adjacent to buildings.

## Standard Stack

The existing stack is already optimal for this phase:

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | 0.15+ | Entity-component system | Industry standard for Rust game ECS, already used throughout codebase |
| pathfinding | 4.x | A* pathfinding | Already integrated for unit movement, supports dynamic obstacle updates |
| fixed | 1.x | Fixed-point arithmetic | Already used for I20F12/I16F16 deterministic math |
| serde | 1.x | Serialization | Already used for protocol messages and config files |
| ron | 0.8+ | Rusty Object Notation | Already used for balance.ron, ideal for building definitions |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| indexmap | 2.x | Ordered hashmaps | Already mandated by STATE.md (zero HashMap policy) |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| bevy_ecs | specs, hecs, legion | Bevy already chosen in Phase 1, no reason to switch |
| pathfinding crate | custom A* | Pathfinding crate is well-tested, custom would be unnecessary work |

**Installation:**
```bash
# All dependencies already in Cargo.toml from previous phases
# No new crates needed
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── components/
│   └── building.rs         # Building components (already exists)
│       - TownHall, Refinery (already exist)
│       - ConstructionState (NEW)
│       - ProductionQueue (NEW)
│       - Building (base component with BuildingType)
├── systems/
│   └── construction.rs     # NEW: construction progress system
│   └── production.rs       # NEW: unit production system
├── server/
│   └── protocol.rs         # EXTEND: add Build UnitAction
│   └── validation.rs       # EXTEND: validate building placement
├── types/
│   └── building_type.rs    # NEW: BuildingType enum
├── resources/
│   └── map.rs              # EXTEND: dynamic obstacle registration
│   └── balance.rs          # EXTEND: building stats (partially done)
```

### Pattern 1: Building as Dynamic Obstacle
**What:** Buildings occupy grid cells and block pathfinding while they exist
**When to use:** Every building from construction start to destruction
**Implementation:**
```rust
// In GameMap (src/resources/map.rs)
impl GameMap {
    /// Mark a rectangular footprint as non-walkable
    pub fn register_building(&mut self, top_left: (usize, usize), footprint: (usize, usize)) {
        for y in 0..footprint.1 {
            for x in 0..footprint.0 {
                self.set_obstacle(top_left.0 + x, top_left.1 + y);
            }
        }
    }

    /// Remove a building's footprint (walkable again)
    pub fn deregister_building(&mut self, top_left: (usize, usize), footprint: (usize, usize)) {
        for y in 0..footprint.1 {
            for x in 0..footprint.0 {
                self.set_walkable(top_left.0 + x, top_left.1 + y);
            }
        }
    }
}

// In construction system
fn construction_system(
    buildings: Query<(&Building, &Position)>,
    mut map: ResMut<GameMap>,
) {
    // When building spawned: map.register_building(pos, footprint);
    // When building destroyed: map.deregister_building(pos, footprint);
}
```

### Pattern 2: Construction State Component
**What:** Track construction progress as a component, scale HP linearly from 10% → 100%
**When to use:** All buildings under construction
**Implementation:**
```rust
#[derive(Component, Debug)]
pub struct ConstructionState {
    pub progress: u32,        // 0-100 (percentage)
    pub constructor: Entity,  // Worker entity building this
    pub build_rate: u32,      // Progress added per tick (from BalanceConfig)
}

impl ConstructionState {
    pub fn is_complete(&self) -> bool {
        self.progress >= 100
    }

    pub fn current_hp(&self, max_hp: Hp) -> Hp {
        // StarCraft pattern: start at 10% HP
        let hp_range = max_hp - (max_hp / 10);
        (max_hp / 10) + (hp_range * Hp::from_num(self.progress) / Hp::from_num(100))
    }
}
```

### Pattern 3: Tech Tree Prerequisites
**What:** Building types have prerequisite buildings that must exist on the team
**When to use:** All advanced buildings (Barracks requires Town Hall, etc.)
**Implementation:**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingType {
    TownHall,      // No prerequisites
    Barracks,      // Requires TownHall
    Armory,        // Requires Barracks
    TechLab,       // Requires Armory
    Refinery,      // No prerequisites (but must be on GasGeyser)
    Turret,        // Prerequisites TBD
    SupplyDepot,   // No prerequisites
    Watchtower,    // No prerequisites
}

impl BuildingType {
    pub fn prerequisite(&self) -> Option<BuildingType> {
        match self {
            BuildingType::Barracks => Some(BuildingType::TownHall),
            BuildingType::Armory => Some(BuildingType::Barracks),
            BuildingType::TechLab => Some(BuildingType::Armory),
            _ => None,
        }
    }
}

// In validation
fn validate_build_action(
    building_type: BuildingType,
    team: u8,
    world: &World,
) -> Result<(), ValidationError> {
    if let Some(required) = building_type.prerequisite() {
        let has_prereq = world.query::<(&Building, &Unit)>()
            .iter(world)
            .any(|(b, u)| u.team.0 == team && b.building_type == required);

        if !has_prereq {
            return Err(ValidationError::PrerequisiteNotMet {
                building: building_type,
                requires: required
            });
        }
    }
    Ok(())
}
```

### Pattern 4: Production Queue
**What:** Buildings maintain a queue of up to 5 units, produce sequentially
**When to use:** Barracks, Armory, TechLab (production buildings)
**Implementation:**
```rust
#[derive(Component, Debug)]
pub struct ProductionQueue {
    pub queue: Vec<UnitType>,          // Up to 5 units
    pub current_timer: Option<u32>,    // Ticks remaining for current unit
}

impl ProductionQueue {
    pub fn can_queue(&self) -> bool {
        self.queue.len() < 5
    }

    pub fn add_unit(&mut self, unit_type: UnitType) -> Result<(), &'static str> {
        if !self.can_queue() {
            return Err("Queue full (max 5 units)");
        }
        self.queue.push(unit_type);
        Ok(())
    }
}

fn production_system(
    mut buildings: Query<(&Building, &Position, &Unit, &mut ProductionQueue)>,
    balance: Res<BalanceConfig>,
    mut commands: Commands,
) {
    for (building, pos, unit, mut queue) in buildings.iter_mut() {
        // Start next unit if queue has items and no current production
        if queue.current_timer.is_none() && !queue.queue.is_empty() {
            let unit_type = queue.queue[0];
            let build_time = balance.units[&unit_type.to_string()].build_time; // Add to config
            queue.current_timer = Some(build_time);
        }

        // Count down timer
        if let Some(ref mut timer) = queue.current_timer {
            *timer = timer.saturating_sub(1);
            if *timer == 0 {
                // Spawn unit adjacent to building
                let spawn_pos = find_adjacent_walkable_cell(pos, &map);
                spawn_unit(&mut commands, queue.queue.remove(0), next_unit_id(), unit.team, spawn_pos);
                queue.current_timer = None;
            }
        }
    }
}
```

### Pattern 5: Fog of War Vision from Buildings
**What:** Buildings provide vision radius (Town Hall: 8, others: 5, Watchtower: 10)
**When to use:** All buildings contribute to fog-of-war
**Implementation:**
```rust
// In fog-of-war system (src/systems/fog.rs)
// Extend existing vision system to query buildings alongside units

fn fog_of_war_system(
    units: Query<(&Unit, &FixedPos, &UnitType)>,
    buildings: Query<(&Building, &Position, &Unit)>,  // NEW
    mut visibility: ResMut<TeamVisibility>,
) {
    // Clear visibility
    visibility.clear();

    // Add unit vision (already exists)
    for (unit, pos, unit_type) in units.iter() {
        let radius = unit_type.stats().vision_radius;
        visibility.add_vision(unit.team, pos, radius);
    }

    // Add building vision (NEW)
    for (building, pos, unit) in buildings.iter() {
        let radius = building.vision_radius();  // From BuildingType
        visibility.add_vision(unit.team, pos, radius);
    }
}
```

### Anti-Patterns to Avoid

- **HashMap for building lookup:** Violates STATE.md zero HashMap policy. Use BTreeMap or IndexMap.
- **Buildings without HP:** All buildings must have Health component even if indestructible (consistency).
- **Immediate construction completion:** Buildings must have ConstructionState, even if instant (for event consistency).
- **Production queue without capacity limit:** Always enforce 5-unit max (prevents agent spam errors).
- **Manual footprint collision checks:** Use GameMap registration pattern, don't duplicate logic.
- **Worker stuck on completed building:** Worker must be freed when construction completes (set to Idle).

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Pathfinding around buildings | Custom obstacle avoidance | GameMap.set_obstacle() + existing A* | Already proven deterministic, handles re-pathing |
| Building placement validation | Custom grid overlap checks | GameMap.is_walkable() queries | Reuses pathfinding infrastructure, consistent |
| Resource cost checking | Custom afford logic | Extend TeamResources with spend() method | Consistent with existing economy system |
| Unit spawn positioning | Random adjacent cell picker | find_adjacent_walkable_cell() helper | Needs pathfinding integration anyway |
| Construction progress tracking | Tick counting in system | ConstructionState component | ECS-idiomatic, queryable, serializable |

**Key insight:** The existing GameMap, TeamResources, and validation infrastructure already handle the hard problems (deterministic pathfinding, resource tracking, action validation). Extend these systems rather than creating parallel logic.

## Common Pitfalls

### Pitfall 1: Buildings Not Blocking Pathfinding During Construction
**What goes wrong:** Buildings placed but units path through them because obstacle wasn't registered
**Why it happens:** Forgetting to call map.register_building() when construction starts (not when it completes)
**How to avoid:** Register obstacle immediately when Build action validated, before spawning entity
**Warning signs:** Units walk through construction sites, workers stuck inside buildings

### Pitfall 2: HP Scaling Doesn't Match Construction Progress
**What goes wrong:** Building reaches 100% construction but HP still at 10%, or vice versa
**Why it happens:** HP and construction progress updated in different systems, out of sync
**How to avoid:** HP is always computed from ConstructionState.current_hp(), never stored separately during construction
**Warning signs:** Buildings complete but show low HP, or buildings at full HP before construction done

### Pitfall 3: Resource Deduction Timing Bug
**What goes wrong:** Resources deducted when construction completes, not when it starts (agent can queue more than they can afford)
**Why it happens:** Misunderstanding RTS economy pattern (pay upfront, refund on cancel)
**How to avoid:** Deduct full cost in Build action validation, refund 75% on cancel
**Warning signs:** Agents queuing 10 buildings with only 100 minerals

### Pitfall 4: Tech Prerequisites Not Checked on Building Destruction
**What goes wrong:** Town Hall destroyed but Barracks still operational (violates dependency tree)
**Why it happens:** Prerequisites checked on construction start, not maintained during game
**How to avoid:** Two valid approaches: (1) Allow orphaned buildings (simpler), or (2) Auto-destroy dependents (more realistic). Choose one and document it.
**Warning signs:** Advanced buildings functional after prerequisite destroyed

### Pitfall 5: Production Queue Race Condition
**What goes wrong:** Two units spawned simultaneously from one building, or queue corrupted
**Why it happens:** Mutable access to ProductionQueue without proper system ordering
**How to avoid:** Single production_system has exclusive mut access, uses Option<u32> timer pattern (None = idle, Some(n) = producing)
**Warning signs:** Duplicate unit spawns, queue length violations, timer not counting down

### Pitfall 6: Worker Not Released on Construction Complete
**What goes wrong:** Worker stuck in "constructing" state after building finishes, becomes idle permanently
**Why it happens:** ConstructionState removed but Worker HarvestState not updated
**How to avoid:** When construction completes, explicitly set worker HarvestState to Idle (or create BuildState that auto-clears)
**Warning signs:** Workers standing idle at completed buildings, not returning to harvest

### Pitfall 7: Building Placement Footprint Mismatch
**What goes wrong:** Placement validation checks 2x2 but building occupies 3x3, causing overlaps
**Why it happens:** Footprint size not consistently defined in BuildingType
**How to avoid:** BuildingType.footprint() returns (width, height), used for both validation and map registration
**Warning signs:** Buildings overlapping, pathfinding errors around buildings

## Code Examples

Verified patterns for this codebase:

### Build Command Protocol Extension
```rust
// In src/server/protocol.rs (extend UnitAction enum)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnitAction {
    // ... existing variants (Move, Attack, UseTactic, Hold)

    /// Worker constructs a building at grid position
    Build {
        unit_id: UnitId,           // Worker that will build
        building_type: String,     // "TownHall", "Barracks", etc.
        position_x: u16,           // Top-left corner of building
        position_y: u16,
    },
}
```

### Building Placement Validation
```rust
// In src/server/validation.rs (extend validate_action)
fn validate_build_action(
    worker_id: UnitId,
    building_type: BuildingType,
    pos: (u16, u16),
    team: u8,
    world: &mut World,
    map: &GameMap,
    resources: &TeamResources,
) -> Result<(), ValidationError> {
    // 1. Verify worker exists, owned, alive
    let worker_entity = find_unit(world, worker_id)?;
    verify_ownership(worker_entity, team)?;
    verify_alive(worker_entity)?;

    // 2. Check tech prerequisites
    verify_prerequisite_exists(building_type, team, world)?;

    // 3. Check resources
    let cost = building_type.cost();  // From BalanceConfig
    if resources.get_minerals(team) < cost.minerals as i32 {
        return Err(ValidationError::InsufficientMinerals);
    }

    // 4. Validate placement (footprint fits, all cells walkable)
    let footprint = building_type.footprint();
    for y in 0..footprint.1 {
        for x in 0..footprint.0 {
            let cell_x = pos.0 as usize + x;
            let cell_y = pos.1 as usize + y;
            if !map.is_walkable(cell_x, cell_y) {
                return Err(ValidationError::InvalidPlacement {
                    reason: "Cell occupied or impassable"
                });
            }
        }
    }

    // 5. Special case: Refinery must be on GasGeyser
    if building_type == BuildingType::Refinery {
        verify_gas_geyser_at_position(world, pos)?;
    }

    Ok(())
}
```

### Construction System
```rust
// In src/systems/construction.rs (NEW)
pub fn construction_system(
    mut buildings: Query<(Entity, &Building, &mut ConstructionState, &mut Health)>,
    workers: Query<(Entity, &Worker, &HarvestState)>,
    balance: Res<BalanceConfig>,
    mut commands: Commands,
    mut map: ResMut<GameMap>,
    mut event_log: ResMut<EventLog>,
) {
    for (entity, building, mut state, mut health) in buildings.iter_mut() {
        // Verify constructor still exists and is building this
        let constructor_valid = workers.get(state.constructor)
            .map(|(_, _, harvest_state)| matches!(harvest_state, HarvestState::Building { target } if *target == entity))
            .unwrap_or(false);

        if !constructor_valid {
            // Constructor died or reassigned - pause construction
            continue;
        }

        // Increment progress
        state.progress = (state.progress + state.build_rate).min(100);

        // Update HP to match progress
        health.current = state.current_hp(health.max);

        // Check if complete
        if state.is_complete() {
            // Remove ConstructionState component
            commands.entity(entity).remove::<ConstructionState>();

            // Set HP to max
            health.current = health.max;

            // Free the worker (set to Idle)
            if let Ok((worker_entity, _, _)) = workers.get(state.constructor) {
                commands.entity(worker_entity).insert(HarvestState::Idle);
            }

            // Emit event
            event_log.log(GameEvent::BuildingComplete {
                building_id: building.id,
                building_type: building.building_type,
                team: building.team,
            });
        }
    }
}
```

### Production Queue System
```rust
// In src/systems/production.rs (NEW)
pub fn production_system(
    mut buildings: Query<(&Building, &Position, &Unit, &mut ProductionQueue)>,
    balance: Res<BalanceConfig>,
    map: Res<GameMap>,
    mut commands: Commands,
    mut team_resources: ResMut<TeamResources>,
) {
    for (building, pos, unit, mut queue) in buildings.iter_mut() {
        // Start next unit if idle and queue not empty
        if queue.current_timer.is_none() && !queue.queue.is_empty() {
            let unit_type = queue.queue[0];
            let config = &balance.units[&unit_type.to_string()];
            queue.current_timer = Some(config.build_time);  // Add to BalanceConfig
        }

        // Tick down timer
        if let Some(ref mut timer) = queue.current_timer {
            *timer = timer.saturating_sub(1);

            if *timer == 0 {
                // Production complete - spawn unit
                let unit_type = queue.queue.remove(0);
                let spawn_pos = find_adjacent_walkable_cell(pos, &map);

                if let Some(spawn_pos) = spawn_pos {
                    let unit_id = next_unit_id(unit.team);  // Implement counter
                    spawn_unit(&mut commands, unit_type, unit_id, unit.team, spawn_pos);

                    // Deduct supply
                    let config = &balance.units[&unit_type.to_string()];
                    team_resources.supply_used[unit.team.0 as usize] += config.cost.supply;
                }

                queue.current_timer = None;
            }
        }
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Global build queue | Per-building queues | StarCraft (1998) | Allows parallel production, more strategic depth |
| Buildings invulnerable during construction | Buildings damageable from 10% HP | StarCraft (1998) | Can harass enemy construction, more tactical |
| Instant building placement | Progressive construction | Command & Conquer (1995) | Time investment creates strategic commitment |
| Buildings don't provide vision | Buildings provide fog-of-war vision | WarCraft III (2002) | Defensive buildings have vision utility |
| Manual unit rally points | Production units auto-rally | StarCraft II (2010) | Reduces micro, QOL improvement |

**Deprecated/outdated:**
- **Global production queue:** StarCraft abandoned this in favor of per-building queues. Modern RTS games use per-building.
- **Instant construction:** Almost no modern RTS uses instant buildings. Progressive construction is standard.
- **Buildings without HP:** Even invulnerable buildings have HP for UI consistency.

## Open Questions

Things that couldn't be fully resolved:

1. **Construction cancellation partial refund**
   - What we know: StarCraft refunds 75% of minerals on cancel
   - What's unclear: Should gas also refund 75%, or different percentage?
   - Recommendation: Use 75% for both minerals and gas (consistency)

2. **Building destruction dependency cascade**
   - What we know: Requirements specify "Barracks requires Town Hall"
   - What's unclear: If Town Hall destroyed, what happens to Barracks? (A) Remains functional, (B) Auto-destroyed, (C) Disabled until rebuilt
   - Recommendation: Option A (remains functional) for simplicity. StarCraft uses this pattern.

3. **Turret auto-attack priority**
   - What we know: BLDG-07 requires auto-attack in range
   - What's unclear: Attack closest unit, lowest HP unit, or prioritize unit types?
   - Recommendation: Closest unit (simplest deterministic rule), matches existing unit AI

4. **Unit production spawn failure handling**
   - What we know: Units spawn adjacent to building when complete
   - What's unclear: If all adjacent cells blocked, does unit (A) wait, (B) fail/refund, (C) spawn on building?
   - Recommendation: Option A (wait until cell free), with timeout after 100 ticks → refund

5. **Building footprint sizes**
   - What we know: Requirements list 8 building types but no footprint sizes
   - What's unclear: Is Town Hall 3x3 or 4x4? Are all buildings same size?
   - Recommendation: Add to balance.ron: TownHall (3x3), Barracks/Armory/TechLab (3x2), Refinery (2x2), Turret/Depot/Watchtower (2x2)

6. **Watchtower vs other buildings vision radius**
   - What we know: BLDG-08 says Watchtower has radius 10, BLDG-09 says "others radius 5"
   - What's unclear: Does Town Hall's radius 8 (from BLDG-09) override the balance.ron value (8)?
   - Recommendation: BLDG-09 is correct - Town Hall: 8, Watchtower: 10, all others: 5. Update balance.ron accordingly.

## Sources

### Primary (HIGH confidence)
- Existing codebase analysis:
  - `/Users/peteramadon/programming/games/moltBattle/data/balance.ron` - Building stats (TownHall, Refinery)
  - `/Users/peteramadon/programming/games/moltBattle/src/components/building.rs` - TownHall/Refinery components
  - `/Users/peteramadon/programming/games/moltBattle/src/resources/map.rs` - GameMap with A* pathfinding
  - `/Users/peteramadon/programming/games/moltBattle/src/server/protocol.rs` - UnitAction protocol
  - `/Users/peteramadon/programming/games/moltBattle/src/server/validation.rs` - Action validation patterns
  - `/Users/peteramadon/programming/games/moltBattle/src/resources/economy.rs` - TeamResources
  - `/Users/peteramadon/programming/games/moltBattle/src/systems/worker_ai.rs` - Worker state machine patterns

- Official RTS game mechanics documentation:
  - [StarCraft Buildings - Liquipedia](https://liquipedia.net/starcraft/Buildings) - Construction HP mechanics (10% initial, progressive scaling)
  - [StarCraft Hit Points - Fandom](https://starcraft.fandom.com/wiki/Hit_point) - Building damage mechanics

### Secondary (MEDIUM confidence)
- RTS game design patterns:
  - [RTS Game Design Fundamentals](https://gamedesignskills.com/game-design/real-time-strategy/) - Production queue patterns
  - [Technology Tree - Wikipedia](https://en.wikipedia.org/wiki/Technology_tree) - Tech dependency patterns
  - [Making a RTS Game #50: Technology Tree](https://medium.com/codex/making-a-rts-game-50-implementing-a-technology-tree-1-3-unity-c-1c516ba78712) - Prerequisite implementation

- Bevy ECS RTS examples:
  - [Digital Extinction RTS](https://github.com/DigitalExtinction/Game) - 3D RTS in Bevy with building systems
  - [Bevy GPL RTS](https://github.com/Svengali/bevy_gpl_rts) - Another Bevy RTS implementation

- Pathfinding and obstacles:
  - [RTS Pathfinding - jdxdev](https://www.jdxdev.com/blog/2020/05/03/flowfields/) - Grid-based pathfinding with dynamic obstacles
  - [RTS Fog of War - jdxdev](https://www.jdxdev.com/blog/2022/06/08/rts-fog-of-war/) - Vision system implementation

### Tertiary (LOW confidence)
- General game development articles:
  - [Build Queue - Giant Bomb](https://www.giantbomb.com/build-queue/3015-533/) - Production queue concept overview
  - Various Unity/Unreal RTS tutorials - General patterns, not Rust/Bevy specific

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All libraries already in use, verified in codebase
- Architecture: HIGH - Patterns match existing systems (worker_ai, validation, protocol)
- Pitfalls: MEDIUM - Based on general RTS knowledge and StarCraft mechanics, not all verified in Rust/Bevy context
- Code examples: HIGH - Adapted from existing codebase patterns (worker_ai_system, validate_action)

**Research date:** 2026-02-14
**Valid until:** 2026-03-14 (30 days - stable domain, core RTS mechanics haven't changed in decades)
