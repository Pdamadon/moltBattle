# RTS Expansion Architecture Integration

**Project:** MoltBots RTS Expansion
**Researched:** 2026-02-14
**Domain:** bevy_ecs architecture for RTS economy, production, and building systems
**Confidence:** HIGH

## Executive Summary

The RTS expansion adds economy (minerals/gas), buildings (8 types), production queues, upgrades, and 5 new unit types to the existing 64x64 tactical battleground. The expansion requires careful integration with the existing bevy_ecs architecture, expanding the map to 96x96, and adding 8+ new systems while preserving determinism.

**Key architectural decisions:**
- New components follow existing patterns (Building mirrors Unit, ProductionQueue as component not resource)
- New systems integrate into existing explicit ordering chain (.after() relationships)
- Map expansion requires GameMap refactor but pathfinding algorithm stays the same
- Balance config should be data-driven (RON/JSON file) not hardcoded
- Build order: Economy foundation → Buildings → Production → Combat updates → Upgrades

**Critical integration points:**
1. GameMap must track dynamic obstacles (buildings block pathfinding)
2. Resource system expands from single Energy resource to Minerals/Gas/Supply tracking
3. Protocol gains 7 new ClientMessage variants, Observe gains buildings/resources/upgrades
4. System ordering adds 8 new systems in dependency chain after existing 12

## Existing Architecture Analysis

### Current Component Structure

```rust
// Units (4 types: Tank, Skirmisher, Disruptor, Scout)
Unit { unit_type, id, team }
Health { current, max }
AttackState { cooldown_remaining }
MovementTarget { path, path_index }
Alive | Dead { respawn_timer }
FixedPos, FixedVel

// Objectives (control points and resource nodes)
ControlPoint { id, position, owner, capture_progress }
ResourceNode { id, position, available, respawn_timer, energy_grant }
Channeling { node_entity, ticks_remaining }

// Fog of War
FogState { visibility_grid: Vec<bool> }
```

### Current Resource Structure

```rust
GameMap { width: 64, height: 64, walkable: Vec<bool> }
MatchState { phase, vp: [u32; 2], winner, win_reason }
TeamEnergy { energy: [Energy; 2] }
TeamVisibility { visibility: [FogState; 2] }
EventLog { events: VecDeque<GameEvent> }
SimRng { rng: ChaCha8Rng }
TickCounter { current: u64 }
MatchConfig { max_ticks, ticks_per_second }
```

### Current System Ordering (12 systems)

```rust
// Explicit .after() chain ensures deterministic execution
fog_system
movement_system.after(fog_system)
combat_system.after(movement_system)
death_system.after(combat_system)
respawn_system.after(death_system)
capture_system.after(respawn_system)
vp_generation_system.after(capture_system)
channeling_system.after(vp_generation_system)
resource_respawn_system.after(channeling_system)
buff_tick_system.after(resource_respawn_system)
cooldown_tick_system.after(buff_tick_system)
win_check_system.after(cooldown_tick_system)
```

**Key observation:** Every system has explicit ordering. No scheduling ambiguities. This MUST be preserved for determinism.

## New Component Architecture

### Building Components

```rust
/// Building component - core identity
#[derive(Component)]
pub struct Building {
    pub building_type: BuildingType,
    pub id: BuildingId,           // New ID type: BuildingId(team, sequence)
    pub team: TeamId,
}

/// Building type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingType {
    TownHall,      // Worker production, mineral drop-off, +10 supply
    Barracks,      // Marines, Marauders, Scouts
    Armory,        // Tanks, Firebats, weapon/armor upgrades
    TechLab,       // Disruptors, Snipers, tech upgrades
    Refinery,      // Gas harvesting (placed on geysers)
    Turret,        // Static defense
    SupplyDepot,   // +10 supply capacity
    Watchtower,    // Vision only
}

/// Building health - mirrors Unit Health
#[derive(Component)]
pub struct BuildingHealth {
    pub current: Hp,
    pub max: Hp,
}

/// Building placement footprint
#[derive(Component)]
pub struct Footprint {
    pub top_left: (usize, usize),   // Grid coordinates
    pub width: usize,                // e.g., 4 for Town Hall (4x4)
    pub height: usize,
}

/// Construction progress
#[derive(Component)]
pub struct UnderConstruction {
    pub builder_entity: Entity,      // Worker building this
    pub ticks_remaining: u32,
    pub total_ticks: u32,           // For HP scaling (starts at 10%, scales to 100%)
}

/// Production queue (per building)
#[derive(Component)]
pub struct ProductionQueue {
    pub queue: VecDeque<UnitType>,  // Up to 5 units queued
    pub current: Option<ProductionInProgress>,
    pub rally_point: Option<(usize, usize)>,
}

#[derive(Debug, Clone)]
pub struct ProductionInProgress {
    pub unit_type: UnitType,
    pub ticks_remaining: u32,
}

/// Research progress
#[derive(Component)]
pub struct ResearchInProgress {
    pub upgrade: UpgradeType,
    pub ticks_remaining: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeType {
    WeaponsLevel1, WeaponsLevel2, WeaponsLevel3,
    ArmorLevel1, ArmorLevel2, ArmorLevel3,
    StimPack, SiegeMode, Cloak, EnhancedOptics,
}
```

**Design rationale:**
- Building mirrors Unit component structure (Building/BuildingHealth vs Unit/Health)
- ProductionQueue is a COMPONENT not a Resource (per-building state, not global)
- UnderConstruction component added during construction, removed on completion
- Footprint component enables dynamic obstacle tracking for pathfinding

### Worker Unit Components

