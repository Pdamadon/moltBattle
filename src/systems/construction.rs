use bevy_ecs::prelude::{Commands, Entity, Query, Res, ResMut, With, Without};
use crate::components::building::{Building, ConstructionState, TownHall};
use crate::components::economy::HarvestState;
use crate::components::unit::{Alive, Health};
use crate::math::combat::{Dmg, Hp};
use crate::math::position::FixedPos;
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::resources::map::GameMap;
use crate::types::event::GameEvent;

/// TurretCooldown component — tracks turret attack cooldown
#[derive(bevy_ecs::prelude::Component, Debug)]
pub struct TurretCooldown {
    pub ticks_remaining: u32,
}

/// Construction system - progresses buildings under construction
///
/// Logic:
/// 1. For each building with ConstructionState, check if constructor worker still exists
/// 2. If worker is still in HarvestState::Building targeting this building, increment progress
/// 3. Update HP to scale from 10% to 100% based on progress
/// 4. When progress reaches 100%, remove ConstructionState, restore worker to Idle, and add supply cap if building provides supply
pub fn construction_system(
    mut commands: Commands,
    mut buildings: Query<(Entity, &Building, &mut ConstructionState, &mut Health)>,
    mut workers: Query<&mut HarvestState>,
    mut events: ResMut<EventLog>,
    mut team_resources: ResMut<TeamResources>,
    balance: Res<BalanceConfig>,
) {
    for (building_entity, building, mut construction, mut health) in buildings.iter_mut() {
        // Check if constructor worker still exists and is in Building state
        let worker_valid = workers
            .get_mut(construction.constructor)
            .ok()
            .map_or(false, |worker_state| {
                matches!(worker_state.as_ref(), HarvestState::Building { target } if *target == building_entity)
            });

        if !worker_valid {
            // Construction pauses if worker died or was reassigned
            continue;
        }

        // Increment progress (clamped to 100)
        construction.progress = (construction.progress + construction.build_rate).min(100);

        // Update HP: 10% base + (progress * 90 / 100)
        // HP fraction ranges from 10 (at 0% progress) to 100 (at 100% progress)
        let hp_fraction = 10 + (construction.progress * 90 / 100);
        // Calculate current HP as fraction of max
        // Use i64 for intermediate calculation to avoid overflow
        let max_hp_i64 = health.max.to_num::<i64>();
        let current_hp_i64 = (max_hp_i64 * hp_fraction as i64) / 100;
        health.current = Hp::from_num(current_hp_i64);

        // Emit ConstructionProgress event (LOD0)
        events.emit(GameEvent::ConstructionProgress {
            building_id: building.id.0,
            progress: construction.progress,
            current_hp: health.current.to_num::<i32>(),
        });

        // Check if construction is complete
        if construction.progress >= 100 {
            // Set health to max
            health.current = health.max;

            // Add supply cap if building provides supply
            if let Some(building_config) = balance.buildings.get(building.building_type.balance_key()) {
                if building_config.stats.provides_supply > 0 {
                    team_resources.add_supply_cap(building.team.0, building_config.stats.provides_supply);
                }
            }

            // Remove ConstructionState component
            commands.entity(building_entity).remove::<ConstructionState>();

            // Return worker to Idle state
            if let Ok(mut worker_state) = workers.get_mut(construction.constructor) {
                *worker_state = HarvestState::Idle;
            }

            // Emit BuildingComplete event (LOD1)
            events.emit(GameEvent::BuildingComplete {
                building_id: building.id.0,
                building_type: format!("{:?}", building.building_type),
                team: building.team.0,
            });
        }
    }
}

