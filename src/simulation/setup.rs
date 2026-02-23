use bevy_ecs::prelude::World;
use rand::Rng;
use crate::components::building::{Building, BuildingType, ProductionQueue, TownHall};
use crate::components::economy::{CarriedCargo, GasGeyser, HarvestState, MineralPatch, Worker};
use crate::components::fog::VisionRadius;
use crate::components::unit::{spawn_unit, Health, UnitType};
use crate::math::combat::Hp;
use crate::math::position::FixedPos;
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::resources::game_state::MatchState;
use crate::resources::map::GameMap;
use crate::resources::occupancy::OccupancyGrid;
use crate::resources::upgrades::TeamUpgrades;
use crate::resources::visibility::TeamVisibility;
use crate::simulation::rng::SimRng;
use crate::simulation::tick::{MatchConfig, TickCounter};
use crate::systems::production::NextUnitId;
use crate::systems::resources::{spawn_resource_nodes, TeamEnergy};
use crate::types::event::GameEvent;
use crate::types::ids::{BuildingId, TeamId, UnitId};

/// Generate `count` random positions within a bounding box, ensuring minimum
/// Manhattan distance between positions (and any `existing` positions) and that
/// each position is walkable. Falls back to the zone center if retries are exhausted.
fn random_positions_in_zone(
    rng: &mut rand_chacha::ChaCha8Rng,
    zone: (usize, usize, usize, usize), // (min_x, min_y, max_x, max_y)
    count: usize,
    min_distance: usize,
    map: &GameMap,
    existing: &[(usize, usize)],
) -> Vec<(usize, usize)> {
    let mut positions = Vec::with_capacity(count);
    let (min_x, min_y, max_x, max_y) = zone;
    for _ in 0..count {
        let mut placed = false;
        for _ in 0..100 {
            let x = rng.gen_range(min_x..=max_x);
            let y = rng.gen_range(min_y..=max_y);
            if map.is_walkable(x, y)
                && positions.iter().chain(existing.iter()).all(|&(px, py): &(usize, usize)| {
                    x.abs_diff(px) + y.abs_diff(py) >= min_distance
                })
            {
                positions.push((x, y));
                placed = true;
                break;
            }
        }
        if !placed {
            // Fallback: center of zone
            positions.push(((min_x + max_x) / 2, (min_y + max_y) / 2));
        }
    }
    positions
}

