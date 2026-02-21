use bevy_ecs::prelude::{Commands, Entity, Query, Res, ResMut, With};
use crate::components::abilities::{Cloak, Cloaked, ConcussiveShells, SiegeMode, SniperSetup, Slowed, StimPack};
use crate::components::unit::{Alive, AttackState, AttackTarget, Health, LastAttackAlert, Unit, UnitType};
use crate::math::combat::{damage_multiplier, apply_armor_reduction, Dmg, Hp};
use crate::math::position::{FixedPos, FixedVel, Pos, Vel};
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::resources::map::GameMap;
use crate::resources::upgrades::TeamUpgrades;
use crate::simulation::rng::SimRng;
use crate::systems::tactics::{OverchargeBuff, ReinforceBuff};
use crate::types::event::GameEvent;
use crate::types::ids::TeamId;
use rand::Rng;

/// Derive facing direction from unit velocity
/// If velocity is zero, default to east (1, 0)
fn derive_facing(velocity: &FixedVel) -> (Vel, Vel) {
    if velocity.dx == Vel::from_num(0) && velocity.dy == Vel::from_num(0) {
        // Stationary - default to east
        (Vel::from_num(1), Vel::from_num(0))
    } else {
        (velocity.dx, velocity.dy)
    }
}

/// Check if target is within a 90-degree cone from attacker
/// Uses dot product: target is in cone if dot > cos(45°) * |facing| * |to_target|
/// For 90-degree cone, half-angle is 45 degrees, cos(45) ≈ 0.707
fn is_in_cone(
    attacker_pos: &FixedPos,
    facing_dx: Vel,
    facing_dy: Vel,
    target_pos: &FixedPos,
    max_range: Pos,
) -> bool {
    // Check if target is within max_range
    let dist_sq = attacker_pos.distance_squared(target_pos);
    let range_sq = max_range * max_range;
    if dist_sq > range_sq {
        return false;
    }

    // Vector from attacker to target
    let to_target_x = target_pos.x - attacker_pos.x;
    let to_target_y = target_pos.y - attacker_pos.y;

    // Dot product
    let dot = facing_dx * to_target_x + facing_dy * to_target_y;

    // Target must be in front (dot > 0)
    if dot <= Vel::from_num(0) {
        return false;
    }

    // For 90-degree cone: cos(45°) ≈ 0.707, cos²(45°) ≈ 0.5
    // Check: dot² >= 0.5 * |facing|² * |to_target|²
    let dot_sq = dot * dot;
    let facing_mag_sq = facing_dx * facing_dx + facing_dy * facing_dy;
    let to_target_mag_sq = to_target_x * to_target_x + to_target_y * to_target_y;

    // Use 0.5 for cos²(45°)
    let threshold = (facing_mag_sq * to_target_mag_sq) / Vel::from_num(2);

    dot_sq >= threshold
}

/// Apply splash damage to all enemies within radius of epicenter
/// Uses 3-tier falloff: 100% inner, 50% medium, 25% outer
/// base_damage should be the final damage dealt to primary target (post-type-multiplier, post-armor)
fn apply_splash_damage(
    epicenter: &FixedPos,
    splash_radius: Pos,
    base_damage: Dmg,
    attacker_team: TeamId,
    primary_target: Entity,
    all_units: &[(Entity, TeamId, FixedPos)],
) -> Vec<(Entity, Dmg)> {
    let mut splash_damages = Vec::new();
    let radius_sq = splash_radius * splash_radius;

    for (entity, team, pos) in all_units {
        // Skip primary target (already damaged) and friendly units
        if *entity == primary_target || *team == attacker_team {
            continue;
        }

        let dist_sq = epicenter.distance_squared(pos);

        // 3-tier falloff:
        // Inner (dist_sq <= radius_sq / 4): 100% damage
        // Medium (dist_sq <= radius_sq): 50% damage
        // Outer (dist_sq <= radius_sq * 2): 25% damage
        let four = Pos::from_num(4);
        let two = Pos::from_num(2);

        let damage_multiplier = if dist_sq <= radius_sq / four {
            Dmg::from_num(1) // 100%
        } else if dist_sq <= radius_sq {
            Dmg::from_num(1) / Dmg::from_num(2) // 50%
        } else if dist_sq <= radius_sq * two {
            Dmg::from_num(1) / Dmg::from_num(4) // 25%
        } else {
            continue; // Beyond outer radius
        };

        // Apply falloff to base damage (which is already post-pipeline for primary target)
        let splash_damage = base_damage * damage_multiplier;

        splash_damages.push((*entity, splash_damage));
    }

    splash_damages
}

