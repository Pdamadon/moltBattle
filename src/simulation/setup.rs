use bevy_ecs::prelude::World;
use crate::components::fog::VisionRadius;
use crate::components::unit::{spawn_unit, UnitType};
use crate::math::position::FixedPos;
use crate::resources::events::EventLog;
use crate::resources::game_state::MatchState;
use crate::resources::map::GameMap;
use crate::resources::visibility::TeamVisibility;
use crate::simulation::rng::SimRng;
use crate::simulation::tick::{MatchConfig, TickCounter};
use crate::systems::objectives::spawn_control_points;
use crate::systems::resources::{spawn_resource_nodes, TeamEnergy};
use crate::systems::tactics::TacticCooldowns;
use crate::types::event::GameEvent;
use crate::types::ids::{TeamId, UnitId};

/// Setup a complete 5v5 match with all entities and resources
pub fn setup_match(world: &mut World, seed: u64) {
    // Insert core resources
    world.insert_resource(TickCounter::new());
    world.insert_resource(SimRng::new(seed));
    world.insert_resource(MatchConfig::default());
    world.insert_resource(GameMap::new(64, 64));
    world.insert_resource(EventLog::new());
    world.insert_resource(MatchState::new());
    world.insert_resource(TeamVisibility::new(64, 64));
    world.insert_resource(TeamEnergy::new());

    // Set both teams' starting energy to 50
    {
        let mut team_energy = world.resource_mut::<TeamEnergy>();
        team_energy.energy[0] = crate::math::combat::Energy::from_num(50);
        team_energy.energy[1] = crate::math::combat::Energy::from_num(50);
    }

    // Spawn control points and resource nodes
    spawn_control_points(&mut world.commands());
    spawn_resource_nodes(&mut world.commands());
    world.flush();

    // Spawn Team 0 units (5 total)
    spawn_team_units(
        world,
        TeamId::new(0),
        &[
            (UnitType::Tank, 5, 30),       // Tank at (5, 30)
            (UnitType::Skirmisher, 5, 32),  // Skirmisher at (5, 32)
            (UnitType::Skirmisher, 5, 34),  // Skirmisher at (5, 34)
            (UnitType::Disruptor, 3, 32),   // Disruptor at (3, 32)
            (UnitType::Scout, 7, 32),       // Scout at (7, 32)
        ],
    );

    // Spawn Team 1 units (5 total)
    spawn_team_units(
        world,
        TeamId::new(1),
        &[
            (UnitType::Tank, 59, 30),       // Tank at (59, 30)
            (UnitType::Skirmisher, 59, 32),  // Skirmisher at (59, 32)
            (UnitType::Skirmisher, 59, 34),  // Skirmisher at (59, 34)
            (UnitType::Disruptor, 61, 32),   // Disruptor at (61, 32)
            (UnitType::Scout, 57, 32),       // Scout at (57, 32)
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

        spawn_unit(&mut world.commands(), unit_type, unit_id, team, pos);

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
