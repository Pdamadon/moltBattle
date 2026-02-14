use bevy_ecs::prelude::{Commands, Entity, Query, Res, ResMut, With};
use crate::components::building::TownHall;
use crate::components::economy::{CarriedCargo, GasGeyser, HarvestState, MineralPatch, Worker};
use crate::components::unit::{MovementTarget, Unit};
use crate::math::position::FixedPos;
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::resources::map::GameMap;
use crate::types::event::GameEvent;

/// Worker AI state machine - handles all state transitions for worker harvest loop
pub fn worker_ai_system(
    mut workers: Query<(Entity, &Unit, &FixedPos, &mut HarvestState, &mut CarriedCargo), With<Worker>>,
    mut mineral_patches: Query<(Entity, &FixedPos, &mut MineralPatch)>,
    mut gas_geysers: Query<(Entity, &FixedPos, &mut GasGeyser)>,
    town_halls: Query<(Entity, &TownHall, &FixedPos)>,
    mut commands: Commands,
    map: Res<GameMap>,
    balance: Res<BalanceConfig>,
    mut team_resources: ResMut<TeamResources>,
    mut event_log: ResMut<EventLog>,
) {
    for (worker_entity, unit, worker_pos, mut state, mut cargo) in workers.iter_mut() {
        let worker_grid_pos = (
            worker_pos.x.to_num::<usize>(),
            worker_pos.y.to_num::<usize>(),
        );

        match &*state {
            HarvestState::Idle => {
                // Try to find a mineral patch first
                if let Some(target_entity) = find_best_mineral_patch(
                    worker_grid_pos,
                    &mineral_patches,
                    &balance,
                ) {
                    // Get target position
                    if let Ok((_, target_pos, mut patch)) = mineral_patches.get_mut(target_entity) {
                        let target_grid_pos = (
                            target_pos.x.to_num::<usize>(),
                            target_pos.y.to_num::<usize>(),
                        );

                        // Increment assigned workers
                        patch.assigned_workers += 1;

                        // Find path to target
                        if let Some((path, _cost)) = map.find_path(worker_grid_pos, target_grid_pos) {
                            // Set movement target
                            let start_index = if !path.is_empty() && path[0] == worker_grid_pos { 1 } else { 0 };
                            commands.entity(worker_entity).insert(MovementTarget {
                                path,
                                path_index: start_index,
                            });

                            // Transition to MoveToResource
                            *state = HarvestState::MoveToResource { target: target_entity };
                        }
                        // If no path, stay Idle
                    }
                } else if let Some(target_entity) = find_best_gas_geyser(
                    worker_grid_pos,
                    &gas_geysers,
                    &balance,
                ) {
                    // Try gas geyser as fallback
                    if let Ok((_, target_pos, mut geyser)) = gas_geysers.get_mut(target_entity) {
                        let target_grid_pos = (
                            target_pos.x.to_num::<usize>(),
                            target_pos.y.to_num::<usize>(),
                        );

                        // Increment assigned workers
                        geyser.assigned_workers += 1;

                        // Find path to target
                        if let Some((path, _cost)) = map.find_path(worker_grid_pos, target_grid_pos) {
                            // Set movement target
                            let start_index = if !path.is_empty() && path[0] == worker_grid_pos { 1 } else { 0 };
                            commands.entity(worker_entity).insert(MovementTarget {
                                path,
                                path_index: start_index,
                            });

                            // Transition to MoveToResource
                            *state = HarvestState::MoveToResource { target: target_entity };
                        }
                        // If no path, stay Idle
                    }
                }
                // If no resources available, stay Idle
            }

            HarvestState::MoveToResource { target } => {
                // Check if target still exists
                let target_exists_and_valid =
                    mineral_patches.get(*target).is_ok() || gas_geysers.get(*target).is_ok();

                if !target_exists_and_valid {
                    // Target no longer exists, decrement assigned_workers if possible
                    if let Ok((_, _, mut patch)) = mineral_patches.get_mut(*target) {
                        patch.assigned_workers = patch.assigned_workers.saturating_sub(1);
                    } else if let Ok((_, _, mut geyser)) = gas_geysers.get_mut(*target) {
                        geyser.assigned_workers = geyser.assigned_workers.saturating_sub(1);
                    }

                    // Transition to Idle
                    *state = HarvestState::Idle;
                    commands.entity(worker_entity).remove::<MovementTarget>();
                    continue;
                }

                // Get target position
                let target_grid_pos = if let Ok((_, target_pos, _)) = mineral_patches.get(*target) {
                    (
                        target_pos.x.to_num::<usize>(),
                        target_pos.y.to_num::<usize>(),
                    )
                } else if let Ok((_, target_pos, _)) = gas_geysers.get(*target) {
                    (
                        target_pos.x.to_num::<usize>(),
                        target_pos.y.to_num::<usize>(),
                    )
                } else {
                    // Should not happen (we checked target_exists_and_valid above)
                    continue;
                };

                // Check if adjacent
                if is_adjacent(worker_grid_pos, target_grid_pos) {
                    // Determine harvest duration based on target type
                    let ticks_remaining = if mineral_patches.get(*target).is_ok() {
                        balance.worker.stats.harvest_duration
                    } else {
                        balance.worker.stats.gas_harvest_duration
                    };

                    // Transition to Harvesting
                    *state = HarvestState::Harvesting {
                        target: *target,
                        ticks_remaining,
                    };
                    commands.entity(worker_entity).remove::<MovementTarget>();
                }
                // Otherwise keep moving (movement_system handles position updates)
            }

            HarvestState::Harvesting { target, ticks_remaining } => {
                if *ticks_remaining > 1 {
                    // Decrement timer
                    *state = HarvestState::Harvesting {
                        target: *target,
                        ticks_remaining: ticks_remaining - 1,
                    };
                } else {
                    // Harvest complete - pick up cargo
                    if let Ok((_, target_pos, mut patch)) = mineral_patches.get_mut(*target) {
                        // Harvest minerals
                        let harvested = patch.harvest(balance.worker.stats.harvest_amount);
                        cargo.minerals = harvested;
                        patch.assigned_workers = patch.assigned_workers.saturating_sub(1);

                        // Emit HarvestStarted event
                        event_log.emit(GameEvent::HarvestStarted {
                            unit_id: unit.id,
                            target_pos: (target_pos.x.to_num::<u16>(), target_pos.y.to_num::<u16>()),
                            is_gas: false,
                        });
                    } else if let Ok((_, target_pos, mut geyser)) = gas_geysers.get_mut(*target) {
                        // Harvest gas
                        cargo.gas = balance.worker.stats.gas_harvest_amount;
                        geyser.assigned_workers = geyser.assigned_workers.saturating_sub(1);

                        // Emit HarvestStarted event
                        event_log.emit(GameEvent::HarvestStarted {
                            unit_id: unit.id,
                            target_pos: (target_pos.x.to_num::<u16>(), target_pos.y.to_num::<u16>()),
                            is_gas: true,
                        });
                    } else {
                        // Target disappeared - transition to Idle
                        *state = HarvestState::Idle;
                        continue;
                    }

                    // Find nearest Town Hall
                    if let Some(town_hall_entity) = find_nearest_town_hall(
                        worker_grid_pos,
                        unit.team,
                        &town_halls,
                    ) {
                        if let Ok((_, _, th_pos)) = town_halls.get(town_hall_entity) {
                            let th_grid_pos = (
                                th_pos.x.to_num::<usize>(),
                                th_pos.y.to_num::<usize>(),
                            );

                            // Find path to Town Hall
                            if let Some((path, _cost)) = map.find_path(worker_grid_pos, th_grid_pos) {
                                // Set movement target
                                let start_index = if !path.is_empty() && path[0] == worker_grid_pos { 1 } else { 0 };
                                commands.entity(worker_entity).insert(MovementTarget {
                                    path,
                                    path_index: start_index,
                                });

                                // Transition to MoveToTownHall
                                *state = HarvestState::MoveToTownHall { target: town_hall_entity };
                            } else {
                                // No path to Town Hall - stay Idle
                                *state = HarvestState::Idle;
                            }
                        }
                    } else {
                        // No Town Hall - worker loses cargo
                        cargo.clear();
                        *state = HarvestState::Idle;
                    }
                }
            }

            HarvestState::MoveToTownHall { target } => {
                // Check if Town Hall still exists
                if town_halls.get(*target).is_err() {
                    // Town Hall destroyed - worker loses cargo
                    cargo.clear();
                    *state = HarvestState::Idle;
                    commands.entity(worker_entity).remove::<MovementTarget>();
                    continue;
                }

                // Get Town Hall position
                let th_grid_pos = if let Ok((_, _, th_pos)) = town_halls.get(*target) {
                    (
                        th_pos.x.to_num::<usize>(),
                        th_pos.y.to_num::<usize>(),
                    )
                } else {
                    continue;
                };

                // Check if adjacent
                if is_adjacent(worker_grid_pos, th_grid_pos) {
                    // Transition to Depositing
                    *state = HarvestState::Depositing {
                        ticks_remaining: balance.worker.stats.deposit_duration,
                    };
                    commands.entity(worker_entity).remove::<MovementTarget>();
                }
                // Otherwise keep moving
            }

            HarvestState::Depositing { ticks_remaining } => {
                if *ticks_remaining > 1 {
                    // Decrement timer
                    *state = HarvestState::Depositing {
                        ticks_remaining: ticks_remaining - 1,
                    };
                } else {
                    // Deposit complete
                    if cargo.minerals > 0 {
                        team_resources.add_minerals(unit.team.0, cargo.minerals);
                        let new_minerals = team_resources.get_minerals(unit.team.0);

                        // Emit MineralsDeposited event
                        event_log.emit(GameEvent::MineralsDeposited {
                            unit_id: unit.id,
                            team: unit.team.0,
                            amount: cargo.minerals,
                            new_total: new_minerals,
                        });
                    }

                    if cargo.gas > 0 {
                        team_resources.add_gas(unit.team.0, cargo.gas);
                        let new_gas = team_resources.get_gas(unit.team.0);

                        // Emit GasDeposited event
                        event_log.emit(GameEvent::GasDeposited {
                            unit_id: unit.id,
                            team: unit.team.0,
                            amount: cargo.gas,
                            new_total: new_gas,
                        });
                    }

                    // Clear cargo
                    cargo.clear();

                    // Transition to Idle (will find new resource next tick)
                    *state = HarvestState::Idle;
                }
            }
            HarvestState::Building { .. } => {
                // Worker is constructing a building
                // Construction progress is handled by the construction_system
                // Worker will be returned to Idle when construction completes
            }
        }
    }
}

