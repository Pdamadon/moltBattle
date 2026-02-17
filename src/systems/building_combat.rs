use bevy_ecs::prelude::{Commands, Entity, Query, Res, ResMut, With, Without};
use crate::components::building::{Building, ConstructionState};
use crate::components::unit::{Alive, AttackState, AttackTarget, Health, LastAttackAlert, Unit};
use crate::math::combat::{damage_multiplier, Dmg};
use crate::math::position::FixedPos;
use crate::resources::events::EventLog;
use crate::resources::upgrades::TeamUpgrades;
use crate::simulation::tick::TickCounter;
use crate::types::event::GameEvent;

/// Unit-vs-building combat system — deals damage from units with AttackTarget::Building
/// to enemy buildings when in attack range and attack cooldown is ready.
///
/// Runs AFTER combat_system and BEFORE death_system in the schedule.
///
/// Uses deferred mutation pattern: collect damage actions, then apply via Commands.
pub fn unit_vs_building_combat_system(
    mut commands: Commands,
    mut attackers: Query<(Entity, &Unit, &FixedPos, &AttackTarget, &mut AttackState), With<Alive>>,
    mut buildings: Query<(Entity, &Building, &FixedPos, &mut Health), Without<ConstructionState>>,
    attack_alerts: Query<&LastAttackAlert>,
    mut events: ResMut<EventLog>,
    team_upgrades: Res<TeamUpgrades>,
    tick: Res<TickCounter>,
) {
    // Collect attack actions first to avoid borrow conflicts
    // (attacker_entity, building_entity, damage, attacker_unit_id, building_id, building_pos, cooldown_to_set)
    let mut deferred_damage: Vec<(Entity, Entity, Dmg, crate::types::ids::UnitId, u16, (u16, u16), u32)> = Vec::new();

    // Collect attackers sorted by UnitId for determinism
    let mut attacker_list: Vec<_> = attackers.iter_mut().collect();
    attacker_list.sort_by_key(|(_, unit, _, _, _)| unit.id);

    for (attacker_entity, attacker_unit, attacker_pos, attack_target, mut attack_state) in attacker_list {
        // Only process units targeting buildings
        let (target_entity, target_building_id) = match attack_target {
            AttackTarget::Building { target_entity, target_building_id } => (*target_entity, *target_building_id),
            _ => continue,
        };

        // Check attack cooldown
        if attack_state.cooldown_remaining > 0 {
            attack_state.cooldown_remaining -= 1;
            continue;
        }

        // Check if target building exists and is completed (no ConstructionState)
        let building_data = buildings.get(target_entity).ok().map(|(e, b, p, _h)| {
            let bx = p.x.to_num::<i32>().max(0) as u16;
            let by = p.y.to_num::<i32>().max(0) as u16;
            (e, b.id.0, (bx, by), *p)
        });

        let Some((_b_entity, building_id, building_pos, b_fixed_pos)) = building_data else {
            continue;
        };

        // Check if in attack range
        let attack_range = attacker_unit.unit_type.stats().attack_range;
        let range_sq = attack_range * attack_range;
        let dist_sq = attacker_pos.distance_squared(&b_fixed_pos);
        if dist_sq > range_sq {
            continue;
        }

        // Calculate damage
        let base_damage = attacker_unit.unit_type.stats().attack_damage;
        let weapon_bonus = Dmg::from_num(team_upgrades.weapon_level[attacker_unit.team.0 as usize]);
        let effective_damage = base_damage + weapon_bonus;

        // Apply damage type vs Structure armor class multiplier
        let damage_type = attacker_unit.unit_type.damage_type();
        let armor_class = crate::components::unit::ArmorClass::Structure;
        let multiplier = damage_multiplier(damage_type, armor_class);
        let final_damage = effective_damage * multiplier;

        // Set cooldown
        let cooldown = attacker_unit.unit_type.stats().attack_cooldown;
        attack_state.cooldown_remaining = cooldown;

        deferred_damage.push((
            attacker_entity,
            target_entity,
            final_damage,
            attacker_unit.id,
            building_id,
            building_pos,
            cooldown,
        ));
    }

    // Apply deferred damage and emit events
    // Deferred under-attack alerts for debouncing
    let mut deferred_attack_alerts: Vec<(Entity, u16, crate::types::ids::UnitId, (u16, u16))> = Vec::new();

    for (_attacker_entity, building_entity, damage, attacker_id, building_id, building_pos, _cooldown) in deferred_damage {
        if let Ok((_e, _building, _pos, mut health)) = buildings.get_mut(building_entity) {
            health.current -= damage;

            // Emit DamageDealt event
            // Use building_id as a synthetic UnitId for the target (team is irrelevant for buildings)
            events.emit(GameEvent::DamageDealt {
                attacker_id,
                target_id: crate::types::ids::UnitId::new(255, building_id), // sentinel team for buildings
                damage: damage.to_num::<i32>(),
                remaining_hp: health.current.to_num::<i32>(),
            });

            // Track for BuildingUnderAttack alert (debounced)
            deferred_attack_alerts.push((building_entity, building_id, attacker_id, building_pos));
        }
    }

    // Emit debounced BuildingUnderAttack events (max once per 20 ticks per building)
    let current_tick = tick.current;
    let mut alerted_this_tick: std::collections::HashSet<Entity> = std::collections::HashSet::new();
    for (building_entity, building_id, attacker_id, pos) in deferred_attack_alerts {
        if alerted_this_tick.contains(&building_entity) {
            continue;
        }
        let should_alert = match attack_alerts.get(building_entity) {
            Ok(last) => current_tick.saturating_sub(last.tick) >= 20,
            Err(_) => true, // No previous alert
        };
        if should_alert {
            events.emit(GameEvent::BuildingUnderAttack {
                building_id,
                attacker_id,
                pos,
            });
            commands.entity(building_entity).insert(LastAttackAlert { tick: current_tick });
            alerted_this_tick.insert(building_entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::building::{Building, BuildingType};
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::combat::Hp;
    use crate::math::position::FixedPos;
    use crate::resources::events::EventLog;
    use crate::resources::upgrades::TeamUpgrades;
    use crate::simulation::tick::TickCounter;
    use crate::types::ids::{BuildingId, TeamId, UnitId};

    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(TeamUpgrades::default());
        world.insert_resource(TickCounter::new());
        world
    }

    #[test]
    fn test_unit_damages_building_in_range() {
        let mut world = create_test_world();

        // Spawn a Marine for team 0
        let attacker_id = UnitId::new(0, 0);
        let attacker = spawn_unit(
            &mut world.commands(),
            UnitType::Marine,
            attacker_id,
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn an enemy building for team 1, close to attacker (within Marine range of 5)
        let building_entity = world.spawn((
            Building {
                id: BuildingId::new(1),
                building_type: BuildingType::Barracks,
                team: TeamId::new(1),
                position: (12, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(1000),
                max: Hp::from_num(1000),
            },
            FixedPos::new(12, 10),
        )).id();

        // Set attacker's AttackTarget to the building
        world.entity_mut(attacker).insert(AttackTarget::Building {
            target_entity: building_entity,
            target_building_id: BuildingId::new(1),
        });

        // Run building combat system
        world.run_system_once(unit_vs_building_combat_system).unwrap();

        // Verify building took damage
        let health = world.get::<Health>(building_entity).unwrap();
        assert!(
            health.current < Hp::from_num(1000),
            "Building should have taken damage"
        );

        // Marine (Normal) vs Structure: 8 * 1.0 = 8 damage
        assert_eq!(
            health.current,
            Hp::from_num(992),
            "Damage should be 8 (Normal vs Structure = 1.0x)"
        );
    }

    #[test]
    fn test_building_under_construction_not_attacked() {
        let mut world = create_test_world();

        let attacker_id = UnitId::new(0, 0);
        let attacker = spawn_unit(
            &mut world.commands(),
            UnitType::Marine,
            attacker_id,
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        let worker = world.spawn_empty().id();
        // Spawn a building under construction
        let building_entity = world.spawn((
            Building {
                id: BuildingId::new(2),
                building_type: BuildingType::Barracks,
                team: TeamId::new(1),
                position: (12, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(100),
                max: Hp::from_num(1000),
            },
            ConstructionState {
                progress: 50,
                constructor: worker,
                build_rate: 10,
            },
            FixedPos::new(12, 10),
        )).id();

        // Set attacker's AttackTarget
        world.entity_mut(attacker).insert(AttackTarget::Building {
            target_entity: building_entity,
            target_building_id: BuildingId::new(2),
        });

        // Run building combat system
        world.run_system_once(unit_vs_building_combat_system).unwrap();

        // Building under construction should NOT take damage (filtered by Without<ConstructionState>)
        let health = world.get::<Health>(building_entity).unwrap();
        assert_eq!(
            health.current,
            Hp::from_num(100),
            "Building under construction should not take damage"
        );
    }
}