/// Combat system - handles targeting, damage, and cooldowns
pub fn combat_system(
    mut commands: Commands,
    mut attackers: Query<(Entity, &Unit, &FixedPos, &FixedVel, &mut AttackState, Option<&OverchargeBuff>, Option<&SniperSetup>, Option<&ConcussiveShells>, Option<&mut StimPack>, Option<&mut SiegeMode>, Option<&mut Cloak>, Option<&AttackTarget>), With<Alive>>,
    mut targets: Query<(Entity, &Unit, &FixedPos, &mut Health, Option<&ReinforceBuff>), With<Alive>>,
    attack_alerts: Query<&LastAttackAlert>,
    mut events: ResMut<EventLog>,
    team_upgrades: Res<TeamUpgrades>,
    map: Res<GameMap>,
    mut rng: ResMut<SimRng>,
    tick: Res<crate::simulation::tick::TickCounter>,
) {
    // Collect all unit positions for splash calculations (before mutable borrows)
    let all_unit_data: Vec<(Entity, TeamId, FixedPos)> = targets.iter()
        .map(|(entity, unit, pos, _, _)| (entity, unit.team, *pos))
        .collect();

    // Collect all attackers and sort by UnitId for determinism
    let mut attacker_list: Vec<_> = attackers.iter_mut().collect();
    attacker_list.sort_by_key(|(_, unit, _, _, _, _, _, _, _, _, _, _)| unit.id);

    // Deferred splash damage list to avoid borrow checker conflicts
    let mut deferred_splash: Vec<(Entity, Dmg, crate::types::ids::UnitId)> = Vec::new();
    // Deferred slow application list for Marauder attacks
    let mut deferred_slows: Vec<(Entity, u32, u32)> = Vec::new();
    // Deferred under-attack alerts: (target_entity, target_unit_id, attacker_unit_id, target_position)
    let mut deferred_attack_alerts: Vec<(Entity, crate::types::ids::UnitId, crate::types::ids::UnitId, (u16, u16))> = Vec::new();

    for (attacker_entity, attacker_unit, attacker_pos, attacker_vel, mut attack_state, overcharge_buff, sniper_setup, concussive_shells, mut stim_pack, mut siege_mode, mut cloak, attack_target) in attacker_list {
        // Get attacker elevation for combat bonuses
        let ax = attacker_pos.x.to_num::<usize>();
        let ay = attacker_pos.y.to_num::<usize>();
        let attacker_elev = map.get_elevation(ax, ay);

        // Sniper setup gate: Skip if Sniper and not setup
        if attacker_unit.unit_type == UnitType::Sniper {
            if let Some(setup) = sniper_setup {
                if !setup.is_setup {
                    continue; // Sniper cannot attack until setup
                }
            }
        }

        // Siege Mode transforming gate: Skip if Tank is mid-transformation
        if attacker_unit.unit_type == UnitType::Tank {
            if let Some(ref siege) = siege_mode {
                if siege.is_transforming {
                    continue; // Tank cannot attack during transformation
                }
            }
        }

        // Handle cooldown
        if attack_state.cooldown_remaining > 0 {
            attack_state.cooldown_remaining -= 1;
            continue;
        }

        // Find targets within range
        let attacker_stats = attacker_unit.unit_type.stats();
        let attack_range_sq = attacker_stats.attack_range * attacker_stats.attack_range;

        // Firebat uses cone attack instead of single-target
        if attacker_unit.unit_type == UnitType::Firebat {
            // Derive facing direction from velocity
            let (facing_dx, facing_dy) = derive_facing(attacker_vel);

            // Apply elevation range bonus for high ground
            let elevation_range_bonus = if attacker_elev > 0 { Pos::from_num(1) } else { Pos::from_num(0) };
            let cone_effective_range = attacker_stats.attack_range + elevation_range_bonus;

            // Find all enemies in cone
            let cone_targets: Vec<_> = targets.iter_mut()
                .filter(|(_, target_unit, target_pos, _, _)| {
                    target_unit.team != attacker_unit.team &&
                    is_in_cone(attacker_pos, facing_dx, facing_dy, target_pos, cone_effective_range)
                })
                .collect();

            if cone_targets.is_empty() {
                continue; // No targets in cone
            }

            // Calculate damage (same for all cone targets)
            let base_damage = attacker_stats.attack_damage;

            // Add weapon upgrade bonus
            let weapon_bonus = Dmg::from_num(team_upgrades.weapon_level[attacker_unit.team.0 as usize]);
            let effective_base_damage = base_damage + weapon_bonus;

            // Apply Overcharge buff
            let buffed_damage = match overcharge_buff {
                Some(buff) => (effective_base_damage * Dmg::from_num(buff.damage_multiplier_pct)) / Dmg::from_num(100),
                None => effective_base_damage,
            };

            let damage_type = attacker_unit.unit_type.damage_type();

            // Attack each target in cone
            for (target_entity, target_unit, target_pos, mut target_health, target_reinforce_buff) in cone_targets {
                // Check miss chance for low ground attacker vs high ground target
                let tx = target_pos.x.to_num::<usize>();
                let ty = target_pos.y.to_num::<usize>();
                let target_elev = map.get_elevation(tx, ty);

                if attacker_elev < target_elev {
                    let roll = rng.rng.gen_range(0u32..100u32);
                    if roll < 30 {
                        // Attack missed - emit event and skip damage for this target
                        events.emit(GameEvent::AttackMissed {
                            attacker_id: attacker_unit.id,
                            target_id: target_unit.id,
                        });
                        continue; // Skip damage for this target, continue with other cone targets
                    }
                }

                // Apply damage type vs armor class multiplier
                let armor_class = target_unit.unit_type.armor_class();
                let multiplier = damage_multiplier(damage_type, armor_class);
                let type_modified_damage = buffed_damage * multiplier;

                // Apply flat armor reduction with upgrade bonus
                let target_stats = target_unit.unit_type.stats();
                let armor_bonus = team_upgrades.armor_level[target_unit.team.0 as usize] as i32;
                let effective_armor = target_stats.armor_value + armor_bonus;
                let armor_reduced_damage = apply_armor_reduction(type_modified_damage, effective_armor);

                // Apply Reinforce buff
                let final_damage = match target_reinforce_buff {
                    Some(buff) => (armor_reduced_damage * Dmg::from_num(buff.damage_reduction_pct)) / Dmg::from_num(100),
                    None => armor_reduced_damage,
                };

                // Deal damage
                target_health.current -= final_damage;

                // Emit DamageDealt event
                events.emit(GameEvent::DamageDealt {
                    attacker_id: attacker_unit.id,
                    target_id: target_unit.id,
                    damage: final_damage.to_num::<i32>(),
                    remaining_hp: target_health.current.to_num::<i32>(),
                });

                // Track for under-attack alert
                deferred_attack_alerts.push((target_entity, target_unit.id, attacker_unit.id, (tx as u16, ty as u16)));
            }

            // Set cooldown after cone attack
            attack_state.cooldown_remaining = attacker_stats.attack_cooldown;

            // Apply StimPack attack speed bonus (50% reduced cooldown)
            if let Some(ref stim) = stim_pack {
                if stim.is_active {
                    attack_state.cooldown_remaining = attack_state.cooldown_remaining * 50 / 100;
                }
            }

            // Cloak breaks on attack (Firebat can't have Cloak, but keeping consistency)
            if let Some(ref mut cloak_comp) = cloak {
                if cloak_comp.is_active {
                    cloak_comp.is_active = false;
                    commands.entity(attacker_entity).remove::<Cloaked>();
                }
            }

            continue; // Skip normal single-target attack logic
        }

        // Normal single-target attack (non-Firebat units)
        // Determine attack range (Siege Mode increases Tank range from 4 to 8)
        let effective_range = if attacker_unit.unit_type == UnitType::Tank {
            if let Some(ref siege) = siege_mode {
                if siege.is_active && !siege.is_transforming {
                    Pos::from_num(8) // Siege mode range
                } else {
                    attacker_stats.attack_range // Normal range
                }
            } else {
                attacker_stats.attack_range
            }
        } else {
            attacker_stats.attack_range
        };

        // Priority target: if attacker has AttackTarget::Unit, check if that specific target is in range
        let priority_target = if let Some(AttackTarget::Unit { target_entity: priority_entity, .. }) = attack_target {
            if let Ok((t_entity, t_unit, t_pos, t_health, t_reinforce)) = targets.get_mut(*priority_entity) {
                if t_unit.team != attacker_unit.team {
                    let tx = t_pos.x.to_num::<usize>();
                    let ty = t_pos.y.to_num::<usize>();
                    let target_elev = map.get_elevation(tx, ty);
                    let elevation_range_bonus = if attacker_elev > target_elev {
                        Pos::from_num(1)
                    } else {
                        Pos::from_num(0)
                    };
                    let final_effective_range = effective_range + elevation_range_bonus;
                    let final_range_sq = final_effective_range * final_effective_range;
                    let dist_sq = attacker_pos.distance_squared(t_pos);
                    if dist_sq <= final_range_sq {
                        Some((t_entity, t_unit, t_pos, t_health, t_reinforce))
                    } else {
                        None // Priority target exists but out of range, fall through to normal
                    }
                } else {
                    None
                }
            } else {
                None // Priority target not found (dead/despawned)
            }
        } else {
            None
        };

        // Select target: priority target if available, otherwise find closest enemy
        let (target_entity, target_unit, target_pos, mut target_health, target_reinforce_buff) = if let Some(pt) = priority_target {
            pt
        } else {
            // Collect valid targets (enemy team, within range with elevation bonus)
            let mut valid_targets: Vec<_> = targets.iter_mut()
                .filter(|(_, target_unit, target_pos, _, _)| {
                    if target_unit.team == attacker_unit.team {
                        return false;
                    }

                    // Get target elevation
                    let tx = target_pos.x.to_num::<usize>();
                    let ty = target_pos.y.to_num::<usize>();
                    let target_elev = map.get_elevation(tx, ty);

                    // Apply elevation range bonus: +1 if attacker on higher ground
                    let elevation_range_bonus = if attacker_elev > target_elev {
                        Pos::from_num(1)
                    } else {
                        Pos::from_num(0)
                    };
                    let final_effective_range = effective_range + elevation_range_bonus;
                    let final_range_sq = final_effective_range * final_effective_range;

                    let dist_sq = attacker_pos.distance_squared(target_pos);
                    dist_sq <= final_range_sq
                })
                .map(|(entity, unit, pos, health, reinforce_buff)| {
                    let dist_sq = attacker_pos.distance_squared(pos);
                    (entity, unit, pos, health, reinforce_buff, dist_sq)
                })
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
            let (entity, unit, pos, health, reinforce_buff, _) = valid_targets.remove(0);
            (entity, unit, pos, health, reinforce_buff)
        };

        // Get target elevation for miss chance check
        let tx = target_pos.x.to_num::<usize>();
        let ty = target_pos.y.to_num::<usize>();
        let target_elev = map.get_elevation(tx, ty);

        // Check miss chance for low ground attacker vs high ground target
        if attacker_elev < target_elev {
            let roll = rng.rng.gen_range(0u32..100u32);
            if roll < 30 {
                // Attack missed
                events.emit(GameEvent::AttackMissed {
                    attacker_id: attacker_unit.id,
                    target_id: target_unit.id,
                });
                attack_state.cooldown_remaining = attacker_stats.attack_cooldown;
                continue;
            }
        }

        // Calculate damage with full pipeline: base -> siege mode -> weapon upgrade -> buff -> type multiplier -> armor (+ upgrade) -> reinforce
        let mut base_damage = attacker_stats.attack_damage;

        // Apply Siege Mode damage bonus for Tank (2x damage)
        if attacker_unit.unit_type == UnitType::Tank {
            if let Some(ref siege) = siege_mode {
                if siege.is_active && !siege.is_transforming {
                    base_damage = base_damage * Dmg::from_num(2);
                }
            }
        }

        // Add weapon upgrade bonus
        let weapon_bonus = Dmg::from_num(team_upgrades.weapon_level[attacker_unit.team.0 as usize]);
        let effective_base_damage = base_damage + weapon_bonus;

        // Apply Overcharge buff to attacker's damage
        let buffed_damage = match overcharge_buff {
            Some(buff) => (effective_base_damage * Dmg::from_num(buff.damage_multiplier_pct)) / Dmg::from_num(100),
            None => effective_base_damage,
        };

        // Apply damage type vs armor class multiplier
        let damage_type = attacker_unit.unit_type.damage_type();
        let armor_class = target_unit.unit_type.armor_class();
        let multiplier = damage_multiplier(damage_type, armor_class);
        let type_modified_damage = buffed_damage * multiplier;

        // Apply flat armor reduction (minimum 1 damage) with upgrade bonus
        let target_stats = target_unit.unit_type.stats();
        let armor_bonus = team_upgrades.armor_level[target_unit.team.0 as usize] as i32;
        let effective_armor = target_stats.armor_value + armor_bonus;
        let mut armor_reduced_damage = apply_armor_reduction(type_modified_damage, effective_armor);

        // Sniper headshot bonus: +25 damage if target below 50% HP
        if attacker_unit.unit_type == UnitType::Sniper {
            if let Some(setup) = sniper_setup {
                let half_hp = target_health.max / Hp::from_num(2);
                if target_health.current < half_hp {
                    armor_reduced_damage += setup.headshot_bonus;
                }
            }
        }

        // Apply Reinforce buff to target's damage reduction
        let final_damage = match target_reinforce_buff {
            Some(buff) => (armor_reduced_damage * Dmg::from_num(buff.damage_reduction_pct)) / Dmg::from_num(100),
            None => armor_reduced_damage,
        };

        // Deal final damage
        target_health.current -= final_damage;

        // Set cooldown
        attack_state.cooldown_remaining = attacker_stats.attack_cooldown;

        // Apply StimPack attack speed bonus (50% reduced cooldown)
        if let Some(ref stim) = stim_pack {
            if stim.is_active {
                attack_state.cooldown_remaining = attack_state.cooldown_remaining * 50 / 100;
            }
        }

        // Cloak breaks on attack
        if let Some(ref mut cloak_comp) = cloak {
            if cloak_comp.is_active {
                cloak_comp.is_active = false;
                commands.entity(attacker_entity).remove::<Cloaked>();
            }
        }

        // Emit ProjectileFired event (LOD0)
        events.emit(GameEvent::ProjectileFired {
            attacker_id: attacker_unit.id,
            target_id: target_unit.id,
        });

        // Emit DamageDealt event (LOD0)
        events.emit(GameEvent::DamageDealt {
            attacker_id: attacker_unit.id,
            target_id: target_unit.id,
            damage: final_damage.to_num::<i32>(),
            remaining_hp: target_health.current.to_num::<i32>(),
        });

        // Track for under-attack alert
        deferred_attack_alerts.push((target_entity, target_unit.id, attacker_unit.id, (tx as u16, ty as u16)));

        // Marauder applies slow on hit
        if attacker_unit.unit_type == UnitType::Marauder {
            if let Some(shells) = concussive_shells {
                deferred_slows.push((target_entity, shells.slow_duration, shells.slow_percent));
            }
        }

        // If attacker is Tank in siege mode, apply splash damage
        if attacker_unit.unit_type == UnitType::Tank {
            if let Some(ref siege) = siege_mode {
                if siege.is_active && !siege.is_transforming {
                    let splash_damages = apply_splash_damage(
                        target_pos,
                        Pos::from_num(2),
                        final_damage, // Use final damage (including all modifiers) as base
                        attacker_unit.team,
                        target_entity,
                        &all_unit_data,
                    );

                    // Collect splash damage for deferred application
                    for (entity, damage) in splash_damages {
                        deferred_splash.push((entity, damage, attacker_unit.id));
                    }
                }
            }
        }
    }

    // Apply deferred splash damage
    for (entity, damage, attacker_id) in deferred_splash {
        if let Ok((_, target_unit, _, mut target_health, _)) = targets.get_mut(entity) {
            target_health.current -= damage;

            // Emit DamageDealt event for splash
            events.emit(GameEvent::DamageDealt {
                attacker_id,
                target_id: target_unit.id,
                damage: damage.to_num::<i32>(),
                remaining_hp: target_health.current.to_num::<i32>(),
            });
        }
    }

    // Apply deferred slows from Marauder attacks
    for (entity, duration, percent) in deferred_slows {
        commands.entity(entity).insert(Slowed {
            duration_remaining: duration,
            speed_reduction_pct: percent,
        });
    }

    // Emit debounced UnitUnderAttack events (max once per 20 ticks per entity)
    let current_tick = tick.current;
    let mut alerted_this_tick: std::collections::HashSet<Entity> = std::collections::HashSet::new();
    for (target_entity, target_unit_id, attacker_unit_id, pos) in deferred_attack_alerts {
        if alerted_this_tick.contains(&target_entity) {
            continue;
        }
        let should_alert = match attack_alerts.get(target_entity) {
            Ok(last) => current_tick.saturating_sub(last.tick) >= 20,
            Err(_) => true, // No previous alert
        };
        if should_alert {
            events.emit(GameEvent::UnitUnderAttack {
                unit_id: target_unit_id,
                attacker_id: attacker_unit_id,
                pos,
            });
            commands.entity(target_entity).insert(LastAttackAlert { tick: current_tick });
            alerted_this_tick.insert(target_entity);
        }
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
        world.insert_resource(crate::resources::upgrades::TeamUpgrades::default());
        world.insert_resource(crate::simulation::tick::TickCounter::new());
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

        // Tank (Explosive, 25 dmg) vs Tank (Armored, armor 1)
        // Damage: 25 * 1.0 (Explosive vs Armored) - 1 (armor) = 24
        let expected_damage = Dmg::from_num(24);
        assert_eq!(
            health.current,
            initial_health - expected_damage,
            "Damage should be type-modified and armor-reduced"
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

        // Tank (Explosive, 25 dmg) vs Tank (Armored, armor 1) with 150% Overcharge
        // Damage: (25 * 1.5) * 1.0 (Explosive vs Armored) - 1 (armor) = 37.5 - 1 = 36.5 -> 36
        let base_damage = UnitType::Tank.stats().attack_damage;
        let buffed = (base_damage * Dmg::from_num(150)) / Dmg::from_num(100);
        let type_modified = buffed * Dmg::from_num(1); // Explosive vs Armored = 1.0x
        let expected_damage = apply_armor_reduction(type_modified, 1);

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        assert_eq!(
            health.current,
            initial_health - expected_damage,
            "Overcharge should increase damage through full pipeline"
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

        // Tank (Explosive, 25 dmg) vs Tank (Armored, armor 1) with 70% Reinforce
        // Damage: (25 * 1.0 - 1) * 0.7 = 24 * 0.7 = 16.8 -> 16
        let base_damage = UnitType::Tank.stats().attack_damage;
        let type_modified = base_damage * Dmg::from_num(1); // Explosive vs Armored = 1.0x
        let armor_reduced = apply_armor_reduction(type_modified, 1);
        let expected_damage = (armor_reduced * Dmg::from_num(70)) / Dmg::from_num(100);

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        assert_eq!(
            health.current,
            initial_health - expected_damage,
            "Reinforce should reduce damage through full pipeline"
        );
    }

    #[test]
    fn test_tank_splash_hits_nearby_enemies() {
        use crate::components::abilities::SiegeMode;
        let mut world = create_test_world();

        // Spawn Tank attacker and two enemy targets
        let attacker_id = UnitId::new(0, 0);
        let target1_id = UnitId::new(1, 0);
        let target2_id = UnitId::new(1, 1);

        let tank_entity = spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target1_id, TeamId::new(1), FixedPos::new(12, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target2_id, TeamId::new(1), FixedPos::new(13, 10));
        world.flush();

        // Activate Siege Mode for splash damage
        {
            let mut siege = world.get_mut::<SiegeMode>(tank_entity).unwrap();
            siege.is_active = true;
            siege.is_transforming = false;
        }

        // Get initial health of both targets
        let initial_health1 = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap();
            health.current
        };
        let initial_health2 = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap();
            health.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify primary target took direct damage
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health1) = query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap();
        assert!(
            health1.current < initial_health1,
            "Primary target should take direct damage"
        );

        // Verify secondary target took splash damage (within radius 2)
        let (_, health2) = query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap();
        assert!(
            health2.current < initial_health2,
            "Secondary target within radius 2 should take splash damage"
        );
    }

    #[test]
    fn test_tank_splash_no_friendly_fire() {
        let mut world = create_test_world();

        // Spawn Tank attacker, enemy Tank target, and friendly Tank near enemy
        // Use Tanks so they all have same stats, and we can control positioning better
        // Attacker at (10,10), enemy at (12,10) (distance 2, within range 4)
        // Friendly at (13,10) (distance 1 from enemy, within splash radius 2)
        let attacker_id = UnitId::new(0, 0);
        let enemy_id = UnitId::new(1, 0);
        let friendly_id = UnitId::new(0, 1);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, enemy_id, TeamId::new(1), FixedPos::new(12, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, friendly_id, TeamId::new(0), FixedPos::new(13, 10));
        world.flush();

        // Put enemy on cooldown so it doesn't counter-attack
        let enemy_entity = {
            let mut query = world.query::<(Entity, &Unit)>();
            query.iter(&world).find(|(_, u)| u.id == enemy_id).unwrap().0
        };
        {
            let mut query = world.query::<&mut AttackState>();
            let mut attack_state = query.get_mut(&mut world, enemy_entity).unwrap();
            attack_state.cooldown_remaining = 100; // Long cooldown
        }

        // Get initial health of friendly unit
        let initial_friendly_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == friendly_id).unwrap();
            health.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify friendly unit took NO damage (even though it's within splash radius of enemy target)
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == friendly_id).unwrap();
        assert_eq!(
            health.current,
            initial_friendly_health,
            "Friendly unit should not take splash damage"
        );
    }

    #[test]
    fn test_tank_splash_falloff() {
        use crate::components::abilities::SiegeMode;
        let mut world = create_test_world();

        // Spawn Tank and three targets at different distances
        let attacker_id = UnitId::new(0, 0);
        let target_close_id = UnitId::new(1, 0); // Primary target at (12, 10)
        let target_inner_id = UnitId::new(1, 1); // Inner radius at (12.5, 10) - dist ~0.5
        let target_medium_id = UnitId::new(1, 2); // Medium radius at (13, 10) - dist 1
        let target_outer_id = UnitId::new(1, 3); // Outer radius at (14, 10) - dist 2

        let tank_entity = spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_close_id, TeamId::new(1), FixedPos::new(12, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_inner_id, TeamId::new(1), FixedPos::new(12, 10)); // Same as close for inner test
        spawn_unit(&mut world.commands(), UnitType::Marine, target_medium_id, TeamId::new(1), FixedPos::new(13, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_outer_id, TeamId::new(1), FixedPos::new(14, 10));
        world.flush();

        // Activate Siege Mode for splash damage
        {
            let mut siege = world.get_mut::<SiegeMode>(tank_entity).unwrap();
            siege.is_active = true;
            siege.is_transforming = false;
        }

        // Get initial healths
        let initial_medium = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_medium_id).unwrap().1.current
        };
        let initial_outer = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_outer_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Check damages - medium should take 50% splash, outer should take 25% splash
        let final_medium = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_medium_id).unwrap().1.current
        };
        let final_outer = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_outer_id).unwrap().1.current
        };

        let damage_medium = initial_medium - final_medium;
        let damage_outer = initial_outer - final_outer;

        // Outer should take less damage than medium (25% vs 50%)
        assert!(
            damage_outer < damage_medium,
            "Outer radius should take less damage than medium radius"
        );
    }

    #[test]
    fn test_tank_splash_outside_radius() {
        let mut world = create_test_world();

        // Spawn Tank and target far outside splash radius
        let attacker_id = UnitId::new(0, 0);
        let target_close_id = UnitId::new(1, 0);
        let target_far_id = UnitId::new(1, 1);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_close_id, TeamId::new(1), FixedPos::new(12, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_far_id, TeamId::new(1), FixedPos::new(18, 10)); // 6 cells away
        world.flush();

        // Get initial health of far target
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_far_id).unwrap();
            health.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify far target took NO splash damage
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_far_id).unwrap();
        assert_eq!(
            health.current,
            initial_health,
            "Target beyond splash radius should take no damage"
        );
    }

    #[test]
    fn test_firebat_cone_hits_enemies_in_arc() {
        let mut world = create_test_world();

        // Spawn Firebat with velocity facing east, and enemies at 45-degree angle
        let attacker_id = UnitId::new(0, 0);
        let target1_id = UnitId::new(1, 0); // East
        let target2_id = UnitId::new(1, 1); // Northeast (45 degrees)

        let firebat_entity = spawn_unit(&mut world.commands(), UnitType::Firebat, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target1_id, TeamId::new(1), FixedPos::new(12, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target2_id, TeamId::new(1), FixedPos::new(11, 11));
        world.flush();

        // Set Firebat velocity to east
        {
            let mut query = world.query::<&mut FixedVel>();
            let mut vel = query.get_mut(&mut world, firebat_entity).unwrap();
            vel.dx = Vel::from_num(1);
            vel.dy = Vel::from_num(0);
        }

        // Get initial healths
        let initial1 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap().1.current
        };
        let initial2 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify both targets took damage
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health1) = query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap();
        let (_, health2) = query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap();

        assert!(health1.current < initial1, "Target in cone should take damage");
        assert!(health2.current < initial2, "Target at 45-degree angle should take damage");
    }

    #[test]
    fn test_firebat_cone_misses_behind() {
        let mut world = create_test_world();

        // Spawn Firebat facing east, enemy behind (west)
        let attacker_id = UnitId::new(0, 0);
        let target_behind_id = UnitId::new(1, 0);

        let firebat_entity = spawn_unit(&mut world.commands(), UnitType::Firebat, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_behind_id, TeamId::new(1), FixedPos::new(8, 10));
        world.flush();

        // Set Firebat velocity to east
        {
            let mut query = world.query::<&mut FixedVel>();
            let mut vel = query.get_mut(&mut world, firebat_entity).unwrap();
            vel.dx = Vel::from_num(1);
            vel.dy = Vel::from_num(0);
        }

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_behind_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify enemy behind took NO damage
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_behind_id).unwrap();
        assert_eq!(health.current, initial_health, "Enemy behind Firebat should not take damage");
    }

    #[test]
    fn test_firebat_cone_multi_target() {
        let mut world = create_test_world();

        // Spawn Firebat facing east with 3 enemies in cone
        let attacker_id = UnitId::new(0, 0);
        let target1_id = UnitId::new(1, 0);
        let target2_id = UnitId::new(1, 1);
        let target3_id = UnitId::new(1, 2);

        let firebat_entity = spawn_unit(&mut world.commands(), UnitType::Firebat, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target1_id, TeamId::new(1), FixedPos::new(11, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target2_id, TeamId::new(1), FixedPos::new(11, 11));
        spawn_unit(&mut world.commands(), UnitType::Marine, target3_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Set Firebat velocity to east
        {
            let mut query = world.query::<&mut FixedVel>();
            let mut vel = query.get_mut(&mut world, firebat_entity).unwrap();
            vel.dx = Vel::from_num(1);
            vel.dy = Vel::from_num(0);
        }

        // Get initial healths
        let initial1 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap().1.current
        };
        let initial2 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap().1.current
        };
        let initial3 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target3_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify all three targets took damage
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health1) = query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap();
        let (_, health2) = query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap();
        let (_, health3) = query.iter(&world).find(|(u, _)| u.id == target3_id).unwrap();

        assert!(health1.current < initial1, "Target 1 should take damage");
        assert!(health2.current < initial2, "Target 2 should take damage");
        assert!(health3.current < initial3, "Target 3 should take damage");
    }

    #[test]
    fn test_firebat_stationary_defaults_east() {
        let mut world = create_test_world();

        // Spawn stationary Firebat (zero velocity) and enemy to the east
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Firebat, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Velocity is already zero from spawn_unit

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify enemy to the east took damage (stationary defaults to east facing)
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert!(health.current < initial_health, "Stationary Firebat should attack east by default");
    }

    #[test]
    fn test_sniper_cannot_attack_before_setup() {
        use crate::components::abilities::SniperSetup;
        let mut world = create_test_world();

        // Spawn Sniper and target
        let sniper_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let sniper_entity = spawn_unit(&mut world.commands(), UnitType::Sniper, sniper_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Verify Sniper has SniperSetup component with is_setup=false
        {
            let setup = world.get::<SniperSetup>(sniper_entity).unwrap();
            assert_eq!(setup.is_setup, false, "Sniper should not be setup initially");
        }

        // Get target initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify target took NO damage (Sniper not setup)
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert_eq!(health.current, initial_health, "Target should not take damage from un-setup Sniper");
    }

    #[test]
    fn test_sniper_attacks_when_setup() {
        use crate::components::abilities::SniperSetup;
        let mut world = create_test_world();

        // Spawn Sniper and target
        let sniper_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let sniper_entity = spawn_unit(&mut world.commands(), UnitType::Sniper, sniper_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Set Sniper to setup state
        {
            let mut setup = world.get_mut::<SniperSetup>(sniper_entity).unwrap();
            setup.is_setup = true;
        }

        // Get target initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify target took damage
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert!(health.current < initial_health, "Setup Sniper should deal damage");
    }

    #[test]
    fn test_sniper_headshot_bonus() {
        use crate::components::abilities::SniperSetup;
        let mut world = create_test_world();

        // Spawn Sniper and target
        let sniper_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let sniper_entity = spawn_unit(&mut world.commands(), UnitType::Sniper, sniper_id, TeamId::new(0), FixedPos::new(10, 10));
        let target_entity = spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Set Sniper to setup state
        {
            let mut setup = world.get_mut::<SniperSetup>(sniper_entity).unwrap();
            setup.is_setup = true;
        }

        // Set target HP to below 50% (Marine has 50 HP, set to 20)
        {
            let mut health = world.get_mut::<Health>(target_entity).unwrap();
            health.current = Hp::from_num(20);
        }

        let initial_health = Hp::from_num(20);

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Calculate expected damage: Sniper (Piercing, 50 dmg) vs Marine (Light, armor 0)
        // Damage: 50 * 1.0 (Piercing vs Light) - 0 (armor) + 25 (headshot) = 50 + 25 = 75
        let base_damage = UnitType::Sniper.stats().attack_damage;
        let type_modified = base_damage * Dmg::from_num(1); // 1.0x from damage_multiplier
        let armor_reduced = apply_armor_reduction(type_modified, 0);
        let headshot_bonus = Dmg::from_num(25);
        let expected_damage = armor_reduced + headshot_bonus;

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert_eq!(health.current, initial_health - expected_damage, "Sniper should deal headshot bonus damage to target below 50% HP");
    }

    #[test]
    fn test_sniper_no_headshot_above_50pct() {
        use crate::components::abilities::SniperSetup;
        let mut world = create_test_world();

        // Spawn Sniper and target
        let sniper_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let sniper_entity = spawn_unit(&mut world.commands(), UnitType::Sniper, sniper_id, TeamId::new(0), FixedPos::new(10, 10));
        let target_entity = spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Set Sniper to setup state
        {
            let mut setup = world.get_mut::<SniperSetup>(sniper_entity).unwrap();
            setup.is_setup = true;
        }

        // Keep target HP above 50% (Marine has 50 HP, leave at max)
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Calculate expected damage: Sniper (Piercing, 50 dmg) vs Marine (Light, armor 0)
        // Damage: 50 * 1.0 (Piercing vs Light) - 0 (armor) = 50 (no headshot bonus)
        let base_damage = UnitType::Sniper.stats().attack_damage;
        let type_modified = base_damage * Dmg::from_num(1); // 1.0x
        let expected_damage = apply_armor_reduction(type_modified, 0);

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert_eq!(health.current, initial_health - expected_damage, "Sniper should NOT deal headshot bonus to target above 50% HP");
    }

    #[test]
    fn test_marauder_applies_slow() {
        use crate::components::abilities::Slowed;
        let mut world = create_test_world();

        // Spawn Marauder and target
        let marauder_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marauder, marauder_id, TeamId::new(0), FixedPos::new(10, 10));
        let target_entity = spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Verify target does not have Slowed component initially
        assert!(world.get::<Slowed>(target_entity).is_none(), "Target should not be slowed initially");

        // Run combat system
        world.run_system_once(combat_system).unwrap();
        world.flush();

        // Verify target has Slowed component
        let slowed = world.get::<Slowed>(target_entity).expect("Target should have Slowed component after Marauder hit");
        assert_eq!(slowed.duration_remaining, 15, "Slow duration should be 15 ticks");
        assert_eq!(slowed.speed_reduction_pct, 30, "Slow percent should be 30%");
    }

    #[test]
    fn test_marauder_slow_refreshes() {
        use crate::components::abilities::Slowed;
        let mut world = create_test_world();

        // Spawn Marauder and target
        let marauder_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marauder, marauder_id, TeamId::new(0), FixedPos::new(10, 10));
        let target_entity = spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Add existing Slowed component with low duration
        world.entity_mut(target_entity).insert(Slowed {
            duration_remaining: 3,
            speed_reduction_pct: 30,
        });

        // Run combat system (Marauder attacks and refreshes slow)
        world.run_system_once(combat_system).unwrap();
        world.flush();

        // Verify slow duration refreshed to 15
        let slowed = world.get::<Slowed>(target_entity).expect("Target should have Slowed component");
        assert_eq!(slowed.duration_remaining, 15, "Slow duration should refresh to 15 ticks");
    }

    #[test]
    fn test_weapon_upgrade_increases_damage() {
        let mut world = create_test_world();

        // Set weapon_level[0] = 1
        {
            let mut team_upgrades = world.resource_mut::<crate::resources::upgrades::TeamUpgrades>();
            team_upgrades.weapon_level[0] = 1;
        }

        // Spawn Tank attacker (team 0) and target (team 1)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Get initial target health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Tank (Explosive, 25 dmg + 1 weapon upgrade = 26) vs Tank (Armored, armor 1)
        // Damage: 26 * 1.0 (Explosive vs Armored) - 1 (armor) = 25
        let base_damage = UnitType::Tank.stats().attack_damage;
        let weapon_bonus = Dmg::from_num(1);
        let effective_base = base_damage + weapon_bonus;
        let type_modified = effective_base * Dmg::from_num(1); // Explosive vs Armored = 1.0x
        let expected_damage = apply_armor_reduction(type_modified, 1);

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert_eq!(health.current, initial_health - expected_damage, "Weapon upgrade should add +1 damage");
    }

    #[test]
    fn test_armor_upgrade_reduces_damage() {
        let mut world = create_test_world();

        // Set armor_level[1] = 2
        {
            let mut team_upgrades = world.resource_mut::<crate::resources::upgrades::TeamUpgrades>();
            team_upgrades.armor_level[1] = 2;
        }

        // Spawn Tank attacker (team 0) and target (team 1)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Get initial target health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Tank (Explosive, 25 dmg) vs Tank (Armored, armor 1 + 2 armor upgrade = 3)
        // Damage: 25 * 1.0 (Explosive vs Armored) - 3 (armor) = 22
        let base_damage = UnitType::Tank.stats().attack_damage;
        let type_modified = base_damage * Dmg::from_num(1); // Explosive vs Armored = 1.0x
        let expected_damage = apply_armor_reduction(type_modified, 1 + 2); // base armor + upgrade

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert_eq!(health.current, initial_health - expected_damage, "Armor upgrade should add +2 armor");
    }

    #[test]
    fn test_weapon_armor_combined() {
        let mut world = create_test_world();

        // Set weapon_level[0] = 3 and armor_level[1] = 2
        {
            let mut team_upgrades = world.resource_mut::<crate::resources::upgrades::TeamUpgrades>();
            team_upgrades.weapon_level[0] = 3;
            team_upgrades.armor_level[1] = 2;
        }

        // Spawn Tank attacker (team 0) and target (team 1)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Tank, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Get initial target health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Tank (Explosive, 25 dmg + 3 weapon = 28) vs Tank (Armored, armor 1 + 2 armor = 3)
        // Damage: 28 * 1.0 - 3 = 25
        let base_damage = UnitType::Tank.stats().attack_damage;
        let weapon_bonus = Dmg::from_num(3);
        let effective_base = base_damage + weapon_bonus;
        let type_modified = effective_base * Dmg::from_num(1); // Explosive vs Armored = 1.0x
        let expected_damage = apply_armor_reduction(type_modified, 1 + 2);

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert_eq!(health.current, initial_health - expected_damage, "Both upgrades should apply");
    }

    #[test]
    fn test_upgrades_apply_to_all_units() {
        let mut world = create_test_world();

        // Set weapon_level[0] = 1
        {
            let mut team_upgrades = world.resource_mut::<crate::resources::upgrades::TeamUpgrades>();
            team_upgrades.weapon_level[0] = 1;
        }

        // Spawn Marine and Tank attackers (team 0) and two targets (team 1)
        let marine_id = UnitId::new(0, 0);
        let tank_id = UnitId::new(0, 1);
        let target1_id = UnitId::new(1, 0);
        let target2_id = UnitId::new(1, 1);

        spawn_unit(&mut world.commands(), UnitType::Marine, marine_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, tank_id, TeamId::new(0), FixedPos::new(10, 12));
        spawn_unit(&mut world.commands(), UnitType::Marine, target1_id, TeamId::new(1), FixedPos::new(11, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target2_id, TeamId::new(1), FixedPos::new(11, 12));
        world.flush();

        // Get initial target healths
        let initial_health1 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap().1.current
        };
        let initial_health2 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Both Marine and Tank should benefit from weapon upgrade
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health1) = query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap();
        let (_, health2) = query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap();

        assert!(health1.current < initial_health1, "Marine attack should benefit from weapon upgrade");
        assert!(health2.current < initial_health2, "Tank attack should benefit from weapon upgrade");
    }

    #[test]
    fn test_firebat_cone_with_upgrades() {
        let mut world = create_test_world();

        // Set weapon_level[0] = 2 and armor_level[1] = 1
        {
            let mut team_upgrades = world.resource_mut::<crate::resources::upgrades::TeamUpgrades>();
            team_upgrades.weapon_level[0] = 2;
            team_upgrades.armor_level[1] = 1;
        }

        // Spawn Firebat facing east with two enemies in cone
        let attacker_id = UnitId::new(0, 0);
        let target1_id = UnitId::new(1, 0);
        let target2_id = UnitId::new(1, 1);

        let firebat_entity = spawn_unit(&mut world.commands(), UnitType::Firebat, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target1_id, TeamId::new(1), FixedPos::new(12, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target2_id, TeamId::new(1), FixedPos::new(11, 11));
        world.flush();

        // Set Firebat velocity to east
        {
            let mut query = world.query::<&mut FixedVel>();
            let mut vel = query.get_mut(&mut world, firebat_entity).unwrap();
            vel.dx = Vel::from_num(1);
            vel.dy = Vel::from_num(0);
        }

        // Get initial healths
        let initial1 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap().1.current
        };
        let initial2 = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify both targets took damage with weapon/armor upgrades applied
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health1) = query.iter(&world).find(|(u, _)| u.id == target1_id).unwrap();
        let (_, health2) = query.iter(&world).find(|(u, _)| u.id == target2_id).unwrap();

        // Verify both took damage from Firebat cone attack
        assert!(health1.current < initial1, "Firebat cone attack should benefit from weapon upgrade");
        assert!(health2.current < initial2, "Firebat cone attack should benefit from weapon upgrade");

        // Calculate actual and expected damage
        let damage1 = initial1 - health1.current;
        let damage2 = initial2 - health2.current;

        // Both targets should take same damage (same type, cone hits all equally)
        assert_eq!(damage1, damage2, "Both cone targets should take equal damage");

        // Damage should be greater than base (due to weapon upgrade)
        // Base: 15 (Firebat Fire damage), with +2 weapon upgrade and -1 armor (Marine base 0 + upgrade 1)
        let base_no_upgrades = UnitType::Firebat.stats().attack_damage;
        assert!(damage1 > base_no_upgrades, "Weapon upgrade should increase cone damage");
    }

    #[test]
    fn test_stim_pack_reduces_attack_cooldown() {
        use crate::components::abilities::StimPack;

        let mut world = create_test_world();

        // Spawn Marine with StimPack active
        let marine_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let marine = spawn_unit(&mut world.commands(), UnitType::Marine, marine_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Activate StimPack
        if let Some(mut stim) = world.get_mut::<StimPack>(marine) {
            stim.is_active = true;
            stim.duration_remaining = 100;
        }

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Check cooldown - Marine base cooldown is 11, StimPack reduces by 50% (11 * 50 / 100 = 5)
        let mut query = world.query::<(&Unit, &AttackState)>();
        let (_, attack_state) = query.iter(&world).find(|(u, _)| u.id == marine_id).unwrap();
        assert_eq!(attack_state.cooldown_remaining, 5, "StimPack should reduce cooldown by 50%");
    }

    #[test]
    fn test_siege_mode_doubles_damage() {
        use crate::components::abilities::SiegeMode;

        let mut world = create_test_world();

        // Spawn Tank in siege mode
        let tank_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let tank = spawn_unit(&mut world.commands(), UnitType::Tank, tank_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Activate Siege Mode
        if let Some(mut siege) = world.get_mut::<SiegeMode>(tank) {
            siege.is_active = true;
            siege.is_transforming = false;
        }

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify doubled damage
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        // Base Tank damage: 25, Siege Mode: 50, vs Armored (1.0x), armor 1 = 49 damage
        let expected_damage = Dmg::from_num(49);
        assert_eq!(initial_health - health.current, expected_damage, "Siege Mode should double damage");
    }

    #[test]
    fn test_siege_mode_increases_range() {
        use crate::components::abilities::SiegeMode;

        let mut world = create_test_world();

        // Spawn Tank in siege mode and target at range 6 (beyond normal range 4, within siege range 8)
        let tank_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let tank = spawn_unit(&mut world.commands(), UnitType::Tank, tank_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(16, 10));
        world.flush();

        // Activate Siege Mode
        if let Some(mut siege) = world.get_mut::<SiegeMode>(tank) {
            siege.is_active = true;
            siege.is_transforming = false;
        }

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify damage was dealt (only possible with extended range)
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        assert!(health.current < initial_health, "Siege Mode should allow Tank to hit targets at range 6");
    }

    #[test]
    fn test_siege_mode_transforming_cannot_attack() {
        use crate::components::abilities::SiegeMode;

        let mut world = create_test_world();

        // Spawn Tank mid-transformation
        let tank_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let tank = spawn_unit(&mut world.commands(), UnitType::Tank, tank_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(12, 10));
        world.flush();

        // Set transforming
        if let Some(mut siege) = world.get_mut::<SiegeMode>(tank) {
            siege.is_transforming = true;
            siege.transform_ticks_remaining = 5;
        }

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Run combat system
        world.run_system_once(combat_system).unwrap();

        // Verify NO damage dealt
        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();

        assert_eq!(health.current, initial_health, "Tank cannot attack during transformation");
    }

    #[test]
    fn test_cloak_breaks_on_attack() {
        use crate::components::abilities::{Cloak, Cloaked};

        let mut world = create_test_world();

        // Spawn Scout with active Cloak
        let scout_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let scout = spawn_unit(&mut world.commands(), UnitType::Scout, scout_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Activate Cloak and add Cloaked marker
        if let Some(mut cloak) = world.get_mut::<Cloak>(scout) {
            cloak.is_active = true;
            cloak.duration_remaining = 50;
        }
        world.entity_mut(scout).insert(Cloaked);

        // Verify Cloaked marker exists
        assert!(world.get::<Cloaked>(scout).is_some(), "Scout should have Cloaked marker");

        // Run combat system
        world.run_system_once(combat_system).unwrap();
        world.flush();

        // Verify Cloak broken
        assert!(world.get::<Cloaked>(scout).is_none(), "Cloaked marker should be removed on attack");

        let cloak = world.get::<Cloak>(scout).unwrap();
        assert_eq!(cloak.is_active, false, "Cloak should be deactivated on attack");
    }

    // ===== ELEVATION-BASED COMBAT TESTS =====

    #[test]
    fn test_high_ground_range_bonus() {
        let mut world = create_test_world();

        // Spawn attacker on high ground (elevation 1) and target on low ground (elevation 0)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(16, 10));
        world.flush();

        // Set elevation: attacker on high ground (1), target on low ground (0)
        {
            let mut map = world.resource_mut::<GameMap>();
            map.set_elevation(10, 10, 1);
            map.set_elevation(16, 10, 0);
        }

        // Get initial target health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Marine range is 5, distance is 6, but with +1 high ground bonus = range 6 → should hit
        world.run_system_once(combat_system).unwrap();

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert!(health.current < initial_health, "High ground attacker should hit target at extended range");
    }

    #[test]
    fn test_no_range_bonus_same_elevation() {
        let mut world = create_test_world();

        // Spawn attacker and target both on low ground (elevation 0)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(16, 10));
        world.flush();

        // Both at elevation 0 (default)
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Marine range is 5, distance is 6, no elevation bonus → should NOT hit
        world.run_system_once(combat_system).unwrap();

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert_eq!(health.current, initial_health, "Same elevation should have no range bonus");
    }

    #[test]
    fn test_low_ground_miss_chance() {
        let mut world = create_test_world();

        // Spawn attacker on low ground (elevation 0) and target on high ground (elevation 1)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Set elevation: attacker on low ground (0), target on high ground (1)
        {
            let mut map = world.resource_mut::<GameMap>();
            map.set_elevation(10, 10, 0);
            map.set_elevation(11, 10, 1);
        }

        // Run many ticks and verify some attacks miss (30% chance)
        let mut miss_count = 0;
        let mut hit_count = 0;

        for _ in 0..100 {
            let health_before = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            // Check event log for AttackMissed before clearing
            let event_log = world.resource::<EventLog>();
            let had_miss_event = event_log.all_events().iter().any(|te| matches!(&te.event, GameEvent::AttackMissed { attacker_id: aid, .. } if aid == &attacker_id));

            world.run_system_once(combat_system).unwrap();

            let health_after = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            if health_after == health_before {
                miss_count += 1;
            } else {
                hit_count += 1;
            }

            // Reset cooldown for next attack
            {
                let mut query = world.query::<(&Unit, &mut AttackState)>();
                for (unit, mut attack_state) in query.iter_mut(&mut world) {
                    if unit.id == attacker_id {
                        attack_state.cooldown_remaining = 0;
                    }
                }
            }

            // Clear event log
            world.resource_mut::<EventLog>().clear();
        }

        // With 30% miss chance over 100 attacks, expect ~30 misses (allow 15-45 range for RNG variance)
        assert!(miss_count > 15, "Should have some misses (expected ~30, got {})", miss_count);
        assert!(miss_count < 45, "Should have ~30% miss rate, not {} out of 100", miss_count);
        assert!(hit_count > 55, "Should have some hits (expected ~70, got {})", hit_count);
    }

    #[test]
    fn test_high_ground_no_miss() {
        let mut world = create_test_world();

        // Spawn attacker on high ground (elevation 1) and target on low ground (elevation 0)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Set elevation: attacker on high ground (1), target on low ground (0)
        {
            let mut map = world.resource_mut::<GameMap>();
            map.set_elevation(10, 10, 1);
            map.set_elevation(11, 10, 0);
        }

        // Run many attacks, verify ZERO misses
        let mut hit_count = 0;

        for _ in 0..50 {
            let health_before = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            world.run_system_once(combat_system).unwrap();

            let health_after = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            if health_after < health_before {
                hit_count += 1;
            }

            // Reset cooldown
            {
                let mut query = world.query::<(&Unit, &mut AttackState)>();
                for (unit, mut attack_state) in query.iter_mut(&mut world) {
                    if unit.id == attacker_id {
                        attack_state.cooldown_remaining = 0;
                    }
                }
            }
        }

        assert_eq!(hit_count, 50, "High ground attacker should never miss");
    }

    #[test]
    fn test_same_elevation_no_miss() {
        let mut world = create_test_world();

        // Spawn attacker and target both on same elevation
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Both at elevation 0 (default)

        // Run many attacks, verify ZERO misses
        let mut hit_count = 0;

        for _ in 0..50 {
            let health_before = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            world.run_system_once(combat_system).unwrap();

            let health_after = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            if health_after < health_before {
                hit_count += 1;
            }

            // Reset cooldown
            {
                let mut query = world.query::<(&Unit, &mut AttackState)>();
                for (unit, mut attack_state) in query.iter_mut(&mut world) {
                    if unit.id == attacker_id {
                        attack_state.cooldown_remaining = 0;
                    }
                }
            }
        }

        assert_eq!(hit_count, 50, "Same elevation should never miss");
    }

    #[test]
    fn test_miss_emits_event() {
        let mut world = create_test_world();

        // Spawn attacker on low ground (elevation 0) and target on high ground (elevation 1)
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Set elevation for miss chance
        {
            let mut map = world.resource_mut::<GameMap>();
            map.set_elevation(10, 10, 0);
            map.set_elevation(11, 10, 1);
        }

        // Run attacks until we get at least one miss event
        let mut found_miss_event = false;

        for _ in 0..100 {
            world.resource_mut::<EventLog>().clear();
            world.run_system_once(combat_system).unwrap();

            let event_log = world.resource::<EventLog>();
            if event_log.all_events().iter().any(|te| matches!(&te.event, GameEvent::AttackMissed { attacker_id: aid, target_id: tid } if aid == &attacker_id && tid == &target_id)) {
                found_miss_event = true;
                break;
            }

            // Reset cooldown
            {
                let mut query = world.query::<(&Unit, &mut AttackState)>();
                for (unit, mut attack_state) in query.iter_mut(&mut world) {
                    if unit.id == attacker_id {
                        attack_state.cooldown_remaining = 0;
                    }
                }
            }
        }

        assert!(found_miss_event, "AttackMissed event should be emitted when attack misses");
    }

    #[test]
    fn test_miss_still_sets_cooldown() {
        let mut world = create_test_world();

        // Spawn attacker on low ground and target on high ground
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        spawn_unit(&mut world.commands(), UnitType::Marine, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(11, 10));
        world.flush();

        // Set elevation for miss chance
        {
            let mut map = world.resource_mut::<GameMap>();
            map.set_elevation(10, 10, 0);
            map.set_elevation(11, 10, 1);
        }

        // Run attacks until we get a miss
        for _ in 0..100 {
            let health_before = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            world.run_system_once(combat_system).unwrap();

            let health_after = {
                let mut query = world.query::<(&Unit, &Health)>();
                query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
            };

            // If health didn't change, it was a miss
            if health_after == health_before {
                // Check that cooldown was still set
                let cooldown = {
                    let mut query = world.query::<(&Unit, &AttackState)>();
                    query.iter(&world).find(|(u, _)| u.id == attacker_id).unwrap().1.cooldown_remaining
                };

                let expected_cooldown = UnitType::Marine.stats().attack_cooldown;
                assert_eq!(cooldown, expected_cooldown, "Cooldown should be set even on miss");
                return; // Test passed
            }

            // Reset cooldown for next attempt
            {
                let mut query = world.query::<(&Unit, &mut AttackState)>();
                for (unit, mut attack_state) in query.iter_mut(&mut world) {
                    if unit.id == attacker_id {
                        attack_state.cooldown_remaining = 0;
                    }
                }
            }
        }

        panic!("Should have gotten at least one miss in 100 attempts");
    }

    #[test]
    fn test_firebat_cone_elevation_bonus() {
        let mut world = create_test_world();

        // Spawn Firebat on high ground (elevation 1) facing east
        let attacker_id = UnitId::new(0, 0);
        let target_id = UnitId::new(1, 0);

        let firebat = spawn_unit(&mut world.commands(), UnitType::Firebat, attacker_id, TeamId::new(0), FixedPos::new(10, 10));
        spawn_unit(&mut world.commands(), UnitType::Marine, target_id, TeamId::new(1), FixedPos::new(13, 10));
        world.flush();

        // Set Firebat on high ground
        {
            let mut map = world.resource_mut::<GameMap>();
            map.set_elevation(10, 10, 1);
            map.set_elevation(13, 10, 0);
        }

        // Set Firebat velocity to east
        {
            let mut query = world.query::<&mut FixedVel>();
            let mut vel = query.get_mut(&mut world, firebat).unwrap();
            vel.dx = Vel::from_num(1);
            vel.dy = Vel::from_num(0);
        }

        // Get initial health
        let initial_health = {
            let mut query = world.query::<(&Unit, &Health)>();
            query.iter(&world).find(|(u, _)| u.id == target_id).unwrap().1.current
        };

        // Firebat range is 2, target at distance 3, but with +1 high ground bonus = range 3 → should hit
        world.run_system_once(combat_system).unwrap();

        let mut query = world.query::<(&Unit, &Health)>();
        let (_, health) = query.iter(&world).find(|(u, _)| u.id == target_id).unwrap();
        assert!(health.current < initial_health, "Firebat on high ground should hit target at extended cone range");
    }
}

