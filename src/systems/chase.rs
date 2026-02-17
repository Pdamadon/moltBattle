use bevy_ecs::prelude::{Commands, Entity, Query, Res, ResMut, With};
use crate::components::building::Building;
use crate::components::unit::{Alive, AttackTarget, MovementTarget, Unit};
use crate::math::position::FixedPos;
use crate::resources::events::EventLog;
use crate::resources::map::GameMap;
use crate::resources::visibility::TeamVisibility;
use crate::simulation::tick::TickCounter;
use crate::types::event::GameEvent;

/// Actions collected during query iteration, applied via Commands afterwards.
/// Sorted by entity ID before application for determinism.
enum ChaseAction {
    /// Insert a new MovementTarget on the chaser
    InsertMovement {
        entity: Entity,
        path: Vec<(usize, usize)>,
    },
    /// Remove MovementTarget (stop to fight or target dead)
    RemoveMovement {
        entity: Entity,
    },
    /// Transition AttackTarget to LostTarget
    TransitionToLost {
        entity: Entity,
        last_known_pos: (u16, u16),
        original_target_id: crate::types::ids::UnitId,
    },
    /// Remove AttackTarget entirely (target dead or arrived at last-known)
    RemoveAttackTarget {
        entity: Entity,
    },
    /// Emit TargetLost event
    EmitTargetLost {
        unit_id: crate::types::ids::UnitId,
        target_id: crate::types::ids::UnitId,
        pos: (u16, u16),
    },
}