```rust
/// Worker-specific state
#[derive(Component)]
pub struct Worker {
    pub state: WorkerState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerState {
    Idle,
    MovingToResource,
    Harvesting { ticks_remaining: u32 },
    ReturningCargo,
    MovingToBuildSite,
    Constructing,
}

/// Resource cargo (only on workers)
#[derive(Component)]
pub struct Cargo {
    pub resource_type: ResourceType,
    pub amount: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceType {
    Minerals,
    Gas,
}
```

**Design rationale:**
- Worker is a UnitType variant (like Tank, Marine)
- Worker-specific behavior gated by Worker component presence
- Cargo component added/removed dynamically (not all workers carry cargo always)

### Resource Patch Components

```rust
/// Mineral patch (finite resource)
#[derive(Component)]
pub struct MineralPatch {
    pub id: ResourceId,
    pub position: (usize, usize),
    pub remaining: u32,          // Starts at 1500, depletes to 0
    pub harvest_rate: u32,       // 8 minerals per trip
}

/// Gas geyser (requires Refinery building)
#[derive(Component)]
pub struct GasGeyser {
    pub id: ResourceId,
    pub position: (usize, usize),
    pub refinery: Option<Entity>,  // Building entity on this geyser
}

/// Refinery assignment (component on Worker entities)
#[derive(Component)]
pub struct AssignedToRefinery {
    pub refinery_entity: Entity,
    pub geyser_entity: Entity,
}
```

**Design rationale:**
- MineralPatch is finite (removes entity when depleted, forces expansion)
- GasGeyser references Refinery building entity (workers query both)
- Workers assigned to refinery have special component tracking assignment

## New Resource Architecture

### Global Resources Expansion

```rust
/// Team resources (replaces TeamEnergy)
#[derive(Resource)]
pub struct TeamResources {
    pub minerals: [u32; 2],
    pub gas: [u32; 2],
    pub supply_used: [u32; 2],
    pub supply_cap: [u32; 2],
}

impl TeamResources {
    pub fn can_afford(&self, team: u8, cost: &ResourceCost) -> bool {
        let t = team as usize;
        self.minerals[t] >= cost.minerals
            && self.gas[t] >= cost.gas
            && self.supply_used[t] + cost.supply <= self.supply_cap[t]
    }

    pub fn spend(&mut self, team: u8, cost: &ResourceCost) {
        let t = team as usize;
        self.minerals[t] -= cost.minerals;
        self.gas[t] -= cost.gas;
        self.supply_used[t] += cost.supply;
    }

    pub fn refund(&mut self, team: u8, cost: &ResourceCost, percentage: f32) {
        let t = team as usize;
        self.minerals[t] += (cost.minerals as f32 * percentage) as u32;
        self.gas[t] += (cost.gas as f32 * percentage) as u32;
        // Supply not refunded until unit dies
    }
}

/// Upgrade state (global per team)
#[derive(Resource)]
pub struct TeamUpgrades {
    pub weapons_level: [u32; 2],    // 0-3
    pub armor_level: [u32; 2],      // 0-3
    pub stim_pack: [bool; 2],
    pub siege_mode: [bool; 2],
    pub cloak: [bool; 2],
    pub enhanced_optics: [bool; 2],
}

/// Balance configuration (loaded from file, not hardcoded)
#[derive(Resource)]
pub struct BalanceConfig {
    pub units: HashMap<UnitType, UnitBalanceData>,
    pub buildings: HashMap<BuildingType, BuildingBalanceData>,
    pub upgrades: HashMap<UpgradeType, UpgradeBalanceData>,
    pub damage_multipliers: DamageMultiplierTable,
}

pub struct UnitBalanceData {
    pub max_hp: i32,
    pub attack_damage: i32,
    pub armor_base: i32,
    pub armor_class: ArmorClass,
    pub damage_type: DamageType,
    pub move_speed: f64,
    pub attack_range: f64,
    pub attack_cooldown: u32,
    pub vision_radius: u32,
    pub cost: ResourceCost,
    pub build_time: u32,
}

pub struct ResourceCost {
    pub minerals: u32,
    pub gas: u32,
    pub supply: u32,
}
```

**Design rationale:**
- TeamResources centralizes all economy (minerals/gas/supply) instead of separate resources
- TeamUpgrades tracks global unlocks (Stim researched = all Marines can Stim)
- BalanceConfig loaded from file (RON/JSON) for rapid iteration without recompilation
- Damage multipliers table-driven (Light vs Fire = 1.5x, Armored vs Concussive = 1.5x, etc.)

### GameMap Expansion