/// Find nearest mineral patch accepting workers, preferring under-saturated patches
fn find_best_mineral_patch(
    worker_pos: (usize, usize),
    patches: &Query<(Entity, &FixedPos, &mut MineralPatch)>,
    balance: &BalanceConfig,
) -> Option<Entity> {
    let optimal_workers = balance.resource_nodes.mineral_patch.optimal_workers;
    let max_workers = balance.resource_nodes.mineral_patch.max_workers;

    // Collect available patches
    let mut candidates: Vec<(Entity, usize, bool)> = patches
        .iter()
        .filter(|(_, _, patch)| {
            patch.remaining > 0 && patch.assigned_workers < max_workers
        })
        .map(|(entity, pos, patch)| {
            let patch_pos = (
                pos.x.to_num::<usize>(),
                pos.y.to_num::<usize>(),
            );
            let distance = manhattan_distance(worker_pos, patch_pos);
            let under_saturated = patch.assigned_workers < optimal_workers;
            (entity, distance, under_saturated)
        })
        .collect();

    if candidates.is_empty() {
        return None;
    }

    // Sort by: (1) saturation tier (under-optimal first), (2) distance
    candidates.sort_by_key(|(_, distance, under_saturated)| {
        (!*under_saturated, *distance)
    });

    Some(candidates[0].0)
}