/// Chase target system — manages AttackTarget lifecycle each tick.
///
/// For AttackTarget::Unit:
///   - If target alive and visible and in range: remove MovementTarget (combat_system handles damage)
///   - If target alive and visible but out of range: pathfind to target
///   - If target alive but NOT visible: transition to LostTarget
///   - If target dead/despawned: remove AttackTarget, go idle
///
/// For AttackTarget::Building:
///   - If building exists and in range: remove MovementTarget (building_combat_system handles damage)
///   - If building exists but out of range: pathfind to building
///   - If building despawned: remove AttackTarget, go idle
///
/// For AttackTarget::LostTarget:
///   - If arrived at last-known position or no path: emit TargetLost, remove AttackTarget, go idle
///   - If not arrived: ensure MovementTarget exists toward last_known_pos
pub fn chase_target_system(
    mut commands: Commands,
    chasers: Query<(Entity, &Unit, &FixedPos, &AttackTarget, Option<&MovementTarget>), With<Alive>>,
    unit_targets: Query<(Entity, &Unit, &FixedPos), With<Alive>>,
    building_targets: Query<(Entity, &Building, &FixedPos)>,
    visibility: Res<TeamVisibility>,
    map: Res<GameMap>,
    mut events: ResMut<EventLog>,
    _tick: Res<TickCounter>,
) {
    let mut actions: Vec<(u64, ChaseAction)> = Vec::new();

    // Sort key: use entity bits for deterministic ordering
    fn entity_sort_key(e: Entity) -> u64 {
        e.to_bits()
    }

    for (chaser_entity, chaser_unit, chaser_pos, attack_target, movement_target) in chasers.iter() {
        let chaser_team = chaser_unit.team.0 as usize;
        let attack_range = chaser_unit.unit_type.stats().attack_range;
        let range_sq = attack_range * attack_range;
        let sort_key = entity_sort_key(chaser_entity);

        match attack_target {
            AttackTarget::Unit { target_entity, target_unit_id } => {
                // Check if target entity still exists and is alive
                if let Ok((_t_entity, _t_unit, t_pos)) = unit_targets.get(*target_entity) {
                    // Target exists and is alive
                    let tx = t_pos.x.to_num::<i32>().max(0) as usize;
                    let ty = t_pos.y.to_num::<i32>().max(0) as usize;

                    // Check visibility
                    let is_visible = visibility.grids[chaser_team].is_visible(tx, ty);

                    if is_visible {
                        // Check if in attack range
                        let dist_sq = chaser_pos.distance_squared(t_pos);
                        if dist_sq <= range_sq {
                            // In range: stop moving, combat_system handles damage
                            if movement_target.is_some() {
                                actions.push((sort_key, ChaseAction::RemoveMovement { entity: chaser_entity }));
                            }
                        } else {
                            // Out of range: pathfind to target position
                            // Only recompute if current path endpoint differs from target by >2 tiles
                            let needs_repath = if let Some(mt) = movement_target {
                                if let Some(last) = mt.path.last() {
                                    let dx = (last.0 as i32 - tx as i32).abs();
                                    let dy = (last.1 as i32 - ty as i32).abs();
                                    dx > 2 || dy > 2
                                } else {
                                    true
                                }
                            } else {
                                true
                            };

                            if needs_repath {
                                let start = (
                                    chaser_pos.x.to_num::<i32>().max(0) as usize,
                                    chaser_pos.y.to_num::<i32>().max(0) as usize,
                                );
                                let goal = (tx, ty);
                                if let Some((path, _cost)) = map.find_path(start, goal) {
                                    actions.push((sort_key, ChaseAction::InsertMovement {
                                        entity: chaser_entity,
                                        path,
                                    }));
                                }
                            }
                        }
                    } else {
                        // Target NOT visible: transition to LostTarget
                        // Use target's current position as last-known snapshot
                        let last_known = (
                            t_pos.x.to_num::<i32>().max(0) as u16,
                            t_pos.y.to_num::<i32>().max(0) as u16,
                        );
                        actions.push((sort_key, ChaseAction::TransitionToLost {
                            entity: chaser_entity,
                            last_known_pos: last_known,
                            original_target_id: *target_unit_id,
                        }));

                        // Pathfind to last-known position
                        let start = (
                            chaser_pos.x.to_num::<i32>().max(0) as usize,
                            chaser_pos.y.to_num::<i32>().max(0) as usize,
                        );
                        let goal = (last_known.0 as usize, last_known.1 as usize);
                        if let Some((path, _cost)) = map.find_path(start, goal) {
                            actions.push((sort_key, ChaseAction::InsertMovement {
                                entity: chaser_entity,
                                path,
                            }));
                        }
                    }
                } else {
                    // Target entity doesn't exist (dead/despawned): go idle
                    actions.push((sort_key, ChaseAction::RemoveAttackTarget { entity: chaser_entity }));
                    if movement_target.is_some() {
                        actions.push((sort_key, ChaseAction::RemoveMovement { entity: chaser_entity }));
                    }
                }
            }

            AttackTarget::Building { target_entity, target_building_id: _ } => {
                // Check if building entity still exists
                if let Ok((_b_entity, _building, b_pos)) = building_targets.get(*target_entity) {
                    // Building exists
                    let dist_sq = chaser_pos.distance_squared(b_pos);
                    if dist_sq <= range_sq {
                        // In range: stop moving, building_combat_system handles damage
                        if movement_target.is_some() {
                            actions.push((sort_key, ChaseAction::RemoveMovement { entity: chaser_entity }));
                        }
                    } else {
                        // Out of range: pathfind to building position
                        let needs_repath = if let Some(mt) = movement_target {
                            if let Some(last) = mt.path.last() {
                                let bx = b_pos.x.to_num::<i32>().max(0) as usize;
                                let by = b_pos.y.to_num::<i32>().max(0) as usize;
                                let dx = (last.0 as i32 - bx as i32).abs();
                                let dy = (last.1 as i32 - by as i32).abs();
                                dx > 2 || dy > 2
                            } else {
                                true
                            }
                        } else {
                            true
                        };

                        if needs_repath {
                            let start = (
                                chaser_pos.x.to_num::<i32>().max(0) as usize,
                                chaser_pos.y.to_num::<i32>().max(0) as usize,
                            );
                            let bx = b_pos.x.to_num::<i32>().max(0) as usize;
                            let by = b_pos.y.to_num::<i32>().max(0) as usize;
                            let goal = (bx, by);
                            if let Some((path, _cost)) = map.find_path(start, goal) {
                                actions.push((sort_key, ChaseAction::InsertMovement {
                                    entity: chaser_entity,
                                    path,
                                }));
                            }
                        }
                    }
                } else {
                    // Building entity doesn't exist (destroyed): go idle
                    actions.push((sort_key, ChaseAction::RemoveAttackTarget { entity: chaser_entity }));
                    if movement_target.is_some() {
                        actions.push((sort_key, ChaseAction::RemoveMovement { entity: chaser_entity }));
                    }
                }
            }

            AttackTarget::LostTarget { last_known_pos, original_target_id } => {
                // Check if chaser has arrived at last_known_pos
                let cx = chaser_pos.x.to_num::<i32>().max(0) as u16;
                let cy = chaser_pos.y.to_num::<i32>().max(0) as u16;
                let arrived = cx == last_known_pos.0 && cy == last_known_pos.1;
                let no_path = movement_target.is_none();

                if arrived || no_path {
                    // Emit TargetLost event and go idle
                    actions.push((sort_key, ChaseAction::EmitTargetLost {
                        unit_id: chaser_unit.id,
                        target_id: *original_target_id,
                        pos: *last_known_pos,
                    }));
                    actions.push((sort_key, ChaseAction::RemoveAttackTarget { entity: chaser_entity }));
                    if movement_target.is_some() {
                        actions.push((sort_key, ChaseAction::RemoveMovement { entity: chaser_entity }));
                    }
                }
                // If not arrived and has MovementTarget, just let movement_system continue
            }
        }
    }

    // Sort by entity index for determinism, then apply
    actions.sort_by_key(|(key, _)| *key);

    for (_key, action) in actions {
        match action {
            ChaseAction::InsertMovement { entity, path } => {
                commands.entity(entity).insert(MovementTarget {
                    path,
                    path_index: 1, // Skip start position
                });
            }
            ChaseAction::RemoveMovement { entity } => {
                commands.entity(entity).remove::<MovementTarget>();
            }
            ChaseAction::TransitionToLost { entity, last_known_pos, original_target_id } => {
                commands.entity(entity).insert(AttackTarget::LostTarget {
                    last_known_pos,
                    original_target_id,
                });
            }
            ChaseAction::RemoveAttackTarget { entity } => {
                commands.entity(entity).remove::<AttackTarget>();
            }
            ChaseAction::EmitTargetLost { unit_id, target_id, pos } => {
                events.emit(GameEvent::TargetLost {
                    unit_id,
                    target_id,
                    pos,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, AttackState, Health, UnitType};
    use crate::math::position::FixedPos;
    use crate::resources::events::EventLog;
    use crate::resources::map::GameMap;
    use crate::resources::visibility::TeamVisibility;
    use crate::simulation::tick::TickCounter;
    use crate::types::ids::{TeamId, UnitId};

    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(GameMap::new(64, 64));
        world.insert_resource(TeamVisibility::new(64, 64));
        world.insert_resource(TickCounter::new());
        world
    }

    #[test]
    fn test_chase_visible_target_in_range_removes_movement() {
        let mut world = create_test_world();

        // Spawn attacker and target close together (within attack range)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let attacker = spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        let target = spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Insert AttackTarget on attacker
        world.entity_mut(attacker).insert(AttackTarget::Unit {
            target_entity: target,
            target_unit_id: target_id,
        });

        // Give attacker a MovementTarget
        world.entity_mut(attacker).insert(MovementTarget {
            path: vec![(10, 10), (12, 10)],
            path_index: 1,
        });

        // Reveal both positions for team 0
        let mut visibility = world.get_resource_mut::<TeamVisibility>().unwrap();
        visibility.grids[0].reveal_circle(10, 10, 10);
        drop(visibility);

        // Run chase system
        world.run_system_once(chase_target_system).unwrap();

        // Verify MovementTarget was removed (unit should stop to fight)
        assert!(
            world.get::<MovementTarget>(attacker).is_none(),
            "MovementTarget should be removed when target is in range"
        );

        // AttackTarget should still exist
        assert!(
            world.get::<AttackTarget>(attacker).is_some(),
            "AttackTarget should still exist when target is visible"
        );
    }

    #[test]
    fn test_dead_target_removes_attack_target() {
        let mut world = create_test_world();

        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let attacker = spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        let target = spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(50, 50));
        world.flush();

        // Insert AttackTarget
        world.entity_mut(attacker).insert(AttackTarget::Unit {
            target_entity: target,
            target_unit_id: target_id,
        });

        // Kill the target (remove Alive)
        world.entity_mut(target).remove::<Alive>();

        // Run chase system
        world.run_system_once(chase_target_system).unwrap();

        // AttackTarget should be removed since target is dead
        assert!(
            world.get::<AttackTarget>(attacker).is_none(),
            "AttackTarget should be removed when target is dead"
        );
    }

    #[test]
    fn test_lost_target_emits_event_on_arrival() {
        let mut world = create_test_world();

        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        // Attacker is already at the last-known position
        let attacker = spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(20, 20));
        world.flush();

        // Insert LostTarget with last_known_pos = current position (arrived)
        world.entity_mut(attacker).insert(AttackTarget::LostTarget {
            last_known_pos: (20, 20),
            original_target_id: target_id,
        });

        // Reveal for team 0
        let mut visibility = world.get_resource_mut::<TeamVisibility>().unwrap();
        visibility.grids[0].reveal_circle(20, 20, 10);
        drop(visibility);

        // Run chase system
        world.run_system_once(chase_target_system).unwrap();

        // AttackTarget should be removed
        assert!(
            world.get::<AttackTarget>(attacker).is_none(),
            "AttackTarget should be removed after arriving at last-known position"
        );

        // TargetLost event should have been emitted
        let event_log = world.get_resource::<EventLog>().unwrap();
        let events = event_log.events_at_lod(crate::types::event::LodLevel::Lod1);
        let target_lost = events.iter().any(|e| matches!(e.event, GameEvent::TargetLost { .. }));
        assert!(target_lost, "TargetLost event should be emitted when arriving at last-known position");
    }
}
