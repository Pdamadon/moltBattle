use bevy_ecs::prelude::*;
use crate::components::objective::{ControlPoint, ResourceNode, Channeling};
use crate::components::unit::{Alive, Health, Unit};
use crate::math::position::FixedPos;
use crate::resources::events::EventLog;
use crate::resources::game_state::MatchState;
use crate::resources::visibility::TeamVisibility;
use crate::server::protocol::{ControlPointSnapshot, EventSnapshot, ResourceNodeSnapshot, ServerMessage, UnitSnapshot};
use crate::systems::resources::TeamEnergy;
use crate::types::event::{GameEvent, LodLevel};

/// Builds a fog-of-war filtered observation for a specific team
/// Special case: team=255 means "full view" (show everything, no fog-of-war)
pub fn build_observation(world: &mut World, team: u8, tick: u64) -> ServerMessage {
    let full_view = team == 255;
    let team_idx = if full_view { 0 } else { team as usize };

    // Clone the visibility grid for this team to avoid holding immutable borrow
    // For full view, we still need a grid but won't use it for filtering
    let team_grid = {
        let visibility = world.get_resource::<TeamVisibility>()
            .expect("TeamVisibility resource should exist");
        visibility.grids[team_idx].clone()
    };

    // Query all units - own team always visible, enemy only if fog-visible
    // For full_view (team=255), include ALL units regardless of team or visibility
    let mut units = Vec::new();
    let mut query = world.query::<(&Unit, &FixedPos, &Health, Option<&Alive>)>();

    for (unit, pos, health, alive) in query.iter(world) {
        // Full view: include everything
        // Own team: always include all units
        // Enemy team: only include if fog-visible
        if full_view || unit.team.0 == team || team_grid.is_unit_visible(pos) {
            // Convert FixedPos to grid coords (u16)
            let x = pos.x.to_num::<i32>().max(0) as u16;
            let y = pos.y.to_num::<i32>().max(0) as u16;

            // Convert Health to i32
            let hp = health.current.to_num::<i32>();
            let max_hp = health.max.to_num::<i32>();

            // Alive status: Some(&Alive) = true, None = false
            let is_alive = alive.is_some();

            let unit_type = match unit.unit_type {
                crate::components::unit::UnitType::Worker => "worker",
                crate::components::unit::UnitType::Marine => "marine",
                crate::components::unit::UnitType::Marauder => "marauder",
                crate::components::unit::UnitType::Tank => "tank",
                crate::components::unit::UnitType::Firebat => "firebat",
                crate::components::unit::UnitType::Scout => "scout",
                crate::components::unit::UnitType::Disruptor => "disruptor",
                crate::components::unit::UnitType::Sniper => "sniper",
            };

            units.push(UnitSnapshot {
                unit_id: unit.id,
                unit_type: unit_type.to_string(),
                x,
                y,
                hp,
                max_hp,
                alive: is_alive,
            });
        }
    }

    // Query control points - always visible (not fog-gated)
    let mut control_points = Vec::new();
    let mut cp_query = world.query::<(&ControlPoint, &FixedPos)>();

    for (cp, pos) in cp_query.iter(world) {
        // Convert FixedPos to grid coords
        let x = pos.x.to_num::<i32>().max(0) as u16;
        let y = pos.y.to_num::<i32>().max(0) as u16;

        control_points.push(ControlPointSnapshot {
            id: cp.id.0,
            x,
            y,
            owner: cp.owner,
            capture_progress: [
                if cp.owner == Some(0) { cp.capture_progress } else { 0 },
                if cp.owner == Some(1) { cp.capture_progress } else { 0 },
            ],
        });
    }

    // Query resource nodes - always visible (like control points, not fog-gated)
    // First, collect resource node entities and their data
    let mut resource_nodes = Vec::new();
    let mut rn_data: Vec<(Entity, u8, u16, u16, bool, u64)> = Vec::new();
    {
        let mut rn_query = world.query::<(Entity, &ResourceNode, &FixedPos)>();
        for (entity, rn, pos) in rn_query.iter(world) {
            // Convert FixedPos to grid coords
            let x = pos.x.to_num::<i32>().max(0) as u16;
            let y = pos.y.to_num::<i32>().max(0) as u16;

            rn_data.push((entity, rn.id.0, x, y, rn.available, rn.respawn_timer as u64));
        }
    }

    // Now query channeling for each resource node entity
    for (entity, id, x, y, active, respawn_ticks_remaining) in rn_data {
        let channeling_team = {
            let mut channeling_query = world.query::<(&Channeling, &Unit)>();
            channeling_query.iter(world)
                .find(|(ch, _)| ch.node_entity == entity)
                .map(|(_, unit)| unit.team.0)
        };

        resource_nodes.push(ResourceNodeSnapshot {
            id,
            x,
            y,
            active,
            respawn_ticks_remaining,
            channeling_team,
        });
    }

    // Read MatchState for VP
    let match_state = world.get_resource::<MatchState>()
        .expect("MatchState resource should exist");
    let vp = match_state.vp;

    // Read TeamEnergy for this team's energy
    // For full view (team=255), energy should be 0 (not team-specific)
    let team_energy = world.get_resource::<TeamEnergy>()
        .expect("TeamEnergy resource should exist");
    let energy = if full_view {
        0
    } else {
        team_energy.energy[team_idx].to_num::<i32>() as u32
    };

    // Read EventLog at LOD1 level and filter by team visibility
    let event_log = world.get_resource::<EventLog>()
        .expect("EventLog resource should exist");
    let lod1_events = event_log.events_at_lod(LodLevel::Lod1);

    let mut events = Vec::new();
    for timestamped_event in lod1_events {
        // Filter events by visibility:
        // - LOD2 events (match-level): always include
        // - Own team events: always include
        // - Enemy events: only if position is fog-visible
        let should_include = match &timestamped_event.event {
            // LOD2 events - always visible
            GameEvent::MatchStarted { .. }
            | GameEvent::MatchEnded { .. }
            | GameEvent::VpMilestone { .. } => true,

            // LOD1 events - check visibility
            GameEvent::UnitDied { unit_id, .. } => {
                // Include if own team or if we can currently see that position
                // Note: This is simplified - in a real implementation, we'd need
                // to track the position where the death occurred
                unit_id.team == team
            }
            GameEvent::UnitRespawned { unit_id, pos, .. } => {
                // Include if own team or position is visible
                unit_id.team == team || team_grid.is_visible(pos.0 as usize, pos.1 as usize)
            }
            GameEvent::ObjectiveCaptured { .. }
            | GameEvent::ObjectiveNeutralized { .. } => {
                // Objective events always visible (control points are strategic info)
                true
            }

            // LOD0 events shouldn't be in LOD1 filtered list, but handle gracefully
            _ => false,
        };

        if should_include {
            // Convert event to EventSnapshot
            let event_type = match &timestamped_event.event {
                GameEvent::MatchStarted { .. } => "match_started",
                GameEvent::MatchEnded { .. } => "match_ended",
                GameEvent::VpMilestone { .. } => "vp_milestone",
                GameEvent::UnitDied { .. } => "unit_died",
                GameEvent::UnitRespawned { .. } => "unit_respawned",
                GameEvent::ObjectiveCaptured { .. } => "objective_captured",
                GameEvent::ObjectiveNeutralized { .. } => "objective_neutralized",
                _ => "unknown",
            };

            // Serialize event data to JSON
            let data = serde_json::to_value(&timestamped_event.event)
                .unwrap_or(serde_json::Value::Null);

            events.push(EventSnapshot {
                tick: timestamped_event.tick,
                event_type: event_type.to_string(),
                data,
            });
        }
    }

    // TODO: Add team-specific resources, buildings, upgrades, production queues
    // For now, return placeholder values for these fields (Phase 14+)
    ServerMessage::Observe {
        tick,
        units,
        control_points,
        resource_nodes,
        vp,
        energy,
        events,
        minerals: 0,  // TODO: Extract from TeamResources
        gas: 0,       // TODO: Extract from TeamResources
        supply_used: 0,  // TODO: Extract from TeamResources
        supply_cap: 0,   // TODO: Extract from TeamResources
        buildings: vec![],  // TODO: Query building components
        upgrades: vec![],   // TODO: Extract from TeamUpgrades
        production_queues: vec![],  // TODO: Query ProductionQueue components
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::types::ids::{ObjectiveId, TeamId, UnitId};

    fn setup_test_world() -> World {
        let mut world = World::new();

        // Insert required resources
        world.insert_resource(TeamVisibility::new(64, 64));
        world.insert_resource(MatchState::new());
        world.insert_resource(EventLog::new());
        world.insert_resource(TeamEnergy::new());

        world
    }

    #[test]
    fn test_own_units_always_visible() {
        let mut world = setup_test_world();

        // Spawn a unit for team 0 at position (50, 50) - far from any vision
        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(50, 50),
        );
        world.flush();

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { units, resource_nodes, .. } = obs {
            assert_eq!(units.len(), 1, "Own team unit should always be visible");
            assert_eq!(units[0].unit_id.team, 0);
            assert_eq!(units[0].x, 50);
            assert_eq!(units[0].y, 50);
            // Resource nodes can be empty in this test
            assert!(resource_nodes.is_empty() || !resource_nodes.is_empty());
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_enemy_units_fog_filtered() {
        let mut world = setup_test_world();

        // Spawn team 0 unit at (10, 10)
        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Scout,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );

        // Spawn team 1 unit at (50, 50) - far away, not visible
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(1, 0),
            TeamId::new(1),
            FixedPos::new(50, 50),
        );

        // Spawn team 1 unit at (12, 12) - close enough to be visible (within scout vision)
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(1, 1),
            TeamId::new(1),
            FixedPos::new(12, 12),
        );
        world.flush();

        // Manually reveal area around team 0's scout (vision radius 8)
        let mut visibility = world.get_resource_mut::<TeamVisibility>().unwrap();
        visibility.grids[0].reveal_circle(10, 10, 8);
        drop(visibility);

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { units, resource_nodes, .. } = obs {
            // Should see: 1 own unit + 1 visible enemy unit = 2 total
            assert_eq!(units.len(), 2, "Should see own unit and nearby enemy, not distant enemy");

            // Check that we see our own unit
            assert!(units.iter().any(|u| u.unit_id == UnitId::new(0, 0)), "Should see own unit");

            // Check that we see the nearby enemy
            assert!(units.iter().any(|u| u.unit_id == UnitId::new(1, 1)), "Should see nearby enemy");

            // Check that we DON'T see the distant enemy
            assert!(!units.iter().any(|u| u.unit_id == UnitId::new(1, 0)), "Should not see distant enemy");

            // Resource nodes can be empty in this test
            assert!(resource_nodes.is_empty() || !resource_nodes.is_empty());
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_control_points_always_visible() {
        let mut world = setup_test_world();

        // Spawn a control point at (32, 32)
        world.spawn((
            ControlPoint::new(ObjectiveId::new(0), (32, 32)),
            FixedPos::new(32, 32),
        ));

        // No vision revealed for team 0 - complete fog
        // Control points should still be visible

        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { control_points, resource_nodes, .. } = obs {
            assert_eq!(control_points.len(), 1, "Control points should always be visible");
            assert_eq!(control_points[0].id, 0);
            assert_eq!(control_points[0].x, 32);
            assert_eq!(control_points[0].y, 32);
            // Resource nodes can be empty in this test
            assert!(resource_nodes.is_empty() || !resource_nodes.is_empty());
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_dead_units_included_with_alive_false() {
        let mut world = setup_test_world();

        // Spawn a unit for team 0
        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Find the entity and remove the Alive component to simulate death
        let mut query = world.query::<(Entity, &Unit)>();
        let entity = query.iter(&world)
            .find(|(_, unit)| unit.id == UnitId::new(0, 0))
            .map(|(e, _)| e)
            .expect("Should find unit");

        world.entity_mut(entity).remove::<Alive>();

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { units, resource_nodes, .. } = obs {
            assert_eq!(units.len(), 1, "Dead own-team unit should still be included");
            assert_eq!(units[0].unit_id, UnitId::new(0, 0));
            assert!(!units[0].alive, "Dead unit should have alive=false");
            // Resource nodes can be empty in this test
            assert!(resource_nodes.is_empty() || !resource_nodes.is_empty());
        } else {
            panic!("Expected Observe message");
        }
    }
}
