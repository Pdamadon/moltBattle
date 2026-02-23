use bevy_ecs::prelude::{Commands, Entity, Query, Res, With, Without};
use crate::components::unit::{
    Alive, AttackTarget, AttackState, Health, HoldPosition, MovementTarget, Unit, UnitType,
};
use crate::math::combat::Hp;
use crate::math::position::FixedPos;
use crate::resources::visibility::TeamVisibility;
use crate::simulation::tick::TickCounter;
use crate::types::ids::UnitId;

/// Auto-attack system — scans idle units every 5 ticks and assigns nearest visible enemy.
///
/// An "idle" unit is one that is:
///   - Alive
///   - Has no AttackTarget
///   - Has no MovementTarget
///   - Is not a Worker
///
/// When a target is found:
///   - Inserts `AttackTarget::Unit` pointing to the nearest visible enemy in range
///   - Inserts `HoldPosition` so chase_target_system drops the target instead of chasing
///     when it leaves range
///
/// Runs every 5 ticks (0.5s at 10Hz) for performance.
/// Processing order sorted by UnitId for determinism.
pub fn auto_attack_system(
    mut commands: Commands,
    idle_units: Query<
        (Entity, &Unit, &FixedPos, &AttackState),
        (With<Alive>, Without<AttackTarget>, Without<MovementTarget>),
    >,
    potential_targets: Query<(Entity, &Unit, &FixedPos, &Health), With<Alive>>,
    visibility: Res<TeamVisibility>,
    tick: Res<TickCounter>,
) {
    // Only scan every 5 ticks (0.5s at 10Hz)
    if tick.current % 5 != 0 {
        return;
    }

    // Collect idle units and sort by UnitId for determinism
    let mut idle_list: Vec<_> = idle_units.iter().collect();
    idle_list.sort_by_key(|(_, unit, _, _)| unit.id);

    // Collect potential targets once for reuse
    let targets: Vec<_> = potential_targets.iter().collect();

    // Deferred actions: (attacker UnitId, attacker Entity, target Entity, target UnitId)
    let mut actions: Vec<(UnitId, Entity, Entity, UnitId)> = Vec::new();

    for (entity, unit, pos, _attack_state) in &idle_list {
        // Skip Workers
        if unit.unit_type == UnitType::Worker {
            continue;
        }

        let stats = unit.unit_type.stats();
        let range_sq = stats.attack_range * stats.attack_range;
        let team_idx = unit.team.0 as usize;

        let mut best_target: Option<(Entity, UnitId, crate::math::position::Pos)> = None;

        for (t_entity, t_unit, t_pos, t_health) in &targets {
            // Skip same team
            if t_unit.team == unit.team {
                continue;
            }

            // Skip HP <= 0 (dying units)
            if t_health.current <= Hp::from_num(0) {
                continue;
            }

            // Check distance
            let dist_sq = pos.distance_squared(t_pos);
            if dist_sq > range_sq {
                continue;
            }

            // Check visibility
            let tx = t_pos.x.to_num::<i32>().max(0) as usize;
            let ty = t_pos.y.to_num::<i32>().max(0) as usize;
            if !visibility.grids[team_idx].is_visible(tx, ty) {
                continue;
            }

            // Track nearest target; on tie, prefer lower UnitId for determinism
            let is_better = match &best_target {
                None => true,
                Some((_, best_id, best_dist)) => {
                    if dist_sq < *best_dist {
                        true
                    } else if dist_sq == *best_dist {
                        t_unit.id < *best_id
                    } else {
                        false
                    }
                }
            };

            if is_better {
                best_target = Some((*t_entity, t_unit.id, dist_sq));
            }
        }

        if let Some((target_entity, target_unit_id, _)) = best_target {
            actions.push((unit.id, *entity, target_entity, target_unit_id));
        }
    }

    // Apply deferred actions (already sorted by attacker UnitId since idle_list was sorted)
    for (_, entity, target_entity, target_unit_id) in actions {
        commands.entity(entity).insert(AttackTarget::Unit {
            target_entity,
            target_unit_id,
        });
        commands.entity(entity).insert(HoldPosition);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::position::FixedPos;
    use crate::resources::events::EventLog;
    use crate::resources::map::GameMap;
    use crate::resources::occupancy::OccupancyGrid;
    use crate::resources::visibility::TeamVisibility;
    use crate::simulation::tick::TickCounter;
    use crate::types::ids::{TeamId, UnitId};

    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(GameMap::new(64, 64));
        let mut vis = TeamVisibility::new(64, 64);
        // Reveal full map for both teams
        vis.grids[0].reveal_circle(32, 32, 64);
        vis.grids[1].reveal_circle(32, 32, 64);
        world.insert_resource(vis);
        world.insert_resource(TickCounter::new()); // starts at 0
        world.insert_resource(OccupancyGrid::new());
        world
    }

    #[test]
    fn test_idle_unit_auto_attacks_enemy_in_range() {
        let mut world = create_test_world();

        // Set tick to multiple of 5
        world.get_resource_mut::<TickCounter>().unwrap().current = 5;

        // Spawn idle Marine (team 0) and enemy Marine (team 1) within range 5
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);
        let attacker = spawn_unit(
            &mut world.commands(), UnitType::Marine, attacker_id,
            TeamId::new(0), FixedPos::new(10, 10),
        );
        let _target = spawn_unit(
            &mut world.commands(), UnitType::Marine, target_id,
            TeamId::new(1), FixedPos::new(13, 10),
        );
        world.flush();

        // Run auto_attack_system
        world.run_system_once(auto_attack_system).unwrap();

        // Verify Marine gets AttackTarget
        assert!(
            world.get::<AttackTarget>(attacker).is_some(),
            "auto_attack_system must insert AttackTarget on idle unit in range"
        );

        // Verify Marine gets HoldPosition
        assert!(
            world.get::<HoldPosition>(attacker).is_some(),
            "auto_attack_system must insert HoldPosition alongside AttackTarget"
        );
    }

    #[test]
    fn test_worker_does_not_auto_attack() {
        let mut world = create_test_world();
        world.get_resource_mut::<TickCounter>().unwrap().current = 5;

        let worker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);
        let worker = spawn_unit(
            &mut world.commands(), UnitType::Worker, worker_id,
            TeamId::new(0), FixedPos::new(10, 10),
        );
        let _target = spawn_unit(
            &mut world.commands(), UnitType::Marine, target_id,
            TeamId::new(1), FixedPos::new(10, 11),
        );
        world.flush();

        world.run_system_once(auto_attack_system).unwrap();

        assert!(
            world.get::<AttackTarget>(worker).is_none(),
            "Workers should not auto-attack"
        );
    }

    #[test]
    fn test_unit_with_movement_target_does_not_auto_attack() {
        let mut world = create_test_world();
        world.get_resource_mut::<TickCounter>().unwrap().current = 5;

        let marine_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);
        let marine = spawn_unit(
            &mut world.commands(), UnitType::Marine, marine_id,
            TeamId::new(0), FixedPos::new(10, 10),
        );
        let _target = spawn_unit(
            &mut world.commands(), UnitType::Marine, target_id,
            TeamId::new(1), FixedPos::new(13, 10),
        );
        world.flush();

        // Give Marine a MovementTarget (it's not idle)
        world.entity_mut(marine).insert(MovementTarget {
            path: vec![(10, 10), (15, 10)],
            path_index: 1,
        });

        world.run_system_once(auto_attack_system).unwrap();

        assert!(
            world.get::<AttackTarget>(marine).is_none(),
            "Unit with MovementTarget should not auto-attack"
        );
    }

    #[test]
    fn test_unit_with_attack_target_does_not_auto_attack() {
        let mut world = create_test_world();
        world.get_resource_mut::<TickCounter>().unwrap().current = 5;

        let marine_id = UnitId::new(0, 0);
        let target1_id = UnitId::new(1, 0);
        let target2_id = UnitId::new(1, 1);
        let marine = spawn_unit(
            &mut world.commands(), UnitType::Marine, marine_id,
            TeamId::new(0), FixedPos::new(10, 10),
        );
        let target1 = spawn_unit(
            &mut world.commands(), UnitType::Marine, target1_id,
            TeamId::new(1), FixedPos::new(13, 10),
        );
        let _target2 = spawn_unit(
            &mut world.commands(), UnitType::Marine, target2_id,
            TeamId::new(1), FixedPos::new(12, 10),
        );
        world.flush();

        // Give Marine an existing AttackTarget
        world.entity_mut(marine).insert(AttackTarget::Unit {
            target_entity: target1,
            target_unit_id: target1_id,
        });

        world.run_system_once(auto_attack_system).unwrap();

        // AttackTarget should be unchanged (still pointing at target1)
        if let Some(AttackTarget::Unit { target_unit_id, .. }) = world.get::<AttackTarget>(marine) {
            assert_eq!(
                *target_unit_id, target1_id,
                "Existing AttackTarget should not be changed by auto_attack_system"
            );
        } else {
            panic!("AttackTarget should still exist");
        }
    }

    #[test]
    fn test_auto_attack_skips_dying_units() {
        let mut world = create_test_world();
        world.get_resource_mut::<TickCounter>().unwrap().current = 5;

        let marine_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);
        let marine = spawn_unit(
            &mut world.commands(), UnitType::Marine, marine_id,
            TeamId::new(0), FixedPos::new(10, 10),
        );
        let target = spawn_unit(
            &mut world.commands(), UnitType::Marine, target_id,
            TeamId::new(1), FixedPos::new(13, 10),
        );
        world.flush();

        // Set target HP to 0 (dying)
        let mut health = world.get_mut::<Health>(target).unwrap();
        health.current = Hp::from_num(0);
        drop(health);

        world.run_system_once(auto_attack_system).unwrap();

        assert!(
            world.get::<AttackTarget>(marine).is_none(),
            "Auto-attack should skip targets with HP <= 0"
        );
    }

    #[test]
    fn test_auto_attack_only_on_tick_multiple_of_5() {
        let mut world = create_test_world();

        let marine_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);
        let marine = spawn_unit(
            &mut world.commands(), UnitType::Marine, marine_id,
            TeamId::new(0), FixedPos::new(10, 10),
        );
        let _target = spawn_unit(
            &mut world.commands(), UnitType::Marine, target_id,
            TeamId::new(1), FixedPos::new(13, 10),
        );
        world.flush();

        // Tick 1 is NOT a multiple of 5
        world.get_resource_mut::<TickCounter>().unwrap().current = 1;
        world.run_system_once(auto_attack_system).unwrap();

        assert!(
            world.get::<AttackTarget>(marine).is_none(),
            "Auto-attack should not trigger on tick 1"
        );

        // Tick 5 IS a multiple of 5
        world.get_resource_mut::<TickCounter>().unwrap().current = 5;
        world.run_system_once(auto_attack_system).unwrap();

        assert!(
            world.get::<AttackTarget>(marine).is_some(),
            "Auto-attack should trigger on tick 5"
        );
    }
}
