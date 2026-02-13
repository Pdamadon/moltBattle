use bevy_ecs::prelude::{Commands, Entity, Query, ResMut, With, Without};
use crate::components::unit::{Alive, AttackState, Dead, Health, MovementTarget, Unit};
use crate::math::combat::{Dmg, Hp};
use crate::math::position::FixedPos;
use crate::resources::events::EventLog;
use crate::simulation::rng::SimRng;
use crate::systems::tactics::{OverchargeBuff, ReinforceBuff};
use crate::types::event::GameEvent;
use rand_chacha::rand_core::Rng;

/// Combat system - handles targeting, damage, and cooldowns
pub fn combat_system(
    mut attackers: Query<(Entity, &Unit, &FixedPos, &mut AttackState, Option<&OverchargeBuff>), With<Alive>>,
    mut targets: Query<(Entity, &Unit, &FixedPos, &mut Health, Option<&ReinforceBuff>), With<Alive>>,
    mut events: ResMut<EventLog>,
) {
    // Collect all attackers and sort by UnitId for determinism
    let mut attacker_list: Vec<_> = attackers.iter_mut().collect();
    attacker_list.sort_by_key(|(_, unit, _, _, _)| unit.id);

    for (_attacker_entity, attacker_unit, attacker_pos, mut attack_state, overcharge_buff) in attacker_list {
        // Handle cooldown
        if attack_state.cooldown_remaining > 0 {
            attack_state.cooldown_remaining -= 1;
            continue;
        }

        // Find targets within range
        let attacker_stats = attacker_unit.unit_type.stats();
        let attack_range_sq = attacker_stats.attack_range * attacker_stats.attack_range;

        // Collect valid targets (enemy team, within range)
        let mut valid_targets: Vec<_> = targets.iter_mut()
            .filter(|(_, target_unit, _, _, _)| target_unit.team != attacker_unit.team)
            .map(|(entity, unit, pos, health, reinforce_buff)| {
                let dist_sq = attacker_pos.distance_squared(pos);
                (entity, unit, pos, health, reinforce_buff, dist_sq)
            })
            .filter(|(_, _, _, _, _, dist_sq)| *dist_sq <= attack_range_sq)
            .collect();

        if valid_targets.is_empty() {
            continue; // No targets in range
        }

        // Sort by distance (closest first), then by UnitId (deterministic tiebreaker)
        valid_targets.sort_by(|a, b| {
            a.5.cmp(&b.5) // Compare distance_squared
                .then_with(|| a.1.id.cmp(&b.1.id)) // Tiebreak by UnitId
        });

        // Attack the first (closest) target
        let (_target_entity, target_unit, _target_pos, mut target_health, target_reinforce_buff, _) = valid_targets.remove(0);

        // Calculate damage with buff modifiers
        let base_damage = attacker_stats.attack_damage;

        // Apply Overcharge buff to attacker's damage
        let effective_damage = match overcharge_buff {
            Some(buff) => (base_damage * Dmg::from_num(buff.damage_multiplier_pct)) / Dmg::from_num(100),
            None => base_damage,
        };

        // Apply Reinforce buff to target's damage reduction
        let mitigated_damage = match target_reinforce_buff {
            Some(buff) => (effective_damage * Dmg::from_num(buff.damage_reduction_pct)) / Dmg::from_num(100),
            None => effective_damage,
        };

        // Deal final damage
        target_health.current -= mitigated_damage;

        // Set cooldown
        attack_state.cooldown_remaining = attacker_stats.attack_cooldown;

        // Emit ProjectileFired event (LOD0)
        events.emit(GameEvent::ProjectileFired {
            attacker_id: attacker_unit.id,
            target_id: target_unit.id,
        });

        // Emit DamageDealt event (LOD0)
        events.emit(GameEvent::DamageDealt {
            attacker_id: attacker_unit.id,
            target_id: target_unit.id,
            damage: mitigated_damage.to_num::<i32>(),
            remaining_hp: target_health.current.to_num::<i32>(),
        });
    }
}

/// Death system - removes Alive, adds Dead when health reaches zero
pub fn death_system(
    mut commands: Commands,
    query: Query<(Entity, &Unit, &Health), With<Alive>>,
    mut events: ResMut<EventLog>,
) {
    for (entity, unit, health) in query.iter() {
        if health.current <= Hp::from_num(0) {
            let stats = unit.unit_type.stats();

            // Remove Alive component
            commands.entity(entity).remove::<Alive>();

            // Add Dead component with respawn timer
            commands.entity(entity).insert(Dead {
                respawn_timer: stats.respawn_ticks,
            });

            // Clear MovementTarget if present
            commands.entity(entity).remove::<MovementTarget>();

            // Emit UnitDied event (LOD1) with no killer for now
            events.emit(GameEvent::UnitDied {
                unit_id: unit.id,
                killer_id: None,
            });
        }
    }
}