/// Find nearest gas geyser accepting workers (must have refinery)
fn find_best_gas_geyser(
    worker_pos: (usize, usize),
    geysers: &Query<(Entity, &FixedPos, &mut GasGeyser)>,
    balance: &BalanceConfig,
) -> Option<Entity> {
    let optimal_workers = balance.resource_nodes.gas_geyser.optimal_workers;

    // Collect available geysers
    let mut candidates: Vec<(Entity, usize)> = geysers
        .iter()
        .filter(|(_, _, geyser)| {
            geyser.refinery_built && geyser.assigned_workers < optimal_workers
        })
        .map(|(entity, pos, _)| {
            let geyser_pos = (
                pos.x.to_num::<usize>(),
                pos.y.to_num::<usize>(),
            );
            let distance = manhattan_distance(worker_pos, geyser_pos);
            (entity, distance)
        })
        .collect();

    if candidates.is_empty() {
        return None;
    }

    // Sort by distance
    candidates.sort_by_key(|(_, distance)| *distance);

    Some(candidates[0].0)
}

/// Find nearest Town Hall for a team
fn find_nearest_town_hall(
    worker_pos: (usize, usize),
    team: crate::types::ids::TeamId,
    town_halls: &Query<(Entity, &TownHall, &FixedPos)>,
) -> Option<Entity> {
    let mut candidates: Vec<(Entity, usize)> = town_halls
        .iter()
        .filter(|(_, th, _)| th.team == team)
        .map(|(entity, _, pos)| {
            let th_pos = (
                pos.x.to_num::<usize>(),
                pos.y.to_num::<usize>(),
            );
            let distance = manhattan_distance(worker_pos, th_pos);
            (entity, distance)
        })
        .collect();

    if candidates.is_empty() {
        return None;
    }

    // Sort by distance
    candidates.sort_by_key(|(_, distance)| *distance);

    Some(candidates[0].0)
}