/// Building destruction system - handles buildings at 0 HP
///
/// Logic:
/// 1. For each building with Health <= 0:
/// 2. Deregister building footprint from GameMap
/// 3. If building has ConstructionState, set constructor worker to Idle
/// 4. Adjust supply cap if building provided supply
/// 5. If building is a TownHall, remove the TownHall component marker
/// 6. Emit BuildingDestroyed event
/// 7. Despawn the building entity
pub fn building_destruction_system(
    mut commands: Commands,
    buildings: Query<(Entity, &Building, &Health, Option<&ConstructionState>, Option<&TownHall>)>,
    mut workers: Query<&mut HarvestState>,
    mut map: ResMut<GameMap>,
    mut events: ResMut<EventLog>,
    mut team_resources: ResMut<TeamResources>,
    balance: Res<BalanceConfig>,
) {
    for (entity, building, health, construction_state, town_hall) in buildings.iter() {
        if health.current <= Hp::from_num(0) {
            // Deregister building footprint from map
            map.deregister_building(
                building.position.0,
                building.position.1,
                building.footprint.0,
                building.footprint.1,
            );

            // If under construction, return worker to Idle
            if let Some(construction) = construction_state {
                if let Ok(mut worker_state) = workers.get_mut(construction.constructor) {
                    *worker_state = HarvestState::Idle;
                }
            }

            // Adjust supply cap if building provided supply
            if let Some(building_config) = balance.buildings.get(building.building_type.balance_key()) {
                if building_config.stats.provides_supply > 0 {
                    team_resources.remove_supply_cap(building.team.0, building_config.stats.provides_supply);
                }
            }

            // If this is a TownHall, remove the TownHall component entity marker
            // (The TownHall component is on the same entity, so removing it happens via despawn)
            if town_hall.is_some() {
                // TownHall marker will be removed by despawn
            }

            // Emit BuildingDestroyed event (LOD1)
            events.emit(GameEvent::BuildingDestroyed {
                building_id: building.id.0,
                building_type: format!("{:?}", building.building_type),
                team: building.team.0,
                position: (building.position.0 as u16, building.position.1 as u16),
            });

            // Despawn the building entity
            commands.entity(entity).despawn();
        }
    }
}

