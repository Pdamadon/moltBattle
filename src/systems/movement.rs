use bevy_ecs::prelude::{Commands, Entity, Query, Res, ResMut, With};
use crate::components::abilities::{SiegeMode, Slowed};
use crate::components::unit::{Alive, MovementTarget, Unit};
use crate::math::position::{FixedPos, FixedVel, Vel};
use crate::resources::events::EventLog;
use crate::resources::map::GameMap;
use crate::resources::occupancy::OccupancyGrid;
use crate::types::event::GameEvent;

/// Movement system - moves units along their A* paths each tick
pub fn movement_system(
    mut query: Query<(&Unit, &mut FixedPos, &mut FixedVel, &mut MovementTarget, Option<&Slowed>, Option<&SiegeMode>), With<Alive>>,
    _map: Res<GameMap>,
    mut events: ResMut<EventLog>,
) {
    for (unit, mut pos, mut vel, mut target, slowed, siege_mode) in query.iter_mut() {
        // Siege Mode immobilizes Tank
        if let Some(siege) = siege_mode {
            if siege.is_active || siege.is_transforming {
                // Tank is immobile in siege mode or during transformation
                *vel = FixedVel::zero();
                continue;
            }
        }

        // Check if we've finished the path
        if target.path.is_empty() || target.path_index >= target.path.len() {
            // Arrived at destination, clear velocity
            *vel = FixedVel::zero();
            continue;
        }

        // Get next waypoint from path
        let waypoint = target.path[target.path_index];
        let waypoint_pos = FixedPos::new(waypoint.0 as i32, waypoint.1 as i32);

        // Calculate direction vector to waypoint
        let dx = waypoint_pos.x - pos.x;
        let dy = waypoint_pos.y - pos.y;

        // Calculate distance to waypoint (squared to avoid sqrt)
        let distance_squared = dx * dx + dy * dy;

        // Get unit's speed from stats
        let stats = unit.unit_type.stats();
        let base_speed = stats.move_speed;

        // Apply Slowed effect if present
        let speed = if let Some(slow) = slowed {
            // Reduce speed by slow_percent: effective_speed = base_speed * (100 - slow_percent) / 100
            base_speed * Vel::from_num(100 - slow.speed_reduction_pct) / Vel::from_num(100)
        } else {
            base_speed
        };

        let speed_squared = speed * speed;

        // Check if we can reach the waypoint this tick
        if distance_squared <= speed_squared {
            // Snap to waypoint
            let old_pos = (pos.x.to_num::<u16>(), pos.y.to_num::<u16>());
            *pos = waypoint_pos;
            target.path_index += 1;

            // Update velocity to reflect movement direction
            vel.dx = dx;
            vel.dy = dy;

            // Emit UnitMoved event (LOD0)
            events.emit(GameEvent::UnitMoved {
                unit_id: unit.id,
                from: old_pos,
                to: (waypoint.0 as u16, waypoint.1 as u16),
            });
        } else {
            // Move toward waypoint by speed distance
            // Normalize direction vector and scale by speed
            let distance = (distance_squared).sqrt();
            let normalized_dx = dx / distance;
            let normalized_dy = dy / distance;

            let old_pos = (pos.x.to_num::<u16>(), pos.y.to_num::<u16>());

            pos.x += normalized_dx * speed;
            pos.y += normalized_dy * speed;

            // Update velocity to reflect movement direction
            vel.dx = normalized_dx * speed;
            vel.dy = normalized_dy * speed;

            // Emit UnitMoved event (LOD0)
            let new_pos = (pos.x.to_num::<u16>(), pos.y.to_num::<u16>());
            events.emit(GameEvent::UnitMoved {
                unit_id: unit.id,
                from: old_pos,
                to: new_pos,
            });
        }
    }
}