```rust
/// Expanded map with dynamic obstacles
#[derive(Resource)]
pub struct GameMap {
    width: usize,               // 96 (expanded from 64)
    height: usize,              // 96
    terrain: Vec<TerrainType>,  // Passable, Impassable, HighGround

    // Dynamic obstacle tracking for pathfinding
    buildings: Vec<Option<Entity>>,  // Entity at each cell (for building blocking)

    // Elevation (for high ground advantage)
    elevation: Vec<u8>,         // 0 = low, 1 = high
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainType {
    Passable,
    Impassable,     // Rocky outcrops, cliffs
    HighGround,     // +1 range, 30% miss from low ground
}

impl GameMap {
    /// Check if cell is walkable (static terrain + dynamic buildings)
    pub fn is_walkable(&self, x: usize, y: usize) -> bool {
        if !self.in_bounds(x, y) {
            return false;
        }
        let idx = y * self.width + x;

        // Check static terrain
        if self.terrain[idx] == TerrainType::Impassable {
            return false;
        }

        // Check dynamic obstacles (buildings)
        if self.buildings[idx].is_some() {
            return false;
        }

        true
    }

    /// Reserve footprint for building (mark cells as occupied)
    pub fn place_building(&mut self, footprint: &Footprint, entity: Entity) {
        for y in 0..footprint.height {
            for x in 0..footprint.width {
                let grid_x = footprint.top_left.0 + x;
                let grid_y = footprint.top_left.1 + y;
                if self.in_bounds(grid_x, grid_y) {
                    let idx = grid_y * self.width + grid_x;
                    self.buildings[idx] = Some(entity);
                }
            }
        }
    }

    /// Remove building footprint (mark cells as passable again)
    pub fn remove_building(&mut self, footprint: &Footprint) {
        for y in 0..footprint.height {
            for x in 0..footprint.width {
                let grid_x = footprint.top_left.0 + x;
                let grid_y = footprint.top_left.1 + y;
                if self.in_bounds(grid_x, grid_y) {
                    let idx = grid_y * self.width + grid_x;
                    self.buildings[idx] = None;
                }
            }
        }
    }

    /// Validate building placement (no overlap, not blocking critical paths)
    pub fn can_place_building(&self, footprint: &Footprint) -> bool {
        // Check bounds
        if footprint.top_left.0 + footprint.width > self.width {
            return false;
        }
        if footprint.top_left.1 + footprint.height > self.height {
            return false;
        }

        // Check all cells in footprint are passable
        for y in 0..footprint.height {
            for x in 0..footprint.width {
                let grid_x = footprint.top_left.0 + x;
                let grid_y = footprint.top_left.1 + y;
                if !self.is_walkable(grid_x, grid_y) {
                    return false;
                }
            }
        }

        // TODO: Pathfinding validation (ensure placement doesn't block all paths)
        // This requires expensive A* validation, defer to command validation

        true
    }
}
```

**Design rationale:**
- buildings Vec tracks dynamic obstacles (updated when buildings placed/destroyed)
- Pathfinding queries is_walkable() which checks both terrain AND buildings
- Existing pathfinding algorithm (A*) unchanged, just neighbor generation considers buildings
- Elevation for high ground advantage (PRD specifies +1 range, 30% miss chance)

**Critical pitfall:** Building placement must invalidate cached paths. When a building is placed, any MovementTarget components with paths through that footprint must be recalculated. This is handled by a system that runs after build_system.

## New System Architecture

### System Dependencies and Ordering

The existing 12-system chain must accommodate 8+ new systems. Key insight: new systems integrate at specific dependency points.

```rust
// EXISTING SYSTEMS (preserved)
fog_system
movement_system.after(fog_system)
combat_system.after(movement_system)
death_system.after(combat_system)
// respawn_system REMOVED (no more free respawns in RTS expansion)
capture_system.after(death_system)
vp_generation_system.after(capture_system)
// channeling_system REMOVED (replaced by harvest_system)
// resource_respawn_system REMOVED (replaced by mineral_depletion_system)
buff_tick_system.after(vp_generation_system)
cooldown_tick_system.after(buff_tick_system)

// NEW SYSTEMS (RTS expansion)
harvest_system.after(fog_system)                    // Workers gather minerals/gas
return_cargo_system.after(harvest_system)           // Workers deliver to Town Hall
build_system.after(return_cargo_system)             // Construction progress
produce_system.after(build_system)                  // Unit production progress
research_system.after(produce_system)               // Upgrade research progress
supply_system.after(research_system)                // Update supply caps from buildings
path_invalidation_system.after(build_system)        // Recalc paths blocked by new buildings
mineral_depletion_system.after(harvest_system)      // Remove depleted patches

// MODIFIED SYSTEMS
movement_system.after(path_invalidation_system)     // Needs fresh paths
combat_system.after(movement_system)                // Now uses damage multipliers
death_system.after(combat_system)                   // Now handles building destruction
capture_system.after(death_system)
vp_generation_system.after(capture_system)
buff_tick_system.after(vp_generation_system)
cooldown_tick_system.after(buff_tick_system)
win_check_system.after(cooldown_tick_system)        // Now checks elimination condition
```

**Full ordering chain (17 systems):**

1. fog_system
2. harvest_system
3. return_cargo_system
4. mineral_depletion_system
5. build_system
6. produce_system
7. research_system
8. supply_system
9. path_invalidation_system
10. movement_system
11. combat_system
12. death_system
13. capture_system
14. vp_generation_system
15. buff_tick_system
16. cooldown_tick_system
17. win_check_system

**Design rationale:**
- Economy systems (harvest, return_cargo) run early before movement
- Build/produce/research run before movement (newly spawned units can move same tick)
- Path invalidation runs after building placement but before movement
- Combat/death unchanged in relative order
- No parallel execution (explicit .after() chain maintains determinism)

### harvest_system

```rust
pub fn harvest_system(
    mut workers: Query<(Entity, &Unit, &Worker, &FixedPos, Option<&Cargo>)>,
    mut mineral_patches: Query<(Entity, &mut MineralPatch)>,
    gas_geysers: Query<&GasGeyser>,
    refineries: Query<&Building, With<Refinery>>,
    mut commands: Commands,
    mut events: ResMut<EventLog>,
) {
    for (worker_entity, unit, worker, pos, cargo) in workers.iter_mut() {
        match worker.state {
            WorkerState::Harvesting { ticks_remaining } => {
                if ticks_remaining == 0 {
                    // Harvesting complete - add Cargo component
                    // Find nearest resource and determine type
                    // ...
                    commands.entity(worker_entity).insert(Cargo {
                        resource_type: ResourceType::Minerals,
                        amount: 8,
                    });

                    // Transition to ReturningCargo state
                    commands.entity(worker_entity).insert(Worker {
                        state: WorkerState::ReturningCargo,
                    });

                    events.emit(GameEvent::HarvestCompleted { ... });
                } else {
                    // Decrement timer
                    commands.entity(worker_entity).insert(Worker {
                        state: WorkerState::Harvesting {
                            ticks_remaining: ticks_remaining - 1,
                        },
                    });
                }
            }
            _ => {}
        }
    }
}
```

