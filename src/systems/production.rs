use bevy_ecs::prelude::{Commands, Entity, Query, ResMut, Resource, Without};
use crate::components::building::{Building, ConstructionState, ProductionQueue, RallyPoint};
use crate::components::unit::{spawn_unit, UnitType, MovementTarget};
use crate::math::position::FixedPos;
use crate::components::unit::Health;
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::resources::map::GameMap;
use crate::types::event::GameEvent;
use crate::types::ids::{TeamId, UnitId};

/// NextUnitId resource - tracks next available unit ID per team
#[derive(Resource, Debug)]
pub struct NextUnitId {
    pub next_index: [u16; 2],  // Per team
}

impl NextUnitId {
    /// Get next unit ID for a team and increment the counter
    pub fn allocate(&mut self, team: u8) -> UnitId {
        let index = self.next_index[team as usize];
        self.next_index[team as usize] += 1;
        UnitId::new(team, index)
    }
}

/// Production system - processes building production queues and spawns units
///
/// Logic:
/// 1. Query all buildings with ProductionQueue, no ConstructionState (completed buildings only)
/// 2. Sort by BuildingId for deterministic processing order
/// 3. For each building with non-empty queue:
///    a. If current_timer is None and queue not empty: Start production (set timer from balance)
///    b. If current_timer > 0: Decrement by 1
///    c. If current_timer == 0: Check supply, find adjacent walkable cell, spawn unit, increment supply_used, pop queue, reset timer
/// 4. If no adjacent walkable cell or supply blocked, keep timer at 0 and retry next tick
pub fn production_system(
    mut commands: Commands,
    mut buildings: Query<(Entity, &Building, &mut ProductionQueue, &FixedPos, &Health, Option<&RallyPoint>), Without<ConstructionState>>,
    mut next_unit_id: ResMut<NextUnitId>,
    map: ResMut<GameMap>,
    balance: ResMut<BalanceConfig>,
    mut events: ResMut<EventLog>,
    mut team_resources: ResMut<TeamResources>,
) {
    // Collect buildings into sorted vec for deterministic processing
    let mut sorted_buildings: Vec<(u16, Entity)> = buildings
        .iter()
        .map(|(entity, building, _, _, _, _)| (building.id.0, entity))
        .collect();
    sorted_buildings.sort_by_key(|(id, _)| *id);

    // Process each building in deterministic order
    for (_building_id, entity) in sorted_buildings {
        // Get components for this building
        let Ok((_, building, mut queue, pos, _health, rally_point_opt)) = buildings.get_mut(entity) else {
            continue;
        };
        // Skip if queue is empty
        if queue.queue.is_empty() && queue.current_timer.is_none() {
            continue;
        }

        // Handle timer state
        match queue.current_timer {
            None => {
                // Start production if queue has items
                if !queue.queue.is_empty() {
                    let unit_type_str = &queue.queue[0];

                    // Get build time from balance config
                    let build_time = if unit_type_str == "Worker" {
                        balance.worker.stats.build_time
                    } else {
                        balance.units.get(unit_type_str)
                            .map(|c| c.stats.build_time)
                            .unwrap_or(50)
                    };
                    queue.current_timer = Some(build_time);
                }
            }
            Some(0) => {
                // Production complete - check supply, spawn unit adjacent to building
                if queue.queue.is_empty() {
                    // Queue was cleared somehow - reset timer
                    queue.current_timer = None;
                    continue;
                }

                let unit_type_str = queue.queue[0].clone();

                // Parse unit type first to get supply cost
                let unit_type = match unit_type_str.as_str() {
                    "Worker" => UnitType::Worker,
                    "Marine" => UnitType::Marine,
                    "Marauder" => UnitType::Marauder,
                    "Tank" => UnitType::Tank,
                    "Firebat" => UnitType::Firebat,
                    "Scout" => UnitType::Scout,
                    "Disruptor" => UnitType::Disruptor,
                    "Sniper" => UnitType::Sniper,
                    _ => {
                        // Unknown unit type - skip and remove from queue
                        queue.queue.remove(0);
                        queue.current_timer = None;
                        continue;
                    }
                };

                // Check supply before spawning
                let supply_cost = if unit_type_str == "Worker" {
                    balance.worker.cost.supply
                } else {
                    balance.units.get(&unit_type_str)
                        .map(|c| c.cost.supply)
                        .unwrap_or(1)
                };

                if !team_resources.has_supply(building.team.0, supply_cost) {
                    // Supply blocked - keep timer at 0, retry next tick
                    queue.current_timer = Some(0);
                    continue;
                }

                // Find adjacent walkable cell in clockwise spiral order
                let building_x = pos.x.to_num::<i32>().max(0) as usize;
                let building_y = pos.y.to_num::<i32>().max(0) as usize;
                let footprint_width = building.footprint.0;
                let footprint_height = building.footprint.1;

                let spawn_pos = find_adjacent_walkable_cell(
                    &map,
                    building_x,
                    building_y,
                    footprint_width,
                    footprint_height,
                );

                if let Some((spawn_x, spawn_y)) = spawn_pos {
                    // Allocate unit ID
                    let unit_id = next_unit_id.allocate(building.team.0);

                    // Spawn unit at adjacent position
                    let entity_id = spawn_unit(
                        &mut commands,
                        unit_type,
                        unit_id,
                        building.team,
                        FixedPos::new(spawn_x as i32, spawn_y as i32),
                    );

                    // Add Worker-specific components if this is a Worker
                    if unit_type == UnitType::Worker {
                        commands.entity(entity_id).insert((
                            crate::components::economy::Worker,
                            crate::components::economy::HarvestState::Idle,
                            crate::components::economy::CarriedCargo::default(),
                        ));
                    }

                    // Apply rally point if set
                    if let Some(rally_point) = rally_point_opt {
                        // Create path from spawn position to rally point
                        let path = vec![rally_point.position];
                        commands.entity(entity_id).insert(MovementTarget {
                            path,
                            path_index: 0,
                        });
                    }

                    // Increment supply used
                    team_resources.add_supply_used(building.team.0, supply_cost);

                    // Emit UnitProduced event (LOD1)
                    events.emit(GameEvent::UnitProduced {
                        unit_id,
                        unit_type: unit_type_str.clone(),
                        building_id: building.id.0,
                        team: building.team.0,
                        position: (spawn_x as u16, spawn_y as u16),
                    });

                    // Remove produced unit from queue
                    queue.queue.remove(0);

                    // Reset timer for next unit
                    queue.current_timer = None;
                } else {
                    // No adjacent walkable cell - keep timer at 0, retry next tick
                    queue.current_timer = Some(0);
                }
            }
            Some(n) => {
                // Decrement timer
                queue.current_timer = Some(n - 1);
            }
        }
    }
}