/// Respawn system - handles respawn timer and revival
pub fn respawn_system(
    mut commands: Commands,
    mut query: Query<(Entity, &Unit, &mut Dead, &mut Health, &mut AttackState, &mut FixedPos), Without<Alive>>,
    mut rng: ResMut<SimRng>,
    mut events: ResMut<EventLog>,
) {
    for (entity, unit, mut dead, mut health, mut attack_state, mut pos) in query.iter_mut() {
        // Decrement respawn timer
        dead.respawn_timer = dead.respawn_timer.saturating_sub(1);

        if dead.respawn_timer == 0 {
            // Remove Dead component
            commands.entity(entity).remove::<Dead>();

            // Add Alive component
            commands.entity(entity).insert(Alive);

            // Reset health to max
            let stats = unit.unit_type.stats();
            health.current = stats.max_health;
            health.max = stats.max_health;

            // Reset attack cooldown
            attack_state.cooldown_remaining = 0;

            // Set position to team spawn point with small RNG offset
            let base_spawn = if unit.team.0 == 0 {
                (5, 5)
            } else {
                (59, 59)
            };

            let offset_x = (rng.rng.next_u32() % 3) as i32;
            let offset_y = (rng.rng.next_u32() % 3) as i32;

            let spawn_x = base_spawn.0 + offset_x;
            let spawn_y = base_spawn.1 + offset_y;

            *pos = FixedPos::new(spawn_x as i32, spawn_y as i32);

            // Emit UnitRespawned event (LOD1)
            events.emit(GameEvent::UnitRespawned {
                unit_id: unit.id,
                pos: (spawn_x as u16, spawn_y as u16),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::combat::Dmg;
    use crate::resources::map::GameMap;
    use crate::types::ids::{TeamId, UnitId};

    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(GameMap::new(64, 64));
        world.insert_resource(SimRng::new(42));
        world
    }

    #[test]
    fn test_unit_attacks_enemy_in_range() {
        let mut world = create_test_world();

        // Spawn two enemy units close together
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
            health.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify damage was dealt
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        assert!(
            health.current < initial_health,
            "Target should have taken damage"
        );

        let expected_damage = UnitType::Tank.stats().attack_damage;
        assert_eq!(
            health.current,
            initial_health - expected_damage,
            "Damage should match attack_damage"
        );
    }

    #[test]
    fn test_unit_doesnt_attack_ally() {
        let mut world = create_test_world();

        // Spawn two same-team units close together
        let unit1_id = UnitId::new(0, 0);
        let unit2_id = UnitId::new(0, 1);

        spawn_unit(&mut world.commands(), UnitType::Tank, unit1_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, unit2_id, TeamId::new(0), FixedPos::new(12, 10));
        world.flush();

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == unit2_id).unwrap();
            health.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify NO damage was dealt
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == unit2_id).unwrap();

        assert_eq!(
            health.current,
            initial_health,
            "Ally should not take damage"
        );
    }

    #[test]
    fn test_attack_cooldown() {
        let mut world = create_test_world();

        // Spawn attacker and target
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Run combat system once - should attack
        world.run_system_once(combat_system).unwrap();

        // Check cooldown was set
        let cooldown_after_attack = {
            let mut query = world.query::<(&Unit, &AttackState)>();
            let (_, attack_state) = query.iter(&world).find(|(u, _)| u.id == attacker_id).unwrap();
            attack_state.cooldown_remaining
        };

        let expected_cooldown = UnitType::Tank.stats().attack_cooldown;
        assert_eq!(
            cooldown_after_attack,
            expected_cooldown,
            "Cooldown should be set after attack"
        );

        // Get health after first attack
        let health_after_first = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
            health.current
        };

        // Run combat system again - should NOT attack (on cooldown)
        world.run_system_once(combat_system).unwrap();

        // Verify health unchanged
        let health_after_second = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
            health.current
        };

        assert_eq!(
            health_after_second,
            health_after_first,
            "Should not attack while on cooldown"
        );

        // Drain cooldown
        for _ in 0..expected_cooldown {
            world.run_system_once(combat_system).unwrap();
        }

        // Should attack again now
        let health_after_cooldown = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
            health.current
        };

        assert!(
            health_after_cooldown < health_after_second,
            "Should attack again after cooldown expires"
        );
    }

    #[test]
    fn test_unit_dies_at_zero_hp() {
        let mut world = create_test_world();

        // Spawn a unit
        let unit_id = UnitId::new(0, 0);
        spawn_unit(&mut world.commands(), UnitType::Scout, unit_id, TeamId::new(0), FixedPos::new(10, 10));
        world.flush();

        // Get entity and manually set HP to 1
        let entity = {
            let mut query = world.query::<(Entity, &Unit)>();
            query.iter(&world).find(|(_, u)| u.id == unit_id).unwrap().0
        };

        {
            let mut query = world.query::<&mut Health>();
            let mut health = query.get_mut(&mut world, entity).unwrap();
            health.current = Hp::from_num(1);
        }

        // Deal damage to bring to 0
        {
            let mut query = world.query::<&mut Health>();
            let mut health = query.get_mut(&mut world, entity).unwrap();
            health.current -= Dmg::from_num(10); // Overkill
        }

        // Run death system
        world.run_system_once(death_system).unwrap();
        world.flush();

        // Verify Alive component removed
        {
            let mut query = world.query::<(&Unit, &Alive)>();
            let alive_count = query.iter(&world).filter(|(u, _)| u.id == unit_id).count();
            assert_eq!(alive_count, 0, "Alive component should be removed");
        }

        // Verify Dead component added
        {
            let mut query = world.query::<(&Unit, &Dead)>();
            let dead_units: Vec<_> = query.iter(&world).filter(|(u, _)| u.id == unit_id).collect();
            assert_eq!(dead_units.len(), 1, "Dead component should be added");
        }
    }

    #[test]
    fn test_unit_respawns_after_timer() {
        let mut world = create_test_world();

        // Spawn and kill a unit
        let unit_id = UnitId::new(0, 0);
        spawn_unit(&mut world.commands(), UnitType::Scout, unit_id, TeamId::new(0), FixedPos::new(10, 10));
        world.flush();

        let entity = {
            let mut query = world.query::<(Entity, &Unit)>();
            query.iter(&world).find(|(_, u)| u.id == unit_id).unwrap().0
        };

        // Kill the unit
        world.commands().entity(entity).remove::<Alive>();
        world.commands().entity(entity).insert(Dead {
            respawn_timer: UnitType::Scout.stats().respawn_ticks,
        });
        {
            let mut query = world.query::<&mut Health>();
            let mut health = query.get_mut(&mut world, entity).unwrap();
            health.current = Hp::from_num(0);
        }
        world.flush();

        // Run respawn system for respawn_ticks iterations
        let respawn_ticks = UnitType::Scout.stats().respawn_ticks;
        for _ in 0..respawn_ticks {
            world.run_system_once(respawn_system).unwrap();
            world.flush();
        }

        // Verify Alive component added
        {
            let mut query = world.query::<(&Unit, &Alive)>();
            let alive_count = query.iter(&world).filter(|(u, _)| u.id == unit_id).count();
            assert_eq!(alive_count, 1, "Unit should be alive after respawn");
        }

        // Verify health restored
        {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == unit_id).unwrap();
            assert_eq!(
                health.current,
                health.max,
                "Health should be restored to max"
            );
        }
    }

    #[test]
    fn test_overcharge_increases_damage() {
        let mut world = create_test_world();

        // Spawn attacker with OverchargeBuff and target
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Add OverchargeBuff to attacker (150% damage)
        let attacker_entity = {
            let mut query = world.query::<(Entity, &Unit)>();
            query.iter(&world).find(|(_, u)| u.id == attacker_id).unwrap().0
        };
        world.commands().entity(attacker_entity).insert(OverchargeBuff {
            damage_multiplier_pct: 150,
            ticks_remaining: 10,
        });
        world.flush();

        // Get initial target health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
            health.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify damage dealt is increased by 50% (150% of base)
        let base_damage = UnitType::Tank.stats().attack_damage;
        let expected_damage = (base_damage * Dmg::from_num(150)) / Dmg::from_num(100);

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        assert_eq!(
            health.current,
            initial_health - expected_damage,
            "Overcharge should increase damage to 150%"
        );
    }

    #[test]
    fn test_reinforce_reduces_damage() {
        let mut world = create_test_world();

        // Spawn attacker and target with ReinforceBuff
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Add ReinforceBuff to target (70% damage taken = 30% reduction)
        let target_entity = {
            let mut query = world.query::<(Entity, &Unit)>();
            query.iter(&world).find(|(_, u)| u.id == target_id).unwrap().0
        };
        world.commands().entity(target_entity).insert(ReinforceBuff {
            damage_reduction_pct: 70,
            ticks_remaining: 10,
        });
        world.flush();

        // Get initial target health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
            health.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify damage dealt is reduced to 70% of base
        let base_damage = UnitType::Tank.stats().attack_damage;
        let expected_damage = (base_damage * Dmg::from_num(70)) / Dmg::from_num(100);

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        assert_eq!(
            health.current,
            initial_health - expected_damage,
            "Reinforce should reduce damage to 70%"
        );
    }
}