**Design rationale:**
- Workers with Harvesting state decrement timer
- On completion, Cargo component added (not part of Worker - dynamically added)
- State transitions via component replacement (leverages ECS change detection)

### return_cargo_system

```rust
pub fn return_cargo_system(
    mut workers: Query<(Entity, &Unit, &Worker, &FixedPos, &Cargo)>,
    town_halls: Query<(&Building, &Footprint)>,
    mut team_resources: ResMut<TeamResources>,
    mut commands: Commands,
) {
    for (worker_entity, unit, worker, pos, cargo) in workers.iter_mut() {
        if worker.state == WorkerState::ReturningCargo {
            // Check if adjacent to Town Hall
            let nearest_th = find_nearest_town_hall(pos, unit.team, &town_halls);
            if let Some((th_entity, footprint)) = nearest_th {
                if is_adjacent_to_footprint(pos, footprint) {
                    // Deposit cargo
                    match cargo.resource_type {
                        ResourceType::Minerals => {
                            team_resources.minerals[unit.team.0 as usize] += cargo.amount;
                        }
                        ResourceType::Gas => {
                            team_resources.gas[unit.team.0 as usize] += cargo.amount;
                        }
                    }

                    // Remove Cargo component
                    commands.entity(worker_entity).remove::<Cargo>();

                    // Transition to Idle (command handler will send back to harvest)
                    commands.entity(worker_entity).insert(Worker {
                        state: WorkerState::Idle,
                    });
                }
            }
        }
    }
}
```

**Design rationale:**
- Workers pathfind to Town Hall using existing movement_system
- return_cargo_system only triggers deposit when adjacent
- Cargo removed after deposit (worker is "empty" again)

### build_system

```rust
pub fn build_system(
    mut buildings: Query<(Entity, &Building, &mut BuildingHealth, &mut UnderConstruction)>,
    mut commands: Commands,
    mut map: ResMut<GameMap>,
    balance: Res<BalanceConfig>,
) {
    for (entity, building, mut health, mut construction) in buildings.iter_mut() {
        construction.ticks_remaining -= 1;

        // Scale HP from 10% to 100% as construction progresses
        let progress = 1.0 - (construction.ticks_remaining as f32 / construction.total_ticks as f32);
        let target_hp_ratio = 0.1 + (progress * 0.9);  // 10% -> 100%
        health.current = Hp::from_num(health.max.to_num::<f64>() * target_hp_ratio as f64);

        if construction.ticks_remaining == 0 {
            // Construction complete
            commands.entity(entity).remove::<UnderConstruction>();

            // Release worker
            commands.entity(construction.builder_entity).insert(Worker {
                state: WorkerState::Idle,
            });

            // If Refinery, link to geyser
            if building.building_type == BuildingType::Refinery {
                // Query geyser at this position and set refinery link
                // ...
            }

            events.emit(GameEvent::BuildingCompleted { ... });
        }
    }
}
```

**Design rationale:**
- Buildings exist in World immediately when placed (with UnderConstruction component)
- HP scales from 10% to 100% as construction progresses (can be attacked during construction)
- Worker entity referenced in UnderConstruction (freed on completion/cancel)

### produce_system

```rust
pub fn produce_system(
    mut buildings: Query<(Entity, &Building, &Footprint, &mut ProductionQueue)>,
    mut commands: Commands,
    team_resources: Res<TeamResources>,
    balance: Res<BalanceConfig>,
    map: Res<GameMap>,
) {
    for (building_entity, building, footprint, mut queue) in buildings.iter_mut() {
        if let Some(ref mut current) = queue.current {
            current.ticks_remaining -= 1;

            if current.ticks_remaining == 0 {
                // Production complete - spawn unit
                let spawn_pos = find_spawn_position(footprint, queue.rally_point, &map);

                spawn_unit(
                    &mut commands,
                    current.unit_type,
                    UnitId::new(building.team.0, next_unit_sequence()),
                    building.team,
                    FixedPos::new(spawn_pos.0, spawn_pos.1),
                );

                events.emit(GameEvent::UnitProduced { ... });

                // Move to next in queue
                queue.current = queue.queue.pop_front().map(|unit_type| {
                    ProductionInProgress {
                        unit_type,
                        ticks_remaining: balance.units[&unit_type].build_time,
                    }
                });
            }
        } else if !queue.queue.is_empty() {
            // Start next production
            let unit_type = queue.queue.pop_front().unwrap();
            queue.current = Some(ProductionInProgress {
                unit_type,
                ticks_remaining: balance.units[&unit_type].build_time,
            });
        }
    }
}
```

**Design rationale:**
- ProductionQueue.current tracks in-progress unit (None = idle building)
- Units spawn adjacent to building when complete (rally point if set)
- Queue automatically advances (no explicit "start next" command needed)

### research_system

```rust
pub fn research_system(
    mut buildings: Query<(Entity, &Building, &mut ResearchInProgress)>,
    mut team_upgrades: ResMut<TeamUpgrades>,
    mut commands: Commands,
) {
    for (entity, building, mut research) in buildings.iter_mut() {
        research.ticks_remaining -= 1;

        if research.ticks_remaining == 0 {
            // Research complete - apply upgrade globally
            let team = building.team.0 as usize;
            match research.upgrade {
                UpgradeType::WeaponsLevel1 => team_upgrades.weapons_level[team] = 1,
                UpgradeType::ArmorLevel1 => team_upgrades.armor_level[team] = 1,
                UpgradeType::StimPack => team_upgrades.stim_pack[team] = true,
                // ... etc
            }

            // Remove ResearchInProgress component
            commands.entity(entity).remove::<ResearchInProgress>();

            events.emit(GameEvent::UpgradeCompleted { ... });
        }
    }
}
```