/// Helper function to assign movement target with occupancy-weighted A* pathfinding
/// This is called by command-processing, NOT by movement_system
pub fn assign_movement_target(
    commands: &mut Commands,
    entity: Entity,
    map: &GameMap,
    occupancy: &OccupancyGrid,
    from: (usize, usize),
    to: (usize, usize),
) {
    // Calculate occupancy-weighted A* path
    if let Some((path, _cost)) = map.find_path_weighted(from, to, occupancy) {
        // A* includes start position in path, so start at index 1 if path begins at 'from'
        let start_index = if !path.is_empty() && path[0] == from { 1 } else { 0 };

        // Add MovementTarget component with the path
        commands.entity(entity).insert(MovementTarget {
            path,
            path_index: start_index,
        });
    }
    // If no path found, do nothing (unit stays put)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::position::Pos;
    use crate::types::ids::{TeamId, UnitId};

    use crate::resources::occupancy::OccupancyGrid;

    /// Helper function to create a test world with required resources
    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(GameMap::new(64, 64));
        world.insert_resource(EventLog::new());
        world.insert_resource(OccupancyGrid::new());
        world
    }

    #[test]
    fn test_unit_moves_along_path() {
        let mut world = create_test_world();

        // Spawn unit at (0, 0)
        let unit_id = UnitId::new(0, 0);
        let team_id = TeamId::new(0);
        let start_pos = FixedPos::new(0, 0);

        spawn_unit(&mut world.commands(), UnitType::Scout, unit_id, team_id, start_pos);
        world.flush();

        // Assign movement target to (3, 0)
        let mut query = world.query::<Entity>();
        let entity_id = query.iter(&world).next().unwrap();
        drop(query);

        // Compute path first (immutable borrow)
        let path = {
            let map = world.resource::<GameMap>();
            map.find_path((0, 0), (3, 0)).map(|(p, _)| p)
        };

        // Then insert component (mutable borrow)
        if let Some(path) = path {
            // A* includes start position, so start at index 1
            let start_index = if !path.is_empty() && path[0] == (0, 0) { 1 } else { 0 };
            world.commands().entity(entity_id).insert(MovementTarget {
                path,
                path_index: start_index,
            });
        }
        world.flush();

        // Run movement system for 20+ ticks
        for _ in 0..30 {
            world.run_system_once(movement_system).unwrap();
        }

        // Verify unit reached destination
        let (_, final_pos, _, target) = world
            .query::<(&Unit, &FixedPos, &FixedVel, &MovementTarget)>()
            .iter(&world)
            .next()
            .unwrap();

        // Should be at or near (3, 0)
        let target_x = Pos::from_num(3);
        let target_y = Pos::from_num(0);

        assert!(
            (final_pos.x - target_x).abs() < Pos::from_num(0.1),
            "X position should be near 3, got {}",
            final_pos.x
        );
        assert!(
            (final_pos.y - target_y).abs() < Pos::from_num(0.1),
            "Y position should be near 0, got {}",
            final_pos.y
        );

        // Path should be complete or nearly complete
        assert!(
            target.path_index >= target.path.len() - 1,
            "Path should be mostly complete"
        );
    }

    #[test]
    fn test_unit_speed_varies_by_type() {
        let mut world = create_test_world();

        // Spawn a Scout and a Tank at the same position
        let scout_id = UnitId::new(0, 0);
        let tank_id = UnitId::new(0, 1);
        let team_id = TeamId::new(0);
        let start_pos = FixedPos::new(10, 10);

        spawn_unit(&mut world.commands(), UnitType::Scout, scout_id, team_id, start_pos);
        spawn_unit(&mut world.commands(), UnitType::Tank, tank_id, team_id, start_pos);
        world.flush();

        // Get entity IDs
        let mut query = world.query::<Entity>();
        let entities: Vec<_> = query.iter(&world).collect();
        let scout_entity = entities[0];
        let tank_entity = entities[1];
        drop(query);

        // Assign same destination to both
        let path = {
            let map = world.resource::<GameMap>();
            map.find_path((10, 10), (20, 10)).map(|(p, _)| p)
        };

        if let Some(path) = path {
            // A* includes start position, so start at index 1
            let start_index = if !path.is_empty() && path[0] == (10, 10) { 1 } else { 0 };
            world.commands().entity(scout_entity).insert(MovementTarget {
                path: path.clone(),
                path_index: start_index,
            });
            world.commands().entity(tank_entity).insert(MovementTarget {
                path,
                path_index: start_index,
            });
        }
        world.flush();

        // Run movement system for 1 tick
        world.run_system_once(movement_system).unwrap();

        // Get positions
        let mut query = world.query::<(&Unit, &FixedPos)>();
        let units: Vec<_> = query.iter(&world).collect();

        let scout_pos = units.iter().find(|(u, _)| u.id == scout_id).unwrap().1;
        let tank_pos = units.iter().find(|(u, _)| u.id == tank_id).unwrap().1;

        // Scout should have moved farther than Tank
        let scout_distance = scout_pos.x - start_pos.x;
        let tank_distance = tank_pos.x - start_pos.x;

        assert!(
            scout_distance > tank_distance,
            "Scout (speed {}) should move faster than Tank (speed {}). Scout moved {}, Tank moved {}",
            UnitType::Scout.stats().move_speed,
            UnitType::Tank.stats().move_speed,
            scout_distance,
            tank_distance
        );
    }

    #[test]
    fn test_dead_units_dont_move() {
        let mut world = create_test_world();

        // Spawn unit
        let unit_id = UnitId::new(0, 0);
        let team_id = TeamId::new(0);
        let start_pos = FixedPos::new(5, 5);

        spawn_unit(&mut world.commands(), UnitType::Scout, unit_id, team_id, start_pos);
        world.flush();

        // Get entity and remove Alive component (simulate death)
        let mut query = world.query::<Entity>();
        let entity_id = query.iter(&world).next().unwrap();
        drop(query);

        world.commands().entity(entity_id).remove::<Alive>();
        world.flush();

        // Assign movement target
        let path = {
            let map = world.resource::<GameMap>();
            map.find_path((5, 5), (10, 10)).map(|(p, _)| p)
        };

        if let Some(path) = path {
            // A* includes start position, so start at index 1
            let start_index = if !path.is_empty() && path[0] == (5, 5) { 1 } else { 0 };
            world.commands().entity(entity_id).insert(MovementTarget {
                path,
                path_index: start_index,
            });
        }
        world.flush();

        // Run movement system
        world.run_system_once(movement_system).unwrap();

        // Verify position unchanged (query without Alive filter to see dead unit)
        let mut query = world.query::<(&Unit, &FixedPos)>();
        let (_, pos) = query.iter(&world).next().unwrap();

        assert_eq!(pos.x, start_pos.x, "Dead unit X should not change");
        assert_eq!(pos.y, start_pos.y, "Dead unit Y should not change");
    }

    #[test]
    fn test_slowed_unit_moves_slower() {
        use crate::components::abilities::Slowed;
        let mut world = create_test_world();

        // Spawn two units at the same position
        let normal_id = UnitId::new(0, 0);
        let slowed_id = UnitId::new(0, 1);
        let team_id = TeamId::new(0);
        let start_pos = FixedPos::new(10, 10);

        let normal_entity = spawn_unit(&mut world.commands(), UnitType::Marine, normal_id, team_id, start_pos);
        let slowed_entity = spawn_unit(&mut world.commands(), UnitType::Marine, slowed_id, team_id, start_pos);
        world.flush();

        // Add Slowed component to one unit (30% slow = 70% speed)
        world.entity_mut(slowed_entity).insert(Slowed {
            duration_remaining: 10,
            speed_reduction_pct: 30,
        });

        // Assign same destination to both
        let path = {
            let map = world.resource::<GameMap>();
            map.find_path((10, 10), (20, 10)).map(|(p, _)| p)
        };

        if let Some(path) = path {
            let start_index = if !path.is_empty() && path[0] == (10, 10) { 1 } else { 0 };
            world.commands().entity(normal_entity).insert(MovementTarget {
                path: path.clone(),
                path_index: start_index,
            });
            world.commands().entity(slowed_entity).insert(MovementTarget {
                path,
                path_index: start_index,
            });
        }
        world.flush();

        // Run movement system for 1 tick
        world.run_system_once(movement_system).unwrap();

        // Get positions
        let mut query = world.query::<(&Unit, &FixedPos)>();
        let units: Vec<_> = query.iter(&world).collect();

        let normal_pos = units.iter().find(|(u, _)| u.id == normal_id).unwrap().1;
        let slowed_pos = units.iter().find(|(u, _)| u.id == slowed_id).unwrap().1;

        // Normal unit should have moved farther than slowed unit
        let normal_distance = normal_pos.x - start_pos.x;
        let slowed_distance = slowed_pos.x - start_pos.x;

        assert!(
            slowed_distance < normal_distance,
            "Slowed unit should move slower than normal unit. Normal moved {}, Slowed moved {}",
            normal_distance,
            slowed_distance
        );

        // Slowed unit should move at approximately 70% speed
        let expected_ratio = Vel::from_num(70) / Vel::from_num(100);
        let actual_ratio = slowed_distance / normal_distance;
        let tolerance = Vel::from_num(0.1); // 10% tolerance

        assert!(
            (actual_ratio - expected_ratio).abs() < tolerance,
            "Slowed unit should move at ~70% speed. Expected ratio {}, got {}",
            expected_ratio,
            actual_ratio
        );
    }

    #[test]
    fn test_siege_mode_blocks_movement() {
        use crate::components::abilities::SiegeMode;
        use crate::components::unit::{spawn_unit, UnitType};

        let mut world = World::new();
        world.insert_resource(GameMap::new(64, 64));
        world.insert_resource(EventLog::new());

        // Spawn Tank with Siege Mode active
        let tank = spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Activate Siege Mode
        if let Some(mut siege) = world.get_mut::<SiegeMode>(tank) {
            siege.is_active = true;
            siege.is_transforming = false;
        }

        // Add movement target
        world.entity_mut(tank).insert(MovementTarget {
            path: vec![(15, 10)],
            path_index: 0,
        });

        let initial_pos = *world.get::<FixedPos>(tank).unwrap();

        // Run movement system
        world.run_system_once(movement_system);

        // Verify position unchanged
        let final_pos = *world.get::<FixedPos>(tank).unwrap();
        assert_eq!(initial_pos, final_pos, "Tank in Siege Mode should not move");

        // Verify velocity is zero
        let vel = world.get::<FixedVel>(tank).unwrap();
        assert_eq!(vel.dx, Vel::from_num(0), "Siege Mode should zero velocity");
        assert_eq!(vel.dy, Vel::from_num(0), "Siege Mode should zero velocity");
    }
}
