use bevy_ecs::prelude::{Commands, Entity, Query, ResMut, Resource};
use crate::components::objective::{Channeling, ResourceNode};
use crate::components::unit::Unit;
use crate::math::combat::Energy;
use crate::resources::events::EventLog;
use crate::types::event::GameEvent;
use crate::types::ids::ObjectiveId;

/// Team energy resource - tracks energy per team using fixed-point type
#[derive(Resource, Debug)]
pub struct TeamEnergy {
    pub energy: [Energy; 2],  // Energy per team (index = team_id)
}

impl TeamEnergy {
    pub fn new() -> Self {
        Self {
            energy: [Energy::from_num(0), Energy::from_num(0)],
        }
    }

    pub fn add_energy(&mut self, team: u8, amount: Energy) {
        let team_index = team as usize;
        self.energy[team_index] += amount;
    }
}

impl Default for TeamEnergy {
    fn default() -> Self {
        Self::new()
    }
}

/// Channeling system - decrements timers and grants energy on completion
pub fn channeling_system(
    mut commands: Commands,
    mut channeling_query: Query<(Entity, &Unit, &mut Channeling)>,
    resource_nodes: Query<&ResourceNode>,
    mut team_energy: ResMut<TeamEnergy>,
    mut event_log: ResMut<EventLog>,
) {
    for (entity, unit, mut channeling) in channeling_query.iter_mut() {
        channeling.ticks_remaining -= 1;

        if channeling.ticks_remaining == 0 {
            // Channeling complete - grant energy
            if let Ok(node) = resource_nodes.get(channeling.node_entity) {
                let energy_amount = Energy::from_num(node.energy_grant);
                team_energy.add_energy(unit.team.0, energy_amount);

                // Emit channeling completed event
                event_log.emit(GameEvent::ChannelingCompleted {
                    unit_id: unit.id,
                    node_id: node.id.0,
                    energy_gained: node.energy_grant,
                });

                // Emit energy changed event
                let new_total = team_energy.energy[unit.team.0 as usize].to_num::<i32>();
                event_log.emit(GameEvent::EnergyChanged {
                    team: unit.team.0,
                    delta: node.energy_grant,
                    new_total,
                });
            }

            // Remove Channeling component
            commands.entity(entity).remove::<Channeling>();
        }
    }
}

/// Resource respawn system - respawns nodes after timer expires
pub fn resource_respawn_system(mut resource_nodes: Query<&mut ResourceNode>) {
    for mut node in resource_nodes.iter_mut() {
        if !node.available {
            if node.respawn_timer > 0 {
                node.respawn_timer -= 1;
            }

            if node.respawn_timer == 0 {
                // Respawn the node
                node.available = true;
                node.respawn_timer = 120;  // Reset timer for next use
            }
        }
    }
}

/// Helper function to start channeling a resource node
/// Called by command-processing, not by the systems
pub fn start_channeling(
    commands: &mut Commands,
    unit_entity: Entity,
    node_entity: Entity,
    node: &mut ResourceNode,
    unit: &Unit,
    event_log: &mut EventLog,
) {
    if !node.available {
        return;  // Can't channel unavailable nodes
    }

    // Mark node as unavailable
    node.available = false;
    node.respawn_timer = 120;

    // Add Channeling component to unit
    commands.entity(unit_entity).insert(Channeling {
        node_entity,
        ticks_remaining: node.channel_duration,
    });

    // Emit channeling started event
    event_log.emit(GameEvent::ChannelingStarted {
        unit_id: unit.id,
        node_id: node.id.0,
    });
}