**Design rationale:**
- ResearchInProgress component on building (like UnderConstruction)
- Upgrades apply to TeamUpgrades resource (global effect)
- Combat system queries TeamUpgrades to apply damage/armor bonuses

## Protocol Integration

### New ClientMessage Variants

```rust
pub enum ClientMessage {
    // EXISTING (preserved)
    Register { agent_name: String, version: String },
    Queue {},
    Action { tick: u64, actions: Vec<UnitAction> },
    Disconnect { reason: String },
}

pub enum UnitAction {
    // EXISTING (preserved)
    Move { unit_id: UnitId, target_x: u16, target_y: u16 },
    Attack { unit_id: UnitId, target_id: UnitId },
    UseTactic { unit_id: UnitId, tactic: String, target_x: u16, target_y: u16 },
    Hold { unit_id: UnitId },

    // NEW: Building and economy
    Build {
        unit_id: UnitId,           // Worker ID
        building_type: String,     // "TownHall", "Barracks", etc.
        position: [u16; 2],        // Top-left corner of footprint
    },
    Produce {
        building_id: BuildingId,
        unit_type: String,         // "Marine", "Tank", etc.
    },
    CancelProduction {
        building_id: BuildingId,
    },
    Research {
        building_id: BuildingId,
        upgrade: String,           // "WeaponsLevel1", "StimPack", etc.
    },
    Gather {
        unit_id: UnitId,           // Worker ID
        resource_id: ResourceId,   // Mineral patch or geyser
    },
    ReturnCargo {
        unit_id: UnitId,           // Worker ID (explicit return command)
    },
    Rally {
        building_id: BuildingId,
        target: [u16; 2],          // Rally point for produced units
    },
    AttackBuilding {
        unit_id: UnitId,
        building_id: BuildingId,
    },
    CancelConstruction {
        building_id: BuildingId,   // Cancel building under construction
    },
    Surrender {},
}
```

### Updated Observe Format

```rust
pub struct ServerMessage {
    // ...
    Observe {
        tick: u64,

        // Resources (NEW)
        resources: ResourceSnapshot,

        // Units (EXISTING - structure unchanged)
        units: Vec<UnitSnapshot>,

        // Buildings (NEW)
        buildings: Vec<BuildingSnapshot>,
        enemy_buildings: Vec<EnemyBuildingSnapshot>,

        // Resource patches (NEW)
        mineral_patches: Vec<MineralPatchSnapshot>,
        gas_geysers: Vec<GasGeyserSnapshot>,

        // Control points (EXISTING - preserved)
        control_points: Vec<ControlPointSnapshot>,

        // VP (EXISTING - preserved)
        vp: [u32; 2],

        // Upgrades (NEW)
        upgrades: UpgradeSnapshot,

        // Events (EXISTING - expanded event types)
        events: Vec<EventSnapshot>,
    },
}

pub struct ResourceSnapshot {
    pub minerals: u32,
    pub gas: u32,
    pub supply_used: u32,
    pub supply_cap: u32,
}

pub struct BuildingSnapshot {
    pub building_id: BuildingId,
    pub building_type: String,
    pub team: u8,
    pub x: u16,
    pub y: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub status: String,                   // "idle", "producing", "researching", "constructing"
    pub production_queue: Vec<String>,    // ["Marine", "Marine", "Marauder"]
    pub research: Option<String>,         // "WeaponsLevel1" or null
    pub rally_point: Option<[u16; 2]>,
    pub construction_progress: Option<f32>, // 0.0-1.0 if UnderConstruction
}

pub struct EnemyBuildingSnapshot {
    pub building_id: BuildingId,
    pub building_type: String,  // Visible if in fog
    pub team: u8,
    pub x: u16,
    pub y: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub status: String,         // Limited info: "idle" or "busy"
    // No queue/research details (fog of war)
}

pub struct MineralPatchSnapshot {
    pub id: ResourceId,
    pub x: u16,
    pub y: u16,
    pub remaining: u32,         // Visible to owning team only
}

pub struct GasGeyserSnapshot {
    pub id: ResourceId,
    pub x: u16,
    pub y: u16,
    pub has_refinery: bool,
    pub refinery_team: Option<u8>,
}

pub struct UpgradeSnapshot {
    pub weapons_level: u32,
    pub armor_level: u32,
    pub stim_pack: bool,
    pub siege_mode: bool,
    pub cloak: bool,
    pub enhanced_optics: bool,
}
```

**Design rationale:**
- Observation structure preserves existing fields (units, control_points, vp, events)
- New fields added as top-level keys (resources, buildings, upgrades)
- Enemy buildings have limited info (no production queue visible - fog of war)
- Mineral patches show remaining amount only if in vision (scouting intel)

## Data Flow Changes

### Command Processing Flow (Existing)

```
Client sends Action → Orchestrator collects → Validation → Apply to World
```

**Existing validation:**
- Unit exists, is alive, belongs to team
- Target in range, is enemy
- Ability off cooldown, team has energy

### Command Processing Flow (RTS Expansion)

```
Client sends Action → Orchestrator collects → Validation → Apply to World
```

**New validation requirements:**

| Action | Validation |
|--------|------------|
| Build | Unit is Worker, team has resources, position is valid (can_place_building), not overlapping |
| Produce | Building exists, team owns, has capacity (<5 queue), team has resources, building can produce this unit |
| Research | Building exists, team owns, not already researching, prerequisite met (e.g., WeaponsLevel2 requires Level1) |
| Gather | Unit is Worker, resource exists and not depleted |
| AttackBuilding | Unit can attack, building in range, is enemy building |

