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

    // Insert core resources
    world.insert_resource(TickCounter::new());
    world.insert_resource(SimRng::new(seed));
    world.insert_resource(MatchConfig::default());
    world.insert_resource(GameMap::new(64, 64));
    world.insert_resource(EventLog::new());
    world.insert_resource(MatchState::new());
    world.insert_resource(TeamVisibility::new(64, 64));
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

    // Spawn Team 0 Town Hall
    world.commands().spawn((
        TownHall {
            id: BuildingId::new(0),
            team: TeamId::new(0),
            position: (5, 32),
        },
        FixedPos::new(5, 32),
    ));

    // Spawn Team 1 Town Hall
    world.commands().spawn((
        TownHall {
            id: BuildingId::new(1),
            team: TeamId::new(1),
            position: (59, 32),
        },
        FixedPos::new(59, 32),
    ));

    world.flush();

    // Spawn mineral patches for both teams
    let balance_ref = world.resource::<BalanceConfig>();
    let total_minerals = balance_ref.resource_nodes.mineral_patch.total_minerals;

    // Team 0 mineral patches (6 patches)
    let team0_mineral_positions = [
        (2, 28), (2, 30), (2, 32), (2, 34), (3, 29), (3, 33)
    ];
    for pos in team0_mineral_positions {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    // Team 1 mineral patches (6 patches)
    let team1_mineral_positions = [
        (62, 28), (62, 30), (62, 32), (62, 34), (61, 29), (61, 33)
    ];
    for pos in team1_mineral_positions {
        world.commands().spawn((
            MineralPatch::new(total_minerals, pos),
            FixedPos::new(pos.0 as i32, pos.1 as i32),
        ));
    }

    world.flush();

    // Spawn gas geysers for both teams
    world.commands().spawn((
        GasGeyser::new((7, 30)),
        FixedPos::new(7, 30),
    ));

    world.commands().spawn((
        GasGeyser::new((57, 30)),
        FixedPos::new(57, 30),
    ));

    world.flush();

    // Spawn Team 0 units (5 combat units)
    spawn_team_units(
        world,
        TeamId::new(0),
        &[
            (UnitType::Tank, 5, 30),       // Tank at (5, 30)
            (UnitType::Marine, 5, 32),  // Marine at (5, 32)
            (UnitType::Marine, 5, 34),  // Marine at (5, 34)
            (UnitType::Disruptor, 3, 32),   // Disruptor at (3, 32)
            (UnitType::Scout, 7, 32),       // Scout at (7, 32)
        ],
    );

    // Spawn Team 1 units (5 combat units)
    spawn_team_units(
        world,
        TeamId::new(1),
        &[
            (UnitType::Tank, 59, 30),       // Tank at (59, 30)
            (UnitType::Marine, 59, 32),  // Marine at (59, 32)
            (UnitType::Marine, 59, 34),  // Marine at (59, 34)
            (UnitType::Disruptor, 61, 32),   // Disruptor at (61, 32)
            (UnitType::Scout, 57, 32),       // Scout at (57, 32)
        ],
    );

    // Spawn Team 0 workers (6 workers)
    spawn_workers(
        world,
        TeamId::new(0),
        5,  // Start UnitId index at 5 (after 5 combat units)
        &[
            (4, 30), (4, 31), (4, 32), (4, 33), (5, 30), (5, 33)
        ],
    );

    // Spawn Team 1 workers (6 workers)
    spawn_workers(
        world,
        TeamId::new(1),
        5,  // Start UnitId index at 5 (after 5 combat units)
        &[
            (60, 30), (60, 31), (60, 32), (60, 33), (59, 30), (59, 33)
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