/// Setup a complete 5v5 match with all entities and resources
pub fn setup_match(world: &mut World, seed: u64) {
    // Load balance configuration first (needed for entity spawning)
    let balance = BalanceConfig::load();

    // Create 96x96 map with terrain features
    let mut map = GameMap::new(96, 96);

    // Set high ground regions for main bases (elevation 1)
    // Team 0 high ground (left side): x=2..18, y=38..58
    for y in 38..58 {
        for x in 2..18 {
            map.set_elevation(x, y, 1);
        }
    }

    // Team 1 high ground (right side): x=78..94, y=38..58 (mirrored)
    for y in 38..58 {
        for x in 78..94 {
            map.set_elevation(x, y, 1);
        }
    }

    // Add impassable cliff walls around high ground (except at ramp openings)
    // Team 0 cliffs - north side
    for x in 2..18 {
        map.set_obstacle(x, 37);
    }
    // Team 0 cliffs - south side
    for x in 2..18 {
        map.set_obstacle(x, 58);
    }
    // Team 0 cliffs - west side
    for y in 38..58 {
        map.set_obstacle(1, y);
    }
    // Team 0 cliffs - east side (except ramp at y=46..48)
    for y in 38..58 {
        if y < 46 || y >= 48 {
            map.set_obstacle(18, y);
        }
    }

    // Team 1 cliffs (mirrored)
    // North side
    for x in 78..94 {
        map.set_obstacle(x, 37);
    }
    // South side
    for x in 78..94 {
        map.set_obstacle(x, 58);
    }
    // East side
    for y in 38..58 {
        map.set_obstacle(94, y);
    }
    // West side (except ramp at y=46..48)
    for y in 38..58 {
        if y < 46 || y >= 48 {
            map.set_obstacle(77, y);
        }
    }

    // Center map terrain obstacles creating 3 lanes
    // Left vertical rock line (x=36)
    for y in 20..76 {
        if y < 44 || y >= 52 {  // Gap at y=44..52
            map.set_obstacle(36, y);
        }
    }
    // Right vertical rock line (x=60)
    for y in 20..76 {
        if y < 44 || y >= 52 {  // Gap at y=44..52
            map.set_obstacle(60, y);
        }
    }

    // Insert core resources
    world.insert_resource(TickCounter::new());
    world.insert_resource(SimRng::new(seed));
    world.insert_resource(MatchConfig::default());
    world.insert_resource(map);
    world.insert_resource(EventLog::new());
    world.insert_resource(MatchState::new());
    world.insert_resource(TeamVisibility::new(96, 96));
    world.insert_resource(TeamEnergy::new());
    world.insert_resource(TeamUpgrades::default());
    world.insert_resource(OccupancyGrid::new());

    // Set both teams' starting energy to 50
    {
        let mut team_energy = world.resource_mut::<TeamEnergy>();
        team_energy.energy[0] = crate::math::combat::Energy::from_num(50);
        team_energy.energy[1] = crate::math::combat::Energy::from_num(50);
    }

    // Insert TeamResources (v2.0 economy)
    world.insert_resource(TeamResources::new(
        balance.starting_conditions.minerals,
        balance.starting_conditions.gas,
        balance.starting_conditions.workers,
        balance.starting_conditions.town_halls * balance.buildings["TownHall"].stats.provides_supply,
    ));

    // Insert NextUnitId counters (6 workers per team, no starting combat units)
    world.insert_resource(NextUnitId { next_index: [6, 6] });

    // Insert BalanceConfig as resource for systems to use
    world.insert_resource(balance.clone());

    // Spawn resource nodes
    spawn_resource_nodes(&mut world.commands());
    world.flush();

    // Spawn Team 0 Town Hall on high ground
    world.commands().spawn((
        TownHall {
            id: BuildingId::new(0),
            team: TeamId::new(0),
            position: (8, 48),
        },
        Building {
            id: BuildingId::new(0),
            building_type: BuildingType::TownHall,
            team: TeamId::new(0),
            position: (8, 48),
            footprint: (3, 3),
            vision_radius: 8,
        },
        Health {
            current: Hp::from_num(1500),
            max: Hp::from_num(1500),
        },
        ProductionQueue {
            queue: vec![],
            current_timer: None,
        },
        FixedPos::new(8, 48),
    ));

    // Spawn Team 1 Town Hall on high ground (mirrored)
    world.commands().spawn((
        TownHall {
            id: BuildingId::new(1),
            team: TeamId::new(1),
            position: (87, 48),
        },
        Building {
            id: BuildingId::new(1),
            building_type: BuildingType::TownHall,
            team: TeamId::new(1),
            position: (87, 48),
            footprint: (3, 3),
            vision_radius: 8,
        },
        Health {
            current: Hp::from_num(1500),
            max: Hp::from_num(1500),
        },
        ProductionQueue {
            queue: vec![],
            current_timer: None,
        },
        FixedPos::new(87, 48),
    ));

    world.flush();

    // Town Halls are buildings but should remain walkable for worker returns
    // (obstacle marking removed to allow mineral delivery)

    // Generate randomized resource positions using seeded RNG
    let balance_ref = world.resource::<BalanceConfig>();
    let total_minerals = balance_ref.resource_nodes.mineral_patch.total_minerals;

    // Remove SimRng to avoid borrow conflicts with immutable map reference
    let mut sim_rng = world.remove_resource::<SimRng>().unwrap();
    let map = world.resource::<GameMap>();

    // Resource zone definitions
    let main_base_zone = (3, 42, 10, 52);        // Near TownHall at (8,48)
    let natural_zone = (17, 30, 24, 40);
    let third_zone = (19, 66, 26, 76);
    let mid_north_zone = (40, 24, 56, 34);       // Shared/contested
    let mid_south_zone = (40, 62, 56, 72);       // Shared/contested

    // --- Generate mineral positions (RNG calls 1-5) ---
    let main_minerals_t0 = random_positions_in_zone(
        &mut sim_rng.rng, main_base_zone, 6, 2, map, &[],
    );
    let natural_minerals_t0 = random_positions_in_zone(
        &mut sim_rng.rng, natural_zone, 6, 2, map, &[],
    );
    let third_minerals_t0 = random_positions_in_zone(
        &mut sim_rng.rng, third_zone, 6, 2, map, &[],
    );
    let mid_north_minerals = random_positions_in_zone(
        &mut sim_rng.rng, mid_north_zone, 3, 2, map, &[],
    );
    let mid_south_minerals = random_positions_in_zone(
        &mut sim_rng.rng, mid_south_zone, 3, 2, map, &[],
    );

    // --- Generate gas positions (RNG calls 6-10), min distance 3 from zone minerals ---
    let main_gas_t0 = random_positions_in_zone(
        &mut sim_rng.rng, main_base_zone, 1, 3, map, &main_minerals_t0,
    );
    let natural_gas_t0 = random_positions_in_zone(
        &mut sim_rng.rng, natural_zone, 1, 3, map, &natural_minerals_t0,
    );
    let third_gas_t0 = random_positions_in_zone(
        &mut sim_rng.rng, third_zone, 1, 3, map, &third_minerals_t0,
    );
    let mid_north_gas = random_positions_in_zone(
        &mut sim_rng.rng, mid_north_zone, 1, 3, map, &mid_north_minerals,
    );
    let mid_south_gas = random_positions_in_zone(
        &mut sim_rng.rng, mid_south_zone, 1, 3, map, &mid_south_minerals,
    );

    // Re-insert SimRng for later use by the simulation
    world.insert_resource(sim_rng);

    // Mirror helper: Team 1 = (95 - x, y)
    let mirror = |pos: &(usize, usize)| (95 - pos.0, pos.1);

    // --- Spawn mineral patches ---
    // Team 0 main base minerals
    for &pos in &main_minerals_t0 {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 1 main base minerals (mirrored)
    for pos in main_minerals_t0.iter().map(mirror) {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 0 natural expansion minerals
    for &pos in &natural_minerals_t0 {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 1 natural expansion minerals (mirrored)
    for pos in natural_minerals_t0.iter().map(mirror) {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 0 third expansion minerals
    for &pos in &third_minerals_t0 {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 1 third expansion minerals (mirrored)
    for pos in third_minerals_t0.iter().map(mirror) {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Mid-map north contested minerals (shared, NOT mirrored)
    for &pos in &mid_north_minerals {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Mid-map south contested minerals (shared, NOT mirrored)
    for &pos in &mid_south_minerals {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    // --- Spawn gas geysers ---
    // Team 0 main base gas
    for &pos in &main_gas_t0 {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 1 main base gas (mirrored)
    for pos in main_gas_t0.iter().map(mirror) {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 0 natural expansion gas
    for &pos in &natural_gas_t0 {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 1 natural expansion gas (mirrored)
    for pos in natural_gas_t0.iter().map(mirror) {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 0 third expansion gas
    for &pos in &third_gas_t0 {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Team 1 third expansion gas (mirrored)
    for pos in third_gas_t0.iter().map(mirror) {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Mid-map north contested gas (shared, NOT mirrored)
    for &pos in &mid_north_gas {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }
    // Mid-map south contested gas (shared, NOT mirrored)
    for &pos in &mid_south_gas {
        world.commands().spawn((
            GasGeyser::new(pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    world.flush();

    // Spawn Team 0 workers (6 workers) near Town Hall at (8, 48)
    spawn_workers(
        world,
        TeamId::new(0),
        0,  // Start UnitId index at 0
        &[
            (7, 46), (7, 47), (7, 48), (7, 49), (8, 49), (9, 46)
        ],
    );

    // Spawn Team 1 workers (6 workers) mirrored near Town Hall at (87, 48)
    spawn_workers(
        world,
        TeamId::new(1),
        0,  // Start UnitId index at 0
        &[
            (88, 46), (88, 47), (88, 48), (88, 49), (87, 49), (86, 46)
        ],
    );

    world.flush();

    // Start the match
    {
        let mut match_state = world.resource_mut::<MatchState>();
        match_state.start();
    }

    // Emit MatchStarted event (LOD2)
    {
        let mut events = world.resource_mut::<EventLog>();
        events.emit(GameEvent::MatchStarted { seed, tick: 0 });
    }
}

/// Helper function to spawn workers for a team
fn spawn_workers(
    world: &mut World,
    team: TeamId,
    start_index: u16,
    positions: &[(i32, i32)],
) {
    for (offset, &(x, y)) in positions.iter().enumerate() {
        let unit_id = UnitId::new(team.0, start_index + offset as u16);
        let pos = FixedPos::new(x, y);

        // Spawn the worker unit using spawn_unit
        let _entity = spawn_unit(&mut world.commands(), UnitType::Worker, unit_id, team, pos);

        // Flush to get the entity
        world.flush();

        // Add worker-specific components
        let stats = UnitType::Worker.stats();
        let vision_radius = VisionRadius {
            radius: stats.vision_radius,
        };

        // Find the entity we just spawned and add worker components
        let mut query = world.query::<(bevy_ecs::prelude::Entity, &crate::components::unit::Unit)>();
        if let Some((entity, _)) = query.iter(world).find(|(_, u)| u.id == unit_id) {
            world.commands().entity(entity).insert(vision_radius);
            world.commands().entity(entity).insert(Worker);
            world.commands().entity(entity).insert(HarvestState::Idle);
            world.commands().entity(entity).insert(CarriedCargo::default());
        }

        world.flush();
    }
}