**Critical validation:** Building placement must not block all pathfinding routes. Simple check: verify at least one path exists from each team's main base to center of map after placement. This is expensive (A* validation) but necessary to prevent griefing.

### Observation Generation Flow

**Existing:** Query units, filter by fog, serialize to UnitSnapshot

**New:** Query buildings, mineral patches, geysers, filter by fog, serialize

```rust
pub fn generate_observation(
    world: &World,
    team: u8,
    tick: u64,
) -> ServerMessage {
    // EXISTING: Query units in vision
    let units = query_visible_units(world, team);

    // NEW: Query buildings (own + enemy in vision)
    let buildings = query_own_buildings(world, team);
    let enemy_buildings = query_visible_enemy_buildings(world, team);

    // NEW: Query resources (mineral patches + geysers)
    let mineral_patches = query_visible_mineral_patches(world, team);
    let gas_geysers = query_visible_gas_geysers(world, team);

    // NEW: Team resources
    let team_resources = world.resource::<TeamResources>();
    let resources = ResourceSnapshot {
        minerals: team_resources.minerals[team as usize],
        gas: team_resources.gas[team as usize],
        supply_used: team_resources.supply_used[team as usize],
        supply_cap: team_resources.supply_cap[team as usize],
    };

    // NEW: Upgrades
    let team_upgrades = world.resource::<TeamUpgrades>();
    let upgrades = UpgradeSnapshot {
        weapons_level: team_upgrades.weapons_level[team as usize],
        armor_level: team_upgrades.armor_level[team as usize],
        stim_pack: team_upgrades.stim_pack[team as usize],
        // ... etc
    };

    // EXISTING: Control points, VP, events
    let control_points = query_control_points(world);
    let match_state = world.resource::<MatchState>();
    let events = filter_events_for_team(world.resource::<EventLog>(), team);

    ServerMessage::Observe {
        tick,
        resources,
        units,
        buildings,
        enemy_buildings,
        mineral_patches,
        gas_geysers,
        control_points,
        vp: match_state.vp,
        upgrades,
        events,
    }
}
```

**Design rationale:**
- Observation generation is sequential (no parallelism - determinism)
- Fog filtering applies to buildings and resources (same as units)
- Own buildings always visible (even outside fog)
- Enemy buildings only visible in fog (limited info: type, HP, "busy" status)

## Map Expansion Strategy

### Current Map: 64x64

```
Control Points: (32, 20), (32, 32), (32, 44)
Resource Nodes: (12, 16), (52, 16), (12, 48), (52, 48)
```

### New Map: 96x96

```
Team 0 Base:     (8, 48)     - Town Hall, 6 minerals, 1 geyser
Team 0 Natural:  (30, 48)    - 6 minerals, 1 geyser
Center:          (48, 48)    - 3 control points (vertically stacked)
Team 1 Natural:  (66, 48)    - 6 minerals, 1 geyser
Team 1 Base:     (88, 48)    - Town Hall, 6 minerals, 1 geyser
Third Expansion: (30, 20), (66, 76)  - Off-axis, harder to defend
```

**Migration strategy:**

1. Change GameMap::new(64, 64) → GameMap::new(96, 96)
2. Update spawn positions in setup_match()
3. Add terrain types (passable, impassable, high ground)
4. Add mineral patches and geysers as entities
5. Pre-place Town Halls at (8, 48) and (88, 48)
6. Update existing tests (paths, vision)

**No pathfinding algorithm changes needed.** A* works identically on 96x96 vs 64x64. Neighbor generation is grid-size agnostic.

## Balance Config Strategy

### Hardcoded vs Data-Driven

**Current approach:** Unit stats hardcoded in UnitType::stats()

```rust
UnitType::Tank => UnitStats {
    max_health: Hp::from_num(200),
    move_speed: Vel::from_num(0.3),
    attack_damage: Dmg::from_num(25),
    // ... etc
}
```

**Problem:** Every balance change requires recompilation. Iteration is slow.

**Recommended approach:** Load balance config from RON file at startup

```rust
// balance.ron
(
    units: {
        Marine: (
            max_hp: 60,
            attack_damage: 8,
            armor_base: 0,
            armor_class: Light,
            damage_type: Normal,
            move_speed: 0.5,
            attack_range: 5.0,
            attack_cooldown: 6,
            vision_radius: 6,
            cost: (minerals: 50, gas: 0, supply: 1),
            build_time: 120,  // 12 seconds at 10Hz
        ),
        Tank: (
            max_hp: 200,
            attack_damage: 25,
            armor_base: 2,
            armor_class: Armored,
            damage_type: Explosive,
            move_speed: 0.3,
            attack_range: 4.0,
            attack_cooldown: 15,
            vision_radius: 5,
            cost: (minerals: 150, gas: 50, supply: 3),
            build_time: 250,
        ),
        // ... all 9 unit types
    },
    buildings: {
        TownHall: (
            max_hp: 1500,
            footprint: (width: 4, height: 4),
            cost: (minerals: 400, gas: 0),
            build_time: 600,
            supply_provided: 10,
            vision_radius: 8,
        ),
        // ... all 8 building types
    },
    damage_multipliers: {
        (Normal, Light): 1.0,
        (Normal, Armored): 1.0,
        (Normal, Structure): 1.0,
        (Concussive, Light): 0.5,
        (Concussive, Armored): 1.5,
        (Concussive, Structure): 0.75,
        (Explosive, Light): 1.25,
        (Explosive, Armored): 0.75,
        (Explosive, Structure): 1.5,
        (Fire, Light): 1.5,
        (Fire, Armored): 0.75,
        (Fire, Structure): 1.0,
        (Piercing, Light): 1.0,
        (Piercing, Armored): 0.5,
        (Piercing, Structure): 0.5,
    },
)
```