/// Find an adjacent walkable cell to a building footprint in clockwise spiral order
/// Returns the first walkable cell found, or None if all adjacent cells are blocked.
///
/// Scan order: top row left-to-right, right column top-to-bottom,
///             bottom row right-to-left, left column bottom-to-top
fn find_adjacent_walkable_cell(
    map: &GameMap,
    building_x: usize,
    building_y: usize,
    footprint_width: usize,
    footprint_height: usize,
) -> Option<(usize, usize)> {
    let map_width = map.width;
    let map_height = map.height;

    // Top row (left to right)
    if building_y > 0 {
        let y = building_y - 1;
        for x in building_x.saturating_sub(1)..=(building_x + footprint_width).min(map_width - 1) {
            if map.is_walkable(x, y) {
                return Some((x, y));
            }
        }
    }

    // Right column (top to bottom)
    if building_x + footprint_width < map_width {
        let x = building_x + footprint_width;
        for y in building_y.saturating_sub(1)..=(building_y + footprint_height).min(map_height - 1) {
            if map.is_walkable(x, y) {
                return Some((x, y));
            }
        }
    }

    // Bottom row (right to left)
    if building_y + footprint_height < map_height {
        let y = building_y + footprint_height;
        for x in (building_x.saturating_sub(1)..=(building_x + footprint_width).min(map_width - 1)).rev() {
            if map.is_walkable(x, y) {
                return Some((x, y));
            }
        }
    }

    // Left column (bottom to top)
    if building_x > 0 {
        let x = building_x - 1;
        for y in (building_y.saturating_sub(1)..=(building_y + footprint_height).min(map_height - 1)).rev() {
            if map.is_walkable(x, y) {
                return Some((x, y));
            }
        }
    }

    None
}

