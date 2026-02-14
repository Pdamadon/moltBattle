use bevy_ecs::prelude::{Commands, Entity, Query, Res, ResMut, With};
use crate::components::unit::{Alive, AttackState, Health, Unit, UnitType};
use crate::math::combat::{Dmg, Hp};
use crate::math::position::FixedPos;
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::simulation::rng::SimRng;
use crate::systems::tactics::{OverchargeBuff, ReinforceBuff};
use crate::types::event::GameEvent;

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

/// Death system - permanently despawns dead units and frees supply
pub fn death_system(
    mut commands: Commands,
    query: Query<(Entity, &Unit, &Health), With<Alive>>,
    mut events: ResMut<EventLog>,
    mut team_resources: ResMut<TeamResources>,
    balance: Res<BalanceConfig>,
) {
    for (entity, unit, health) in query.iter() {
        if health.current <= Hp::from_num(0) {
            // Free supply
            let supply_cost = if unit.unit_type == UnitType::Worker {
                balance.worker.cost.supply
            } else {
                balance.units.get(unit.unit_type.balance_key())
                    .map(|c| c.cost.supply)
                    .unwrap_or(1)
            };
            team_resources.free_supply(unit.team.0, supply_cost);

            // Emit UnitDied event (LOD1) with no killer for now
            events.emit(GameEvent::UnitDied {
                unit_id: unit.id,
                killer_id: None,
            });

            // Permanently despawn (no respawn in v2.0)
            commands.entity(entity).despawn();
        }
    }
}

// REMOVED: respawn_system — v2.0 has permanent death, no respawns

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
        world.insert_resource(TeamResources::default());
        world.insert_resource(BalanceConfig::load());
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

        // Verify entity is despawned (not just Alive removed)
        assert!(world.get_entity(entity).is_err(), "Entity should be despawned");
    }

    #[test]
    fn test_death_frees_supply() {
        let mut world = create_test_world();

        // Set initial supply state
        {
            let mut team_resources = world.resource_mut::<TeamResources>();
            team_resources.supply_used[0] = 10;
            team_resources.supply_cap[0] = 20;
        }

        // Spawn a Scout (supply cost should be 1 from balance config)
        let unit_id = UnitId::new(0, 0);
        spawn_unit(&mut world.commands(), UnitType::Scout, unit_id, TeamId::new(0), FixedPos::new(10, 10));
        world.flush();

        let entity = {
            let mut query = world.query::<(Entity, &Unit)>();
            query.iter(&world).find(|(_, u)| u.id == unit_id).unwrap().0
        };

        // Set HP to 0
        {
            let mut query = world.query::<&mut Health>();
            let mut health = query.get_mut(&mut world, entity).unwrap();
            health.current = Hp::from_num(0);
        }

        // Get supply cost from balance config
        let supply_cost = {
            let balance = world.resource::<BalanceConfig>();
            balance.units.get("Scout").unwrap().cost.supply
        };

        // Run death system
        world.run_system_once(death_system).unwrap();
        world.flush();

        // Verify supply was freed
        {
            let team_resources = world.resource::<TeamResources>();
            assert_eq!(
                team_resources.supply_used[0],
                10 - supply_cost,
                "Supply should be freed when unit dies"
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