**Load at startup:**

```rust
use serde::Deserialize;
use ron::de::from_reader;

pub fn load_balance_config(path: &str) -> BalanceConfig {
    let file = std::fs::File::open(path).expect("Failed to open balance.ron");
    from_reader(file).expect("Failed to parse balance.ron")
}

// In setup
world.insert_resource(load_balance_config("config/balance.ron"));
```

**Benefits:**
- Balance iteration without recompilation
- Version control tracks balance changes
- Easy A/B testing (swap config files)
- Tournaments can freeze config versions

**Recommendation:** Use RON (Rusty Object Notation) not JSON. RON supports comments, trailing commas, and Rust types natively.

## Suggested Build Order

### Phase Dependencies

```
1. Economy Foundation
   ├─ MineralPatch component
   ├─ GasGeyser component
   ├─ Worker unit type
   ├─ Cargo component
   ├─ TeamResources resource
   ├─ harvest_system
   └─ return_cargo_system

2. Buildings (Core)
   ├─ Building component
   ├─ BuildingHealth component
   ├─ Footprint component
   ├─ UnderConstruction component
   ├─ GameMap.place_building() / remove_building()
   ├─ build_system
   └─ TownHall, Refinery, SupplyDepot types

3. Production System
   ├─ ProductionQueue component
   ├─ produce_system
   ├─ supply_system
   └─ Barracks building type

4. New Unit Types
   ├─ Marine, Marauder, Scout (Barracks units)
   ├─ Update combat_system for new unit stats
   └─ Remove respawn_system (no free respawns)

5. Advanced Buildings
   ├─ Armory building type (Tank, Firebat)
   ├─ TechLab building type (Disruptor, Sniper)
   ├─ Turret, Watchtower building types
   └─ All 9 unit types implemented

6. Combat Overhaul
   ├─ ArmorClass and DamageType enums
   ├─ DamageMultiplierTable
   ├─ Update combat_system to apply multipliers
   ├─ Armor reduction formula
   └─ Splash damage (Tank siege, Firebat cone)

7. Upgrade System
   ├─ ResearchInProgress component
   ├─ TeamUpgrades resource
   ├─ research_system
   ├─ UpgradeType enum (10 upgrades)
   └─ Combat system queries TeamUpgrades

8. Map Expansion
   ├─ GameMap 96x96
   ├─ Terrain types (Passable, Impassable, HighGround)
   ├─ Elevation grid
   ├─ Spawn mineral patches and geysers
   └─ Update control point positions

9. Protocol Update
   ├─ New ClientMessage variants (Build, Produce, etc.)
   ├─ Updated Observe format
   ├─ Validation for new actions
   └─ Updated Python agent SDK

10. Balance Config
    ├─ BalanceConfig resource
    ├─ balance.ron file
    ├─ Load at startup
    └─ Update all systems to query BalanceConfig
```

**Critical ordering rationale:**

- **Economy before production:** Can't produce units without resources to pay costs
- **Production before new units:** Production system must exist to spawn Marines/Tanks
- **Buildings before production:** Can't have production without buildings
- **Combat overhaul after unit types:** Needs all units implemented to test multipliers
- **Upgrades after combat:** Upgrades modify damage/armor in combat system
- **Map expansion late:** Works with 64x64 until ready to test expansions
- **Protocol update throughout:** Each phase adds new messages incrementally

**Recommended milestone breaks:**

- **Milestone 1:** Economy + Buildings (Phases 1-3) — Workers can harvest, build Town Halls
- **Milestone 2:** Production + Units (Phases 4-5) — Barracks produces Marines
- **Milestone 3:** Combat + Upgrades (Phases 6-7) — Full unit roster, damage types, research
- **Milestone 4:** Polish (Phases 8-10) — Larger map, final protocol, balance config

## Critical Integration Pitfalls

### 1. Path Invalidation on Building Placement

**Problem:** When a building is placed, existing MovementTarget components may have paths that cross the new obstacle. Units will pathfind into the building and get stuck.

**Solution:** path_invalidation_system runs after build_system

```rust
pub fn path_invalidation_system(
    mut units: Query<(Entity, &FixedPos, Option<&mut MovementTarget>)>,
    buildings: Query<&Footprint, Changed<Building>>,  // Only new buildings this tick
    map: Res<GameMap>,
    mut commands: Commands,
) {
    for footprint in buildings.iter() {
        // Check all units with active paths
        for (entity, pos, target) in units.iter_mut() {
            if let Some(mut target) = target {
                // Does path intersect footprint?
                let intersects = target.path.iter().any(|&(x, y)| {
                    x >= footprint.top_left.0 && x < footprint.top_left.0 + footprint.width &&
                    y >= footprint.top_left.1 && y < footprint.top_left.1 + footprint.height
                });

                if intersects {
                    // Recalculate path
                    let goal = target.path.last().copied().unwrap();
                    if let Some((new_path, _)) = map.find_path((pos.x as usize, pos.y as usize), goal) {
                        target.path = new_path;
                        target.path_index = 0;
                    } else {
                        // No path possible - clear target
                        commands.entity(entity).remove::<MovementTarget>();
                    }
                }
            }
        }
    }
}
```

**Why this matters:** Without invalidation, units become stuck. With invalidation, units reroute around new obstacles automatically.

### 2. Supply Blocking Production

**Problem:** If supply cap is full, production should pause but not cancel. When supply frees up (unit dies), production should resume.

**Solution:** produce_system checks supply BEFORE starting production