impl Default for ProductionQueue {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            current_timer: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::building::{Building, BuildingType};
    use crate::resources::balance::BalanceConfig;
    use crate::resources::map::GameMap;
    use crate::types::ids::BuildingId;

    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(GameMap::new(64, 64));
        world.insert_resource(BalanceConfig::load());
        world.insert_resource(NextUnitId { next_index: [11, 11] });
        world.insert_resource(TeamResources::new(100, 0, 0, 50)); // 50 supply cap
        world
    }

    #[test]
    fn test_production_timer_decrements() {
        let mut world = create_test_world();

        // Create a completed Barracks with queue
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Tank".to_string()],
                current_timer: Some(10),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Run production system
        world.run_system_once(production_system).unwrap();

        // Verify timer decremented
        let current_timer = {
            let mut query = world.query::<&ProductionQueue>();
            query.iter(&world).next().unwrap().current_timer
        };
        assert_eq!(current_timer, Some(9), "Timer should decrement");
    }

    #[test]
    fn test_production_starts_when_timer_none() {
        let mut world = create_test_world();

        // Create a completed Barracks with queue but no timer
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Tank".to_string()],
                current_timer: None,
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Run production system
        world.run_system_once(production_system).unwrap();

        // Verify timer was set from balance config
        let current_timer = {
            let mut query = world.query::<&ProductionQueue>();
            query.iter(&world).next().unwrap().current_timer
        };
        assert!(current_timer.is_some(), "Timer should be set");
        // Tank has build_time = 380 in balance.ron
        assert_eq!(current_timer.unwrap(), 380, "Timer should be 380 ticks for Tank");
    }

    #[test]
    fn test_unit_spawns_when_timer_reaches_zero() {
        let mut world = create_test_world();

        // Create a completed Barracks with timer at 1
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Tank".to_string()],
                current_timer: Some(1),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Count units before
        let units_before = world.query::<&crate::components::unit::Unit>().iter(&world).count();

        // Run production system twice (first tick: 1 -> 0, second tick: spawn)
        world.run_system_once(production_system).unwrap();
        world.flush();
        world.run_system_once(production_system).unwrap();
        world.flush();

        // Count units after
        let units_after = world.query::<&crate::components::unit::Unit>().iter(&world).count();

        assert_eq!(units_after, units_before + 1, "A new unit should be spawned");

        // Verify queue is now empty
        let (queue_empty, current_timer) = {
            let mut query = world.query::<&ProductionQueue>();
            let q = query.iter(&world).next().unwrap();
            (q.queue.is_empty(), q.current_timer)
        };
        assert!(queue_empty, "Queue should be empty after production");
        assert_eq!(current_timer, None, "Timer should be reset to None");
    }

    #[test]
    fn test_production_blocked_if_no_adjacent_walkable() {
        let mut world = create_test_world();

        // Block all adjacent cells
        {
            let mut map = world.resource_mut::<GameMap>();
            // Barracks at (10, 10) with footprint (3, 2) occupies cells (10,10), (11,10), (12,10), (10,11), (11,11), (12,11)
            // Block all adjacent cells
            for x in 9..=13 {
                for y in 9..=12 {
                    if !(x >= 10 && x < 13 && y >= 10 && y < 12) {
                        map.set_obstacle(x, y);
                    }
                }
            }
        }

        // Create a completed Barracks with timer at 1
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Tank".to_string()],
                current_timer: Some(1),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Count units before
        let units_before = world.query::<&crate::components::unit::Unit>().iter(&world).count();

        // Run production system
        world.run_system_once(production_system).unwrap();
        world.flush();

        // Count units after
        let units_after = world.query::<&crate::components::unit::Unit>().iter(&world).count();

        assert_eq!(units_after, units_before, "No unit should be spawned when blocked");

        // Verify timer stayed at 0 and queue not modified
        let (current_timer, queue_len) = {
            let mut query = world.query::<&ProductionQueue>();
            let q = query.iter(&world).next().unwrap();
            (q.current_timer, q.queue.len())
        };
        assert_eq!(current_timer, Some(0), "Timer should stay at 0");
        assert_eq!(queue_len, 1, "Queue should still have the unit");
    }

    #[test]
    fn test_queue_is_fifo() {
        let mut world = create_test_world();

        // Create a completed Barracks with multiple units queued
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Tank".to_string(), "Scout".to_string(), "Marine".to_string()],
                current_timer: Some(1),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Run production system twice (first tick: 1 -> 0, second tick: spawn)
        world.run_system_once(production_system).unwrap();
        world.flush();
        world.run_system_once(production_system).unwrap();
        world.flush();

        // Verify Tank was produced (first in queue)
        let unit_type = {
            let mut query = world.query::<&crate::components::unit::Unit>();
            query.iter(&world).next().unwrap().unit_type
        };
        assert_eq!(unit_type, UnitType::Tank, "First unit should be Tank");

        // Verify queue now has Scout at front
        let (queue_len, first_unit) = {
            let mut query = world.query::<&ProductionQueue>();
            let q = query.iter(&world).next().unwrap();
            (q.queue.len(), q.queue.get(0).cloned())
        };
        assert_eq!(queue_len, 2, "Queue should have 2 remaining units");
        assert_eq!(first_unit.as_deref(), Some("Scout"), "Scout should now be at front of queue");
    }

    #[test]
    fn test_find_adjacent_walkable_cell_clockwise_order() {
        let map = GameMap::new(64, 64);

        // Building at (10, 10) with footprint (3, 2)
        // Top row: y=9, x=9 to 13
        // Right column: x=13, y=9 to 12
        // Bottom row: y=12, x=13 to 9
        // Left column: x=9, y=12 to 9

        // All cells clear - should return top-left corner (9, 9)
        let result = find_adjacent_walkable_cell(&map, 10, 10, 3, 2);
        assert_eq!(result, Some((9, 9)), "Should return first walkable cell (top-left)");
    }

    #[test]
    fn test_supply_blocks_production() {
        let mut world = create_test_world();

        // Set supply to cap (supply_used = supply_cap)
        {
            let mut resources = world.resource_mut::<TeamResources>();
            resources.supply_used[0] = 50;  // Cap is 50, so no room
        }

        // Create a completed Barracks with timer at 1 (about to spawn)
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Marine".to_string()],  // Costs 1 supply
                current_timer: Some(1),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Count units before
        let units_before = world.query::<&crate::components::unit::Unit>().iter(&world).count();

        // Run production system (timer: 1 -> 0)
        world.run_system_once(production_system).unwrap();
        world.flush();

        // Run again (timer: 0, should check supply and block)
        world.run_system_once(production_system).unwrap();
        world.flush();

        // Count units after
        let units_after = world.query::<&crate::components::unit::Unit>().iter(&world).count();

        assert_eq!(units_after, units_before, "No unit should spawn when supply blocked");

        // Verify timer stayed at 0 and queue not empty
        let (current_timer, queue_len) = {
            let mut query = world.query::<&ProductionQueue>();
            let q = query.iter(&world).next().unwrap();
            (q.current_timer, q.queue.len())
        };
        assert_eq!(current_timer, Some(0), "Timer should stay at 0 when supply blocked");
        assert_eq!(queue_len, 1, "Queue should still have the unit");
    }

    #[test]
    fn test_supply_unblocks_when_freed() {
        let mut world = create_test_world();

        // Set supply to cap initially
        {
            let mut resources = world.resource_mut::<TeamResources>();
            resources.supply_used[0] = 50;  // Cap is 50
        }

        // Create a completed Barracks with timer at 0 (ready to spawn, but blocked)
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Marine".to_string()],
                current_timer: Some(0),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Run production - should be blocked
        world.run_system_once(production_system).unwrap();
        world.flush();

        let units_before = world.query::<&crate::components::unit::Unit>().iter(&world).count();
        assert_eq!(units_before, 0, "Should still be blocked");

        // Free up supply
        {
            let mut resources = world.resource_mut::<TeamResources>();
            resources.free_supply(0, 3);  // Free 3 supply (now 47/50)
        }

        // Run production again - should now spawn
        world.run_system_once(production_system).unwrap();
        world.flush();

        let units_after = world.query::<&crate::components::unit::Unit>().iter(&world).count();
        assert_eq!(units_after, 1, "Unit should spawn after supply freed");

        // Verify supply_used incremented
        let supply_used = {
            let resources = world.resource::<TeamResources>();
            resources.supply_used[0]
        };
        assert_eq!(supply_used, 48, "Supply used should be 48 (47 + 1 from Marine)");
    }

    #[test]
    fn test_spawned_unit_moves_to_rally_point() {
        let mut world = create_test_world();

        // Create a completed Barracks with RallyPoint
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Marine".to_string()],
                current_timer: Some(1),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
            RallyPoint {
                position: (30, 30),
            },
        )).id();
        world.flush();

        // Run production system twice (first tick: 1 -> 0, second tick: spawn)
        world.run_system_once(production_system).unwrap();
        world.flush();
        world.run_system_once(production_system).unwrap();
        world.flush();

        // Verify unit was spawned with MovementTarget
        let has_movement_target = {
            let mut query = world.query::<(&crate::components::unit::Unit, &MovementTarget)>();
            query.iter(&world).next().is_some()
        };
        assert!(has_movement_target, "Spawned unit should have MovementTarget when rally point is set");

        // Verify the target is the rally point
        let target = {
            let mut query = world.query::<&MovementTarget>();
            let mt = query.iter(&world).next().unwrap();
            mt.path[0]
        };
        assert_eq!(target, (30, 30), "MovementTarget should point to rally point");
    }

    #[test]
    fn test_spawned_unit_no_rally_stays() {
        let mut world = create_test_world();

        // Create a completed Barracks WITHOUT RallyPoint
        let _building = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec!["Marine".to_string()],
                current_timer: Some(1),
            },
            FixedPos::new(10, 10),
            Health {
                current: crate::math::combat::Hp::from_num(1000),
                max: crate::math::combat::Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Run production system twice (first tick: 1 -> 0, second tick: spawn)
        world.run_system_once(production_system).unwrap();
        world.flush();
        world.run_system_once(production_system).unwrap();
        world.flush();

        // Verify unit was spawned
        let units_count = world.query::<&crate::components::unit::Unit>().iter(&world).count();
        assert_eq!(units_count, 1, "A unit should be spawned");

        // Verify no MovementTarget was added
        let has_movement_target = {
            let mut query = world.query::<(&crate::components::unit::Unit, &MovementTarget)>();
            query.iter(&world).next().is_some()
        };
        assert!(!has_movement_target, "Spawned unit should NOT have MovementTarget when no rally point is set");
    }
}