/// Spawn resource nodes at fixed positions for 96x96 map
pub fn spawn_resource_nodes(commands: &mut Commands) {
    // Spawn 4 resource nodes symmetrically
    commands.spawn(ResourceNode::new(ObjectiveId::new(10), (20, 24)));
    commands.spawn(ResourceNode::new(ObjectiveId::new(11), (76, 24)));
    commands.spawn(ResourceNode::new(ObjectiveId::new(12), (20, 72)));
    commands.spawn(ResourceNode::new(ObjectiveId::new(13), (76, 72)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::position::FixedPos;
    use crate::types::ids::{TeamId, UnitId};

    #[test]
    fn test_channeling_completes() {
        let mut world = World::new();
        world.insert_resource(TeamEnergy::new());
        world.insert_resource(EventLog::new());

        // Spawn resource node
        let node_entity = world.spawn(ResourceNode::new(ObjectiveId::new(10), (12, 16))).id();

        // Spawn unit
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(0, 0), TeamId::new(0), FixedPos::new(12, 16));
        world.flush();

        // Get unit entity
        let mut query = world.query::<(Entity, &Unit)>();
        let (unit_entity, _) = query.iter(&world).next().unwrap();
        drop(query);

        // Start channeling - manually set up state for test
        world.commands().entity(unit_entity).insert(Channeling {
            node_entity,
            ticks_remaining: 15,
        });

        // Mark node as unavailable
        let mut node_query = world.query::<&mut ResourceNode>();
        let mut node = node_query.iter_mut(&mut world).next().unwrap();
        node.available = false;
        drop(node_query);

        world.flush();

        // Run channeling system for 15 ticks
        for _ in 0..15 {
            world.run_system_once(channeling_system);
        }

        // Verify Channeling component removed
        let mut channeling_query = world.query::<&Channeling>();
        assert_eq!(channeling_query.iter(&world).count(), 0, "Channeling component should be removed");

        // Verify energy added
        let team_energy = world.resource::<TeamEnergy>();
        assert_eq!(team_energy.energy[0], Energy::from_num(25), "Team 0 should have 25 energy");
    }

    #[test]
    fn test_resource_respawn() {
        let mut world = World::new();

        // Spawn resource node
        let mut node = ResourceNode::new(ObjectiveId::new(10), (12, 16));
        node.available = false;
        node.respawn_timer = 120;
        world.spawn(node);
        world.flush();

        // Run respawn system for 120 ticks
        for _ in 0..120 {
            world.run_system_once(resource_respawn_system);
        }

        // Verify node is available again
        let mut query = world.query::<&ResourceNode>();
        let node = query.iter(&world).next().unwrap();
        assert!(node.available, "Node should be available after 120 ticks");
        assert_eq!(node.respawn_timer, 120, "Timer should be reset");
    }

    #[test]
    fn test_channeling_grants_energy() {
        let mut world = World::new();
        world.insert_resource(TeamEnergy::new());
        world.insert_resource(EventLog::new());

        // Spawn resource node
        let node_entity = world.spawn(ResourceNode::new(ObjectiveId::new(10), (12, 16))).id();

        // Spawn unit
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(0, 0), TeamId::new(0), FixedPos::new(12, 16));
        world.flush();

        // Get unit entity
        let mut query = world.query::<(Entity, &Unit)>();
        let (unit_entity, _) = query.iter(&world).next().unwrap();
        drop(query);

        // Start channeling - manually set up state for test
        world.commands().entity(unit_entity).insert(Channeling {
            node_entity,
            ticks_remaining: 15,
        });

        // Mark node as unavailable
        let mut node_query = world.query::<&mut ResourceNode>();
        let mut node = node_query.iter_mut(&mut world).next().unwrap();
        node.available = false;
        drop(node_query);

        world.flush();

        // Run channeling system for 15 ticks
        for _ in 0..15 {
            world.run_system_once(channeling_system);
        }

        // Verify +25 energy to team
        let team_energy = world.resource::<TeamEnergy>();
        assert_eq!(
            team_energy.energy[0],
            Energy::from_num(25),
            "Team 0 should have +25 energy"
        );
    }

    #[test]
    fn test_node_unavailable_during_respawn() {
        let mut world = World::new();

        // Spawn resource node in unavailable state
        let mut node = ResourceNode::new(ObjectiveId::new(10), (12, 16));
        node.available = false;
        node.respawn_timer = 120;
        world.spawn(node);
        world.flush();

        // Check initial state
        let mut query = world.query::<&ResourceNode>();
        let node = query.iter(&world).next().unwrap();
        assert!(!node.available, "Node should be unavailable");
        drop(query);

        // Run respawn system for 60 ticks (half the time)
        for _ in 0..60 {
            world.run_system_once(resource_respawn_system);
        }

        // Verify still unavailable
        let mut query = world.query::<&ResourceNode>();
        let node = query.iter(&world).next().unwrap();
        assert!(!node.available, "Node should still be unavailable after 60 ticks");
        drop(query);

        // Run for remaining 60 ticks
        for _ in 0..60 {
            world.run_system_once(resource_respawn_system);
        }

        // Verify now available
        let mut query = world.query::<&ResourceNode>();
        let node = query.iter(&world).next().unwrap();
        assert!(node.available, "Node should be available after 120 ticks");
    }
}
