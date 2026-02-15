use bevy_ecs::prelude::World;
use crate::components::building::TownHall;
use crate::components::economy::{CarriedCargo, GasGeyser, HarvestState, MineralPatch, Worker};
use crate::components::fog::VisionRadius;
use crate::components::unit::{spawn_unit, UnitType};
use crate::math::position::FixedPos;
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::resources::game_state::MatchState;
use crate::resources::map::GameMap;
use crate::resources::upgrades::TeamUpgrades;
use crate::resources::visibility::TeamVisibility;
use crate::simulation::rng::SimRng;
use crate::simulation::tick::{MatchConfig, TickCounter};
use crate::systems::objectives::spawn_control_points;
use crate::systems::production::NextUnitId;
use crate::systems::resources::{spawn_resource_nodes, TeamEnergy};
use crate::systems::tactics::TacticCooldowns;
use crate::types::event::GameEvent;
use crate::types::ids::{BuildingId, TeamId, UnitId};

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

    // Insert NextUnitId counters (11 = 5 combat + 6 workers per team)
    world.insert_resource(NextUnitId { next_index: [11, 11] });

    // Insert BalanceConfig as resource for systems to use
    world.insert_resource(balance.clone());

    // Spawn control points and resource nodes
    spawn_control_points(&mut world.commands());
    spawn_resource_nodes(&mut world.commands());
    world.flush();

    // Spawn Team 0 Town Hall on high ground
    world.commands().spawn((
        TownHall {
            id: BuildingId::new(0),
            team: TeamId::new(0),
            position: (8, 48),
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
        FixedPos::new(87, 48),
    ));

    world.flush();

    // Town Halls are buildings but should remain walkable for worker returns
    // (obstacle marking removed to allow mineral delivery)

    // Spawn mineral patches for all expansion tiers
    let balance_ref = world.resource::<BalanceConfig>();
    let total_minerals = balance_ref.resource_nodes.mineral_patch.total_minerals;

    // Helper function to mirror x coordinate
    let mirror_x = |x: usize| 95 - x;

    // Team 0 main base mineral patches (6 patches on high ground)
    let team0_main_minerals = [
        (5, 44), (5, 46), (5, 48), (5, 50), (6, 45), (6, 49)
    ];
    for pos in team0_main_minerals {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    // Team 1 main base mineral patches (mirrored)
    for pos in team0_main_minerals {
        let mirrored_pos = (mirror_x(pos.0), pos.1);
        world.commands().spawn((
            MineralPatch::new(total_minerals, mirrored_pos),
            FixedPos::new(mirrored_pos.0 as i32, mirrored_pos.1 as i32),
        ));
    }

    // Team 0 natural expansion mineral patches (6 patches at 22, 36)
    let team0_natural_minerals = [
        (19, 32), (19, 34), (19, 36), (19, 38), (20, 33), (20, 37)
    ];
    for pos in team0_natural_minerals {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    // Team 1 natural expansion mineral patches (mirrored)
    for pos in team0_natural_minerals {
        let mirrored_pos = (mirror_x(pos.0), pos.1);
        world.commands().spawn((
            MineralPatch::new(total_minerals, mirrored_pos),
            FixedPos::new(mirrored_pos.0 as i32, mirrored_pos.1 as i32),
        ));
    }

    // Team 0 third expansion mineral patches (6 patches at 24, 72)
    let team0_third_minerals = [
        (21, 68), (21, 70), (21, 72), (21, 74), (22, 69), (22, 73)
    ];
    for pos in team0_third_minerals {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    // Team 1 third expansion mineral patches (mirrored)
    for pos in team0_third_minerals {
        let mirrored_pos = (mirror_x(pos.0), pos.1);
        world.commands().spawn((
            MineralPatch::new(total_minerals, mirrored_pos),
            FixedPos::new(mirrored_pos.0 as i32, mirrored_pos.1 as i32),
        ));
    }

    world.flush();

    // Spawn gas geysers for all expansion tiers
    // Team 0 main base gas
    world.commands().spawn((
        GasGeyser::new((11, 46)),
        FixedPos::new(11, 46),
    ));

    // Team 1 main base gas (mirrored)
    world.commands().spawn((
        GasGeyser::new((84, 46)),
        FixedPos::new(84, 46),
    ));

    // Team 0 natural expansion gas
    world.commands().spawn((
        GasGeyser::new((25, 35)),
        FixedPos::new(25, 35),
    ));

    // Team 1 natural expansion gas (mirrored)
    world.commands().spawn((
        GasGeyser::new((70, 35)),
        FixedPos::new(70, 35),
    ));

    // Team 0 third expansion gas
    world.commands().spawn((
        GasGeyser::new((27, 71)),
        FixedPos::new(27, 71),
    ));

    // Team 1 third expansion gas (mirrored)
    world.commands().spawn((
        GasGeyser::new((68, 71)),
        FixedPos::new(68, 71),
    ));

    world.flush();

    // Spawn Team 0 units (5 combat units) near Town Hall at (8, 48)
    spawn_team_units(
        world,
        TeamId::new(0),
        &[
            (UnitType::Tank, 8, 46),        // Tank
            (UnitType::Marine, 8, 50),      // Marine
            (UnitType::Marine, 6, 48),      // Marine
            (UnitType::Disruptor, 10, 48),  // Disruptor
            (UnitType::Scout, 8, 52),       // Scout
        ],
    );

    // Spawn Team 1 units (5 combat units) mirrored near Town Hall at (87, 48)
    spawn_team_units(
        world,
        TeamId::new(1),
        &[
            (UnitType::Tank, 87, 46),       // Tank
            (UnitType::Marine, 87, 50),     // Marine
            (UnitType::Marine, 89, 48),     // Marine
            (UnitType::Disruptor, 85, 48),  // Disruptor
            (UnitType::Scout, 87, 52),      // Scout
        ],
    );

    // Spawn Team 0 workers (6 workers) near Town Hall
    spawn_workers(
        world,
        TeamId::new(0),
        5,  // Start UnitId index at 5 (after 5 combat units)
        &[
            (7, 46), (7, 47), (7, 48), (7, 49), (8, 49), (9, 46)
        ],
    );

    // Spawn Team 1 workers (6 workers) mirrored
    spawn_workers(
        world,
        TeamId::new(1),
        5,  // Start UnitId index at 5 (after 5 combat units)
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

/// Helper function to spawn a team's units
fn spawn_team_units(
    world: &mut World,
    team: TeamId,
    units: &[(UnitType, i32, i32)],
) {
    for (index, &(unit_type, x, y)) in units.iter().enumerate() {
        let unit_id = UnitId::new(team.0, index as u16);
        let pos = FixedPos::new(x, y);

        let _entity = spawn_unit(&mut world.commands(), unit_type, unit_id, team, pos);

        // Flush to get the entity
        world.flush();

        // Add VisionRadius from unit stats
        let stats = unit_type.stats();
        let vision_radius = VisionRadius {
            radius: stats.vision_radius,
        };

        // Add TacticCooldowns (all initialized to 0)
        let tactic_cooldowns = TacticCooldowns::new();

        // Find the entity we just spawned and add components
        // We need to find it by UnitId
        let mut query = world.query::<(bevy_ecs::prelude::Entity, &crate::components::unit::Unit)>();
        if let Some((entity, _)) = query.iter(world).find(|(_, u)| u.id == unit_id) {
            world.commands().entity(entity).insert(vision_radius);
            world.commands().entity(entity).insert(tactic_cooldowns);
        }

        world.flush();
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