/// Check if position is adjacent (within 1 cell Manhattan distance)
fn is_adjacent(pos: (usize, usize), target: (usize, usize)) -> bool {
    manhattan_distance(pos, target) <= 1
}

/// Calculate Manhattan distance between two positions
fn manhattan_distance(a: (usize, usize), b: (usize, usize)) -> usize {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::system::RunSystemOnce;
    use bevy_ecs::world::World;
    use crate::components::unit::UnitType;
    use crate::types::ids::{BuildingId, TeamId, UnitId};

    /// Helper to set up test world with all required resources
    fn setup_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(GameMap::new(96, 96));
        world.insert_resource(BalanceConfig::load());
        world.insert_resource(TeamResources::default());
        world.insert_resource(EventLog::new());
        world
    }

    #[test]
    fn test_idle_worker_finds_patch() {
        let mut world = setup_test_world();

        // Spawn worker at (10, 10) in Idle state
        let worker_id = UnitId::new(0, 0);
        let team = TeamId::new(0);
        world.spawn((
            Unit {
                unit_type: UnitType::Worker,
                id: worker_id,
                team,
            },
            Worker,
            FixedPos::new(10, 10),
            HarvestState::Idle,
            CarriedCargo::default(),
        ));

        // Spawn mineral patch at (15, 10)
        let balance = world.resource::<BalanceConfig>();
        let total_minerals = balance.resource_nodes.mineral_patch.total_minerals;
        world.spawn((
            MineralPatch::new(total_minerals, (15, 10)),
            FixedPos::new(15, 10),
        ));

        // Spawn Town Hall at (5, 10) for team 0
        world.spawn((
            TownHall {
                id: BuildingId::new(0),
                team,
                position: (5, 10),
            },
            FixedPos::new(5, 10),
        ));

        // Run worker AI system
        world.run_system_once(worker_ai_system).unwrap();

        // Verify worker transitioned to MoveToResource
        let mut query = world.query::<(&HarvestState, &MovementTarget)>();
        let results: Vec<_> = query.iter(&world).collect();
        assert_eq!(results.len(), 1, "Worker should have MovementTarget");

        let (state, _target) = results[0];
        assert!(
            matches!(state, HarvestState::MoveToResource { .. }),
            "Worker should transition to MoveToResource, got {:?}",
            state
        );

        // Verify mineral patch assigned_workers incremented
        let mut patch_query = world.query::<&MineralPatch>();
        let patch = patch_query.iter(&world).next().unwrap();
        assert_eq!(patch.assigned_workers, 1, "Patch should have 1 assigned worker");
    }

    #[test]
    fn test_gas_requires_refinery() {
        let mut world = setup_test_world();

        // Spawn worker at (10, 10) in Idle state
        let worker_id = UnitId::new(0, 0);
        let team = TeamId::new(0);
        world.spawn((
            Unit {
                unit_type: UnitType::Worker,
                id: worker_id,
                team,
            },
            Worker,
            FixedPos::new(10, 10),
            HarvestState::Idle,
            CarriedCargo::default(),
        ));

        // Spawn gas geyser at (15, 10) WITHOUT refinery
        world.spawn((
            GasGeyser::new((15, 10)),
            FixedPos::new(15, 10),
        ));

        // NO mineral patches

        // Spawn Town Hall at (5, 10) for team 0
        world.spawn((
            TownHall {
                id: BuildingId::new(0),
                team,
                position: (5, 10),
            },
            FixedPos::new(5, 10),
        ));

        // Run worker AI system
        world.run_system_once(worker_ai_system).unwrap();

        // Verify worker stays Idle (cannot harvest gas without refinery)
        let mut query = world.query::<&HarvestState>();
        let state = query.iter(&world).next().unwrap();
        assert!(
            matches!(state, HarvestState::Idle),
            "Worker should stay Idle without refinery, got {:?}",
            state
        );

        // Verify no MovementTarget was assigned
        let mut target_query = world.query::<&MovementTarget>();
        assert_eq!(
            target_query.iter(&world).count(),
            0,
            "Worker should not have MovementTarget"
        );
    }

    #[test]
    fn test_harvest_and_deposit_loop() {
        let mut world = setup_test_world();

        let worker_id = UnitId::new(0, 0);
        let team = TeamId::new(0);

        // Spawn Town Hall at (10, 10)
        let _th_entity = world.spawn((
            TownHall {
                id: BuildingId::new(0),
                team,
                position: (10, 10),
            },
            FixedPos::new(10, 10),
        )).id();

        // Spawn mineral patch at (15, 10)
        let balance = world.resource::<BalanceConfig>();
        let total_minerals = balance.resource_nodes.mineral_patch.total_minerals;
        let patch_entity = world.spawn((
            MineralPatch::new(total_minerals, (15, 10)),
            FixedPos::new(15, 10),
        )).id();

        // Spawn worker at (15, 10) (adjacent to patch) in Harvesting state with 1 tick remaining
        world.spawn((
            Unit {
                unit_type: UnitType::Worker,
                id: worker_id,
                team,
            },
            Worker,
            FixedPos::new(15, 10),
            HarvestState::Harvesting {
                target: patch_entity,
                ticks_remaining: 1,
            },
            CarriedCargo::default(),
        ));

        // Run worker AI system once
        world.run_system_once(worker_ai_system).unwrap();

        // Verify cargo was picked up
        let mut cargo_query = world.query::<&CarriedCargo>();
        let cargo = cargo_query.iter(&world).next().unwrap();
        assert!(cargo.minerals > 0, "Worker should have picked up minerals");

        // Verify state transitioned to MoveToTownHall
        let mut state_query = world.query::<&HarvestState>();
        let state = state_query.iter(&world).next().unwrap();
        assert!(
            matches!(state, HarvestState::MoveToTownHall { .. }),
            "Worker should transition to MoveToTownHall, got {:?}",
            state
        );
    }
}