/// Turret attack system - auto-attacks nearest enemy unit
///
/// Logic:
/// 1. For each completed Turret (building_type == Turret, no ConstructionState):
/// 2. Decrement cooldown if > 0
/// 3. If cooldown == 0, find nearest enemy unit within range 5
/// 4. Deal 15 damage to the target
/// 5. Reset cooldown to 10 ticks
pub fn turret_attack_system(
    mut commands: Commands,
    mut turrets: Query<(Entity, &Building, &FixedPos, Option<&mut TurretCooldown>), Without<ConstructionState>>,
    mut targets: Query<(Entity, &crate::components::unit::Unit, &FixedPos, &mut Health), With<Alive>>,
    mut events: ResMut<EventLog>,
) {
    for (turret_entity, building, _turret_pos, cooldown) in turrets.iter_mut() {
        // Only Turret buildings attack
        if building.building_type != crate::components::building::BuildingType::Turret {
            continue;
        }

        // Handle cooldown
        if let Some(mut cd) = cooldown {
            if cd.ticks_remaining > 0 {
                cd.ticks_remaining -= 1;
                continue;
            }
        } else {
            // First time - add cooldown component starting at 0
            commands.entity(turret_entity).insert(TurretCooldown {
                ticks_remaining: 0,
            });
            continue;
        }

        // Calculate turret center position
        let turret_center_x = building.position.0 + building.footprint.0 / 2;
        let turret_center_y = building.position.1 + building.footprint.1 / 2;

        // Find enemy units within range 5 (Manhattan distance)
        let mut valid_targets: Vec<_> = targets
            .iter_mut()
            .filter(|(_, unit, _, _)| unit.team != building.team)
            .map(|(entity, unit, pos, health)| {
                let target_x = pos.x.to_num::<i32>().max(0) as usize;
                let target_y = pos.y.to_num::<i32>().max(0) as usize;

                let dx = if target_x > turret_center_x {
                    target_x - turret_center_x
                } else {
                    turret_center_x - target_x
                };
                let dy = if target_y > turret_center_y {
                    target_y - turret_center_y
                } else {
                    turret_center_y - target_y
                };
                let manhattan_distance = dx + dy;

                (entity, unit, health, manhattan_distance)
            })
            .filter(|(_, _, _, dist)| *dist <= 5)
            .collect();

        if valid_targets.is_empty() {
            continue;
        }

        // Sort by distance, then by UnitId for determinism
        valid_targets.sort_by(|a, b| {
            a.3.cmp(&b.3) // Compare distance
                .then_with(|| a.1.id.cmp(&b.1.id)) // Tiebreak by UnitId
        });

        // Attack the closest target
        let (_target_entity, target_unit, mut target_health, _) = valid_targets.remove(0);

        // Deal 15 damage
        let damage = Dmg::from_num(15);
        target_health.current -= damage;

        // Emit DamageDealt event (LOD0)
        events.emit(GameEvent::DamageDealt {
            attacker_id: crate::types::ids::UnitId::new(building.team.0, building.id.0), // Use building ID as attacker
            target_id: target_unit.id,
            damage: damage.to_num::<i32>(),
            remaining_hp: target_health.current.to_num::<i32>(),
        });

        // Reset cooldown to 10
        commands.entity(turret_entity).insert(TurretCooldown {
            ticks_remaining: 10,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::building::BuildingType;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::resources::map::GameMap;
    use crate::types::ids::{BuildingId, TeamId, UnitId};

    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(GameMap::new(64, 64));
        world.insert_resource(TeamResources::default());
        world.insert_resource(BalanceConfig::load());
        world
    }

    #[test]
    fn test_construction_progress_increments() {
        let mut world = create_test_world();

        // Spawn a worker
        let worker = spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        let worker_entity = world.query::<Entity>().iter(&world).next().unwrap();

        // Create a building under construction
        let building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ConstructionState {
                progress: 0,
                constructor: worker_entity,
                build_rate: 10,
            },
            Health {
                current: Hp::from_num(100),
                max: Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Set worker to Building state
        {
            let mut query = world.query::<&mut HarvestState>();
            if let Ok(mut state) = query.get_mut(&mut world, worker_entity) {
                *state = HarvestState::Building { target: building_entity };
            } else {
                world.commands().entity(worker_entity).insert(HarvestState::Building { target: building_entity });
            }
        }
        world.flush();

        // Run construction system
        world.run_system_once(construction_system).unwrap();

        // Verify progress incremented
        let mut query = world.query::<&ConstructionState>();
        let construction = query.get(&world, building_entity).unwrap();
        assert_eq!(construction.progress, 10, "Progress should increment by build_rate");
    }

    #[test]
    fn test_hp_scales_from_10_to_100() {
        let mut world = create_test_world();

        let worker_entity = world.spawn((HarvestState::Idle,)).id();

        let building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ConstructionState {
                progress: 0,
                constructor: worker_entity,
                build_rate: 50,
            },
            Health {
                current: Hp::from_num(100), // 10% of 1000
                max: Hp::from_num(1000),
            },
        )).id();
        world.flush();

        world.commands().entity(worker_entity).insert(HarvestState::Building { target: building_entity });
        world.flush();

        // Check HP at 0% progress (should be 10%)
        {
            let mut query = world.query::<&Health>();
            let health = query.get(&world, building_entity).unwrap();
            assert_eq!(health.current, Hp::from_num(100), "Initial HP should be 10% of max");
        }

        // Run construction once (progress -> 50)
        world.run_system_once(construction_system).unwrap();

        // Check HP at 50% progress (should be 55%)
        {
            let mut query = world.query::<&Health>();
            let health = query.get(&world, building_entity).unwrap();
            let expected = Hp::from_num(550); // 10 + (50 * 90 / 100) = 55% of 1000
            assert_eq!(health.current, expected, "HP should be 55% at 50% progress");
        }

        // Run construction again (progress -> 100)
        world.run_system_once(construction_system).unwrap();

        // Check HP at 100% progress (should be 100%)
        {
            let mut query = world.query::<&Health>();
            let health = query.get(&world, building_entity).unwrap();
            assert_eq!(health.current, Hp::from_num(1000), "HP should be 100% at completion");
        }
    }

    #[test]
    fn test_construction_completes_and_removes_state() {
        let mut world = create_test_world();

        let worker_entity = world.spawn((HarvestState::Idle,)).id();

        let building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ConstructionState {
                progress: 90,
                constructor: worker_entity,
                build_rate: 20,
            },
            Health {
                current: Hp::from_num(100),
                max: Hp::from_num(1000),
            },
        )).id();
        world.flush();

        world.commands().entity(worker_entity).insert(HarvestState::Building { target: building_entity });
        world.flush();

        // Run construction system
        world.run_system_once(construction_system).unwrap();
        world.flush();

        // Verify ConstructionState removed
        {
            let mut query = world.query::<&ConstructionState>();
            assert!(query.get(&world, building_entity).is_err(), "ConstructionState should be removed");
        }

        // Verify worker returned to Idle
        {
            let mut query = world.query::<&HarvestState>();
            let state = query.get(&world, worker_entity).unwrap();
            assert_eq!(*state, HarvestState::Idle, "Worker should return to Idle");
        }
    }

    #[test]
    fn test_construction_pauses_if_worker_not_building() {
        let mut world = create_test_world();

        let worker_entity = world.spawn((HarvestState::Idle,)).id();

        let building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ConstructionState {
                progress: 10,
                constructor: worker_entity,
                build_rate: 10,
            },
            Health {
                current: Hp::from_num(100),
                max: Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Worker is Idle, not Building
        world.commands().entity(worker_entity).insert(HarvestState::Idle);
        world.flush();

        // Run construction system
        world.run_system_once(construction_system).unwrap();

        // Verify progress did NOT increment
        let mut query = world.query::<&ConstructionState>();
        let construction = query.get(&world, building_entity).unwrap();
        assert_eq!(construction.progress, 10, "Progress should not increment when worker is not building");
    }

    #[test]
    fn test_building_destruction_removes_entity() {
        let mut world = create_test_world();

        // Create a building at 0 HP
        let building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(0),
                max: Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Run destruction system
        world.run_system_once(building_destruction_system).unwrap();
        world.flush();

        // Verify building entity despawned
        assert!(world.get_entity(building_entity).is_err(), "Building should be despawned");
    }

    #[test]
    fn test_building_destruction_deregisters_footprint() {
        let mut world = create_test_world();

        // Register building footprint
        {
            let mut map = world.resource_mut::<GameMap>();
            map.register_building(10, 10, 3, 2);
        }

        // Verify footprint is blocked
        {
            let map = world.resource::<GameMap>();
            assert!(!map.is_walkable(10, 10), "Footprint should be blocked");
            assert!(!map.is_walkable(11, 10), "Footprint should be blocked");
        }

        // Create a building at 0 HP
        let building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(0),
                max: Hp::from_num(1000),
            },
        )).id();
        world.flush();

        // Run destruction system
        world.run_system_once(building_destruction_system).unwrap();

        // Verify footprint is now walkable
        {
            let map = world.resource::<GameMap>();
            assert!(map.is_walkable(10, 10), "Footprint should be walkable after destruction");
            assert!(map.is_walkable(11, 10), "Footprint should be walkable after destruction");
        }
    }

    #[test]
    fn test_construction_completion_adds_supply_cap() {
        let mut world = create_test_world();

        // Set initial supply cap
        {
            let mut team_resources = world.resource_mut::<TeamResources>();
            team_resources.supply_cap[0] = 10;
        }

        let worker_entity = world.spawn((HarvestState::Idle,)).id();

        // Create a SupplyDepot under construction (provides 10 supply from balance config)
        let building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::SupplyDepot,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (2, 2),
                vision_radius: 5,
            },
            ConstructionState {
                progress: 90,
                constructor: worker_entity,
                build_rate: 20,
            },
            Health {
                current: Hp::from_num(100),
                max: Hp::from_num(500),
            },
        )).id();
        world.flush();

        world.commands().entity(worker_entity).insert(HarvestState::Building { target: building_entity });
        world.flush();

        // Run construction system (should complete)
        world.run_system_once(construction_system).unwrap();
        world.flush();

        // Verify supply cap increased by 10
        {
            let team_resources = world.resource::<TeamResources>();
            assert_eq!(team_resources.supply_cap[0], 20, "Supply cap should increase by 10 when SupplyDepot completes");
        }
    }

    #[test]
    fn test_supply_depot_destruction_reduces_cap() {
        let mut world = create_test_world();

        // Set initial supply state
        {
            let mut team_resources = world.resource_mut::<TeamResources>();
            team_resources.supply_cap[0] = 30;
            team_resources.supply_used[0] = 15;
        }

        // Create a completed SupplyDepot at 0 HP
        let _building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::SupplyDepot,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (2, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(0),
                max: Hp::from_num(500),
            },
        )).id();
        world.flush();

        // Run destruction system
        world.run_system_once(building_destruction_system).unwrap();
        world.flush();

        // Verify supply cap decreased by 10
        {
            let team_resources = world.resource::<TeamResources>();
            assert_eq!(team_resources.supply_cap[0], 20, "Supply cap should decrease by 10 when SupplyDepot is destroyed");
            assert_eq!(team_resources.supply_used[0], 15, "Supply used unchanged when still below cap");
        }
    }

    #[test]
    fn test_supply_cap_clamps_used_on_destruction() {
        let mut world = create_test_world();

        // Set initial supply state with supply_used near cap
        {
            let mut team_resources = world.resource_mut::<TeamResources>();
            team_resources.supply_cap[0] = 20;
            team_resources.supply_used[0] = 15;
        }

        // Create a completed SupplyDepot at 0 HP (provides 10 supply)
        let _building_entity = world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::SupplyDepot,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (2, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(0),
                max: Hp::from_num(500),
            },
        )).id();
        world.flush();

        // Run destruction system
        world.run_system_once(building_destruction_system).unwrap();
        world.flush();

        // Verify supply cap decreased and supply_used clamped
        {
            let team_resources = world.resource::<TeamResources>();
            assert_eq!(team_resources.supply_cap[0], 10, "Supply cap should decrease by 10");
            assert_eq!(team_resources.supply_used[0], 10, "Supply used should be clamped to new cap");
        }
    }
}