```rust
// In produce_system
if queue.current.is_none() && !queue.queue.is_empty() {
    let unit_type = queue.queue.front().unwrap();
    let cost = balance.units[unit_type].cost;

    // Check supply before starting production
    if team_resources.supply_used[team] + cost.supply <= team_resources.supply_cap[team] {
        // Start production
        queue.current = Some(ProductionInProgress {
            unit_type: queue.queue.pop_front().unwrap(),
            ticks_remaining: balance.units[unit_type].build_time,
        });

        // Reserve supply immediately (so concurrent production doesn't double-count)
        team_resources.supply_used[team] += cost.supply;
    } else {
        // Supply blocked - building idles, unit stays in queue
    }
}
```

**Why this matters:** Prevents "supply blocked forever" bug where production starts, consumes resources, then gets stuck when unit can't spawn.

### 3. Building Destruction During Construction

**Problem:** If a building under construction is destroyed, the worker is freed but the building footprint remains blocked.

**Solution:** death_system handles building destruction

```rust
pub fn death_system(
    mut buildings: Query<(Entity, &Building, &BuildingHealth, &Footprint, Option<&UnderConstruction>)>,
    mut commands: Commands,
    mut map: ResMut<GameMap>,
) {
    for (entity, building, health, footprint, construction) in buildings.iter() {
        if health.current <= Hp::from_num(0) {
            // Free worker if under construction
            if let Some(construction) = construction {
                commands.entity(construction.builder_entity).insert(Worker {
                    state: WorkerState::Idle,
                });
            }

            // Remove footprint from map
            map.remove_building(footprint);

            // Despawn building
            commands.entity(entity).despawn();

            events.emit(GameEvent::BuildingDestroyed { ... });
        }
    }
}
```

**Why this matters:** Without footprint removal, the grid cells remain blocked forever (invisible obstacle).

### 4. Refinery-Geyser Linking

**Problem:** Refineries are built ON TOP of geysers. Workers must know which geyser to harvest from (not all geysers have refineries).

**Solution:** GasGeyser component tracks refinery entity

```rust
// When refinery construction completes
if building.building_type == BuildingType::Refinery {
    // Find geyser at this footprint
    for (geyser_entity, mut geyser) in gas_geysers.iter_mut() {
        if footprint_contains(footprint, geyser.position) {
            geyser.refinery = Some(building_entity);
            break;
        }
    }
}
```

**Workers harvest gas:**

```rust
// In harvest_system for gas
for (geyser_entity, geyser) in gas_geysers.iter() {
    if let Some(refinery_entity) = geyser.refinery {
        // Check if refinery belongs to worker's team
        if let Ok(refinery) = buildings.get(refinery_entity) {
            if refinery.team == worker.team {
                // This is a valid gas source
            }
        }
    }
}
```

**Why this matters:** Without linking, workers try to harvest from geysers with no refinery (or enemy refineries).

### 5. Fog of War for Buildings

**Problem:** Buildings are stationary. Should they always be visible once spotted, or hidden by fog?

**Solution:** Buildings use same fog logic as units (re-hidden when not in vision)

```rust
pub fn query_visible_enemy_buildings(world: &World, team: u8) -> Vec<EnemyBuildingSnapshot> {
    let fog = world.resource::<TeamVisibility>();
    let mut visible = Vec::new();

    for (building, footprint) in world.query::<(&Building, &Footprint)>().iter() {
        if building.team.0 != team {
            // Check if any cell of footprint is in fog
            let is_visible = (0..footprint.height).any(|dy| {
                (0..footprint.width).any(|dx| {
                    let x = footprint.top_left.0 + dx;
                    let y = footprint.top_left.1 + dy;
                    fog.visibility[team as usize].is_visible(x, y)
                })
            });

            if is_visible {
                visible.push(serialize_enemy_building(building, footprint));
            }
        }
    }

    visible
}
```

**Why this matters:** Prevents "permanent vision" exploit where scouting once reveals enemy base forever.

## Research Sources

### Bevy ECS Pathfinding
- [bevy_pathfinding](https://crates.io/crates/bevy_pathfinding) - Flowfield pathfinding for RTS (HIGH confidence - official crate)
- [bevy_northstar](https://github.com/JtotheThree/bevy_northstar) - Hierarchical pathfinding for large maps (MEDIUM confidence - community project)

### RTS Design Patterns
- [Resource Entity Action Pattern](https://liacs.leidenuniv.nl/~plaata1/papers/abbadi-resources_entities_actions_a_generalized_design_pattern-118.pdf) - Academic paper on RTS economy patterns (HIGH confidence - peer-reviewed)
- [RTS Design Thought – Control of Economic Processes](https://waywardstrategy.com/2015/11/23/rts-design-thought-control-of-economic-processes/) - Worker automation vs manual control (MEDIUM confidence - blog post)

### Bevy ECS Documentation
- [Bevy ECS Official Docs](https://docs.rs/bevy_ecs/latest/bevy_ecs/) - Component, Resource, System patterns (HIGH confidence - official docs)
- [Unofficial Bevy Cheat Book](https://bevy-cheatbook.github.io/programming/ecs-intro.html) - ECS intro patterns (HIGH confidence - community maintained)

**Confidence assessment:**
- **Component patterns:** HIGH (verified against existing codebase)
- **System ordering:** HIGH (explicit .after() chains are standard Bevy pattern)
- **Pathfinding integration:** MEDIUM (bevy_pathfinding exists but not tested with dynamic obstacles)
- **Balance config approach:** HIGH (RON is standard in Rust game dev)

---

*Architecture research completed: 2026-02-14*
*Integration patterns verified against existing codebase*
*Ready for roadmap phase planning*
