use bevy_ecs::prelude::*;
use std::collections::HashMap;
use crate::components::objective::{ResourceNode, Channeling};
use crate::components::unit::{Alive, AttackState, Health, MovementTarget, Unit, UnitType};
use crate::components::economy::HarvestState;
use crate::components::building::{Building, ConstructionState, ProductionQueue};
use crate::math::position::{FixedPos, FixedVel};
use crate::resources::events::EventLog;
use crate::resources::visibility::TeamVisibility;
use crate::server::protocol::{EventSnapshot, ResourceNodeSnapshot, ServerMessage, UnitSnapshot, BuildingSnapshot, ProductionQueueSnapshot};
use crate::systems::resources::TeamEnergy;
use crate::types::event::{GameEvent, LodLevel};
use serde_json::json;

/// Builds a fog-of-war filtered observation for a specific team
/// Special case: team=255 means "full view" (show everything, no fog-of-war)
pub fn build_observation(world: &mut World, team: u8, tick: u64) -> ServerMessage {
    let full_view = team == 255;
    let team_idx = if full_view { 0 } else { team as usize };

    // Clone the visibility grid for this team to avoid holding immutable borrow
    // For full view, we still need a grid but won't use it for filtering
    let team_grid = {
        let visibility = world.get_resource::<TeamVisibility>()
            .expect("TeamVisibility resource should exist");
        visibility.grids[team_idx].clone()
    };

    let visibility_grid = if full_view {
        vec![]
    } else {
        team_grid.as_u8_vec()
    };

    // Collect worker activity strings into a HashMap BEFORE the main unit query
    // We derive the activity string here to avoid needing Clone on HarvestState
    let mut worker_activities: HashMap<crate::types::ids::UnitId, &'static str> = HashMap::new();
    {
        let mut worker_query = world.query::<(&Unit, &HarvestState)>();
        for (unit, harvest_state) in worker_query.iter(world) {
            let activity = match harvest_state {
                HarvestState::Idle => "idle",
                HarvestState::MoveToResource { .. } => "harvesting",
                HarvestState::Harvesting { .. } => "harvesting",
                HarvestState::MoveToTownHall { .. } => "harvesting",
                HarvestState::Depositing { .. } => "harvesting",
                HarvestState::Building { .. } => "constructing",
            };
            worker_activities.insert(unit.id, activity);
        }
    }

    // Query all units - own team always visible, enemy only if fog-visible
    // For full_view (team=255), include ALL units regardless of team or visibility
    let mut units = Vec::new();
    let mut query = world.query::<(
        &Unit, &FixedPos, &FixedVel, &Health, Option<&Alive>,
        Option<&MovementTarget>, Option<&AttackState>,
    )>();

    for (unit, pos, vel, health, alive, movement_target, attack_state) in query.iter(world) {
        // Full view: include everything
        // Own team: always include all units
        // Enemy team: only include if fog-visible
        if full_view || unit.team.0 == team || team_grid.is_unit_visible(pos) {
            // Convert FixedPos to grid coords (u16)
            let x = pos.x.to_num::<i32>().max(0) as u16;
            let y = pos.y.to_num::<i32>().max(0) as u16;

            // Convert Health to i32
            let hp = health.current.to_num::<i32>();
            let max_hp = health.max.to_num::<i32>();

            // Alive status: Some(&Alive) = true, None = false
            let is_alive = alive.is_some();

            // Zero out velocity for dead units to prevent stale data
            let (vx, vy) = if is_alive {
                (vel.dx.to_num::<f32>(), vel.dy.to_num::<f32>())
            } else {
                (0.0, 0.0)
            };

            let unit_type_str = match unit.unit_type {
                UnitType::Worker => "worker",
                UnitType::Marine => "marine",
                UnitType::Marauder => "marauder",
                UnitType::Tank => "tank",
                UnitType::Firebat => "firebat",
                UnitType::Scout => "scout",
                UnitType::Disruptor => "disruptor",
                UnitType::Sniper => "sniper",
            };

            // Derive activity and activity_target (SENR-01/02)
            let (activity, activity_target) = if !is_alive {
                ("dead".to_string(), None)
            } else if unit.unit_type == UnitType::Worker {
                // Check worker activity from pre-collected map
                let worker_activity = worker_activities.get(&unit.id).copied().unwrap_or("idle");
                (worker_activity.to_string(), None)
            } else if let Some(atk) = attack_state {
                if atk.cooldown_remaining > 0 {
                    ("attacking".to_string(), None)
                } else if let Some(mt) = movement_target {
                    let target_pos = mt.path.last().map(|p| json!({"x": p.0, "y": p.1}));
                    ("moving".to_string(), target_pos)
                } else {
                    ("idle".to_string(), None)
                }
            } else if let Some(mt) = movement_target {
                let target_pos = mt.path.last().map(|p| json!({"x": p.0, "y": p.1}));
                ("moving".to_string(), target_pos)
            } else {
                ("idle".to_string(), None)
            };

            units.push(UnitSnapshot {
                unit_id: unit.id,
                unit_type: unit_type_str.to_string(),
                x,
                y,
                hp,
                max_hp,
                alive: is_alive,
                activity,
                activity_target,
                vx,
                vy,
            });
        }
    }

    // Query resource nodes - always visible (not fog-gated)
    // First, collect resource node entities and their data
    let mut resource_nodes = Vec::new();
    let mut rn_data: Vec<(Entity, u8, u16, u16, bool, u64)> = Vec::new();
    {
        let mut rn_query = world.query::<(Entity, &ResourceNode, &FixedPos)>();
        for (entity, rn, pos) in rn_query.iter(world) {
            // Convert FixedPos to grid coords
            let x = pos.x.to_num::<i32>().max(0) as u16;
            let y = pos.y.to_num::<i32>().max(0) as u16;

            rn_data.push((entity, rn.id.0, x, y, rn.available, rn.respawn_timer as u64));
        }
    }

    // Now query channeling for each resource node entity
    for (entity, id, x, y, active, respawn_ticks_remaining) in rn_data {
        let channeling_team = {
            let mut channeling_query = world.query::<(&Channeling, &Unit)>();
            channeling_query.iter(world)
                .find(|(ch, _)| ch.node_entity == entity)
                .map(|(_, unit)| unit.team.0)
        };

        resource_nodes.push(ResourceNodeSnapshot {
            id,
            x,
            y,
            active,
            respawn_ticks_remaining,
            channeling_team,
        });
    }

    // Compute building_counts: completed buildings per team
    let building_counts = {
        let mut counts = [0u32; 2];
        let mut bc_query = world.query::<(&Building, Option<&ConstructionState>)>();
        for (building, construction) in bc_query.iter(world) {
            if construction.is_none() {
                counts[building.team.0 as usize] += 1;
            }
        }
        counts
    };

    // Read TeamEnergy for this team's energy
    // For full view (team=255), energy should be 0 (not team-specific)
    let team_energy = world.get_resource::<TeamEnergy>()
        .expect("TeamEnergy resource should exist");
    let energy = if full_view {
        0
    } else {
        team_energy.energy[team_idx].to_num::<i32>() as u32
    };

    // Read EventLog at LOD1 level and filter by team visibility
    let event_log = world.get_resource::<EventLog>()
        .expect("EventLog resource should exist");
    let lod1_events = event_log.events_at_lod(LodLevel::Lod1);

    let mut events = Vec::new();
    for timestamped_event in lod1_events {
        // Filter events by visibility:
        // - LOD2 events (match-level): always include
        // - Own team events: always include
        // - Enemy events: only if position is fog-visible
        let should_include = match &timestamped_event.event {
            // LOD2 events - always visible
            GameEvent::MatchStarted { .. }
            | GameEvent::MatchEnded { .. } => true,

            // LOD1 events - check visibility
            GameEvent::UnitDied { unit_id, .. } => {
                // Include if own team or if we can currently see that position
                // Note: This is simplified - in a real implementation, we'd need
                // to track the position where the death occurred
                unit_id.team == team
            }
            GameEvent::UnitRespawned { unit_id, pos, .. } => {
                // Include if own team or position is visible
                unit_id.team == team || team_grid.is_visible(pos.0 as usize, pos.1 as usize)
            }
            GameEvent::UnitUnderAttack { unit_id, .. } => {
                // Own team always sees attacks on their units
                unit_id.team == team
            }
            GameEvent::BuildingUnderAttack { pos, .. } => {
                // Include if position is visible or full view
                full_view || team_grid.is_visible(pos.0 as usize, pos.1 as usize)
            }
            GameEvent::BuildingComplete { team: event_team, .. }
            | GameEvent::BuildingDestroyed { team: event_team, .. }
            | GameEvent::UpgradeComplete { team: event_team, .. } => {
                full_view || *event_team == team
            }
            GameEvent::UnitProduced { team: event_team, position, .. } => {
                full_view || *event_team == team || team_grid.is_visible(position.0 as usize, position.1 as usize)
            }
            GameEvent::MineralPatchDepleted { position } => {
                full_view || team_grid.is_visible(position.0 as usize, position.1 as usize)
            }
            GameEvent::WorkerReassigned { unit_id, .. } => {
                unit_id.team == team
            }
            GameEvent::TargetLost { unit_id, .. } => {
                // Own team sees when their units lose targets
                unit_id.team == team
            }

            // LOD0 events shouldn't be in LOD1 filtered list, but handle gracefully
            _ => false,
        };

        if should_include {
            // Convert event to EventSnapshot
            let event_type = match &timestamped_event.event {
                GameEvent::MatchStarted { .. } => "match_started",
                GameEvent::MatchEnded { .. } => "match_ended",
                GameEvent::UnitDied { .. } => "unit_died",
                GameEvent::UnitRespawned { .. } => "unit_respawned",
                GameEvent::UnitUnderAttack { .. } => "unit_under_attack",
                GameEvent::BuildingUnderAttack { .. } => "building_under_attack",
                GameEvent::BuildingComplete { .. } => "building_complete",
                GameEvent::BuildingDestroyed { .. } => "building_destroyed",
                GameEvent::UnitProduced { .. } => "unit_produced",
                GameEvent::UpgradeComplete { .. } => "upgrade_complete",
                GameEvent::MineralPatchDepleted { .. } => "mineral_patch_depleted",
                GameEvent::WorkerReassigned { .. } => "worker_reassigned",
                GameEvent::TargetLost { .. } => "target_lost",
                _ => "unknown",
            };

            // Serialize event data to JSON
            let data = serde_json::to_value(&timestamped_event.event)
                .unwrap_or(serde_json::Value::Null);

            events.push(EventSnapshot {
                tick: timestamped_event.tick,
                event_type: event_type.to_string(),
                data,
            });
        }
    }

    // Read TeamResources for minerals, gas, supply
    let (minerals, gas, supply_used, supply_cap) = {
        let team_resources = world.get_resource::<crate::resources::economy::TeamResources>()
            .expect("TeamResources should exist");
        if full_view {
            (0, 0, 0, 0)  // Not team-specific for full view
        } else {
            (
                team_resources.get_minerals(team),
                team_resources.get_gas(team),
                team_resources.supply_used[team as usize],
                team_resources.supply_cap[team as usize],
            )
        }
    };

    // Query buildings with fog filtering
    let mut buildings = Vec::new();
    {
        let mut building_query = world.query::<(&Building, &Health, Option<&ConstructionState>)>();
        for (building, health, construction) in building_query.iter(world) {
            let visible = full_view
                || building.team.0 == team
                || team_grid.is_visible(building.position.0, building.position.1);
            if visible {
                buildings.push(BuildingSnapshot {
                    building_id: building.id.0,
                    building_type: building.building_type.balance_key().to_string(),
                    x: building.position.0 as u16,
                    y: building.position.1 as u16,
                    hp: health.current.to_num::<i32>(),
                    max_hp: health.max.to_num::<i32>(),
                    team: building.team.0,
                    is_constructing: construction.is_some(),
                    construction_progress: construction.map(|c| c.progress as u8).unwrap_or(100),
                });
            }
        }
    }

    // Read TeamUpgrades for researched upgrades list
    let upgrades = if full_view {
        vec![]
    } else {
        let team_upgrades = world.get_resource::<crate::resources::upgrades::TeamUpgrades>()
            .expect("TeamUpgrades should exist");
        let mut list = Vec::new();
        if team_upgrades.weapon_level[team as usize] >= 1 { list.push("WeaponLv1".to_string()); }
        if team_upgrades.weapon_level[team as usize] >= 2 { list.push("WeaponLv2".to_string()); }
        if team_upgrades.weapon_level[team as usize] >= 3 { list.push("WeaponLv3".to_string()); }
        if team_upgrades.armor_level[team as usize] >= 1 { list.push("ArmorLv1".to_string()); }
        if team_upgrades.armor_level[team as usize] >= 2 { list.push("ArmorLv2".to_string()); }
        if team_upgrades.armor_level[team as usize] >= 3 { list.push("ArmorLv3".to_string()); }
        if team_upgrades.unlocked_stim_pack[team as usize] { list.push("StimPack".to_string()); }
        if team_upgrades.unlocked_siege_mode[team as usize] { list.push("SiegeMode".to_string()); }
        if team_upgrades.unlocked_cloak[team as usize] { list.push("Cloak".to_string()); }
        list
    };

    // Query production queues (own buildings only)
    let production_queues = if full_view {
        vec![]
    } else {
        // Collect production queue data first to avoid borrow conflicts
        let mut pq_data: Vec<(u16, Vec<String>, Option<u32>)> = Vec::new();
        {
            let mut pq_query = world.query::<(&Building, &ProductionQueue)>();
            for (building, queue) in pq_query.iter(world) {
                if building.team.0 == team && !queue.queue.is_empty() {
                    pq_data.push((building.id.0, queue.queue.clone(), queue.current_timer));
                }
            }
        }

        let balance = world.get_resource::<crate::resources::balance::BalanceConfig>().unwrap();
        let mut queues = Vec::new();
        for (building_id, queue, current_timer) in pq_data {
            let current_progress = if let Some(timer) = current_timer {
                let unit_type_str = &queue[0];
                let build_time = if unit_type_str == "Worker" {
                    balance.worker.stats.build_time
                } else if let Some(config) = balance.units.get(unit_type_str.as_str()) {
                    config.stats.build_time
                } else {
                    50
                };
                if build_time > 0 {
                    ((build_time - timer) * 100 / build_time) as u8
                } else {
                    100
                }
            } else {
                0
            };
            queues.push(ProductionQueueSnapshot {
                building_id,
                queue,
                current_progress,
                ticks_remaining: current_timer,
            });
        }
        queues
    };

    // Compute can_afford list (SENR-05)
    let can_afford = if full_view {
        vec![]
    } else {
        let balance = world.get_resource::<crate::resources::balance::BalanceConfig>().unwrap();
        let team_resources = world.get_resource::<crate::resources::economy::TeamResources>().unwrap();
        let ca_minerals = team_resources.get_minerals(team);
        let ca_gas = team_resources.get_gas(team);
        let ca_supply_remaining = team_resources.supply_cap[team_idx]
            .saturating_sub(team_resources.supply_used[team_idx]);
        let mut affordable = Vec::new();

        // Check worker
        if ca_minerals >= balance.worker.cost.minerals as i32
            && ca_gas >= balance.worker.cost.gas as i32
            && ca_supply_remaining >= balance.worker.cost.supply
        {
            affordable.push("Worker".to_string());
        }

        // Check each unit type
        for (name, config) in &balance.units {
            if ca_minerals >= config.cost.minerals as i32
                && ca_gas >= config.cost.gas as i32
                && ca_supply_remaining >= config.cost.supply
            {
                affordable.push(name.clone());
            }
        }

        // Check each building type
        for (name, config) in &balance.buildings {
            if ca_minerals >= config.cost.minerals as i32
                && ca_gas >= config.cost.gas as i32
            {
                affordable.push(name.clone());
            }
        }

        // Check upgrades (weapon/armor levels, abilities)
        let team_upgrades = world.get_resource::<crate::resources::upgrades::TeamUpgrades>().unwrap();
        let weapon_level = team_upgrades.weapon_level[team_idx];
        if (weapon_level as usize) < balance.upgrades.weapon.len() {
            let next = &balance.upgrades.weapon[weapon_level as usize];
            if ca_minerals >= next.minerals as i32 && ca_gas >= next.gas as i32 {
                affordable.push(format!("WeaponLv{}", weapon_level + 1));
            }
        }
        let armor_level = team_upgrades.armor_level[team_idx];
        if (armor_level as usize) < balance.upgrades.armor.len() {
            let next = &balance.upgrades.armor[armor_level as usize];
            if ca_minerals >= next.minerals as i32 && ca_gas >= next.gas as i32 {
                affordable.push(format!("ArmorLv{}", armor_level + 1));
            }
        }
        for (name, config) in &balance.upgrades.abilities {
            let already_unlocked = match name.as_str() {
                "StimPack" => team_upgrades.unlocked_stim_pack[team_idx],
                "SiegeMode" => team_upgrades.unlocked_siege_mode[team_idx],
                "Cloak" => team_upgrades.unlocked_cloak[team_idx],
                _ => false,
            };
            if !already_unlocked
                && ca_minerals >= config.minerals as i32
                && ca_gas >= config.gas as i32
            {
                affordable.push(name.clone());
            }
        }

        affordable
    };

    ServerMessage::Observe {
        tick,
        units,
        resource_nodes,
        building_counts,
        energy,
        events,
        minerals,
        gas,
        supply_used,
        supply_cap,
        buildings,
        upgrades,
        production_queues,
        can_afford,
        visibility_grid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::unit::{spawn_unit};
    use crate::math::combat::Hp;
    use crate::resources::game_state::MatchState;
    use crate::types::ids::{TeamId, UnitId};

    fn setup_test_world() -> World {
        let mut world = World::new();

        // Insert required resources
        world.insert_resource(TeamVisibility::new(64, 64));
        world.insert_resource(MatchState::new());
        world.insert_resource(EventLog::new());
        world.insert_resource(TeamEnergy::new());
        world.insert_resource(crate::resources::economy::TeamResources::default());
        world.insert_resource(crate::resources::upgrades::TeamUpgrades::default());
        world.insert_resource(crate::resources::balance::BalanceConfig::load());

        world
    }

    #[test]
    fn test_own_units_always_visible() {
        let mut world = setup_test_world();

        // Spawn a unit for team 0 at position (50, 50) - far from any vision
        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(50, 50),
        );
        world.flush();

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { units, .. } = obs {
            assert_eq!(units.len(), 1, "Own team unit should always be visible");
            assert_eq!(units[0].unit_id.team, 0);
            assert_eq!(units[0].x, 50);
            assert_eq!(units[0].y, 50);
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_enemy_units_fog_filtered() {
        let mut world = setup_test_world();

        // Spawn team 0 unit at (10, 10)
        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Scout,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );

        // Spawn team 1 unit at (50, 50) - far away, not visible
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(1, 0),
            TeamId::new(1),
            FixedPos::new(50, 50),
        );

        // Spawn team 1 unit at (12, 12) - close enough to be visible (within scout vision)
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(1, 1),
            TeamId::new(1),
            FixedPos::new(12, 12),
        );
        world.flush();

        // Manually reveal area around team 0's scout (vision radius 8)
        let mut visibility = world.get_resource_mut::<TeamVisibility>().unwrap();
        visibility.grids[0].reveal_circle(10, 10, 8);
        drop(visibility);

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { units, .. } = obs {
            // Should see: 1 own unit + 1 visible enemy unit = 2 total
            assert_eq!(units.len(), 2, "Should see own unit and nearby enemy, not distant enemy");

            // Check that we see our own unit
            assert!(units.iter().any(|u| u.unit_id == UnitId::new(0, 0)), "Should see own unit");

            // Check that we see the nearby enemy
            assert!(units.iter().any(|u| u.unit_id == UnitId::new(1, 1)), "Should see nearby enemy");

            // Check that we DON'T see the distant enemy
            assert!(!units.iter().any(|u| u.unit_id == UnitId::new(1, 0)), "Should not see distant enemy");
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_dead_units_included_with_alive_false() {
        let mut world = setup_test_world();

        // Spawn a unit for team 0
        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Find the entity and remove the Alive component to simulate death
        let mut query = world.query::<(Entity, &Unit)>();
        let entity = query.iter(&world)
            .find(|(_, unit)| unit.id == UnitId::new(0, 0))
            .map(|(e, _)| e)
            .expect("Should find unit");

        world.entity_mut(entity).remove::<Alive>();

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { units, .. } = obs {
            assert_eq!(units.len(), 1, "Dead own-team unit should still be included");
            assert_eq!(units[0].unit_id, UnitId::new(0, 0));
            assert!(!units[0].alive, "Dead unit should have alive=false");
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_observation_includes_rts_data() {
        use crate::resources::economy::TeamResources;
        use crate::resources::upgrades::TeamUpgrades;
        use crate::resources::balance::BalanceConfig;
        use crate::types::ids::BuildingId;

        let mut world = setup_test_world();

        // Insert TeamResources with specific values
        let resources = TeamResources::new(500, 200, 10, 20);
        world.insert_resource(resources);

        // Insert TeamUpgrades with some researched upgrades
        let mut upgrades = TeamUpgrades::default();
        upgrades.weapon_level[0] = 2;  // WeaponLv1 and WeaponLv2 researched
        upgrades.armor_level[0] = 1;   // ArmorLv1 researched
        upgrades.unlocked_stim_pack[0] = true;
        world.insert_resource(upgrades);

        // Insert BalanceConfig
        world.insert_resource(BalanceConfig::load());

        // Spawn a building for team 0
        world.spawn((
            Building {
                id: BuildingId::new(1),
                building_type: crate::components::building::BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(500),
                max: Hp::from_num(1000),
            },
        ));
        world.flush();

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { minerals, gas, supply_used, supply_cap, buildings, upgrades, .. } = obs {
            assert_eq!(minerals, 500, "Should have correct minerals");
            assert_eq!(gas, 200, "Should have correct gas");
            assert_eq!(supply_used, 10, "Should have correct supply_used");
            assert_eq!(supply_cap, 20, "Should have correct supply_cap");

            assert_eq!(buildings.len(), 1, "Should see 1 building");
            assert_eq!(buildings[0].building_id, 1);
            assert_eq!(buildings[0].building_type, "Barracks");
            assert_eq!(buildings[0].team, 0);
            assert_eq!(buildings[0].hp, 500);
            assert_eq!(buildings[0].max_hp, 1000);

            assert!(upgrades.contains(&"WeaponLv1".to_string()), "Should include WeaponLv1");
            assert!(upgrades.contains(&"WeaponLv2".to_string()), "Should include WeaponLv2");
            assert!(upgrades.contains(&"ArmorLv1".to_string()), "Should include ArmorLv1");
            assert!(upgrades.contains(&"StimPack".to_string()), "Should include StimPack");
            assert_eq!(upgrades.len(), 4, "Should have exactly 4 upgrades");
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_enemy_buildings_fog_filtered() {
        use crate::resources::economy::TeamResources;
        use crate::resources::upgrades::TeamUpgrades;
        use crate::resources::balance::BalanceConfig;
        use crate::types::ids::BuildingId;

        let mut world = setup_test_world();
        world.insert_resource(TeamResources::default());
        world.insert_resource(TeamUpgrades::default());
        world.insert_resource(BalanceConfig::load());

        // Spawn a building for team 0 at visible position (10, 10)
        world.spawn((
            Building {
                id: BuildingId::new(1),
                building_type: crate::components::building::BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            Health {
                current: Hp::from_num(1000),
                max: Hp::from_num(1000),
            },
        ));

        // Spawn a building for team 1 at invisible position (50, 50)
        world.spawn((
            Building {
                id: BuildingId::new(2),
                building_type: crate::components::building::BuildingType::TownHall,
                team: TeamId::new(1),
                position: (50, 50),
                footprint: (3, 3),
                vision_radius: 8,
            },
            Health {
                current: Hp::from_num(1500),
                max: Hp::from_num(1500),
            },
        ));
        world.flush();

        // Manually reveal area around team 0's building (vision radius 5)
        let mut visibility = world.get_resource_mut::<TeamVisibility>().unwrap();
        visibility.grids[0].reveal_circle(10, 10, 5);
        drop(visibility);

        // Build observation for team 0
        let obs = build_observation(&mut world, 0, 0);

        if let ServerMessage::Observe { buildings, .. } = obs {
            // Should see: 1 own building (always visible)
            // Should NOT see: enemy building at invisible position
            assert_eq!(buildings.len(), 1, "Should only see own building, not distant enemy");
            assert_eq!(buildings[0].building_id, 1, "Should see own building");
            assert_eq!(buildings[0].team, 0);
            assert!(!buildings.iter().any(|b| b.building_id == 2), "Should not see enemy building at invisible position");
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_observation_includes_velocity() {
        use crate::math::position::FixedVel;

        let mut world = setup_test_world();

        // Spawn a unit for team 0
        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Set non-zero velocity on the unit
        let mut query = world.query::<(Entity, &Unit)>();
        let entity = query.iter(&world)
            .find(|(_, unit)| unit.id == UnitId::new(0, 0))
            .map(|(e, _)| e)
            .expect("Should find unit");

        let vel = FixedVel {
            dx: fixed::types::I20F12::from_num(3),
            dy: fixed::types::I20F12::from_num(-2),
        };
        world.entity_mut(entity).insert(vel);

        let obs = build_observation(&mut world, 0, 0);
        if let ServerMessage::Observe { units, .. } = obs {
            assert_eq!(units.len(), 1);
            assert!((units[0].vx - 3.0).abs() < 0.01, "vx should be ~3.0, got {}", units[0].vx);
            assert!((units[0].vy - (-2.0)).abs() < 0.01, "vy should be ~-2.0, got {}", units[0].vy);
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_dead_unit_velocity_zeroed() {
        use crate::math::position::FixedVel;

        let mut world = setup_test_world();

        let mut commands = world.commands();
        spawn_unit(
            &mut commands,
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Set velocity and remove Alive marker
        let mut query = world.query::<(Entity, &Unit)>();
        let entity = query.iter(&world)
            .find(|(_, unit)| unit.id == UnitId::new(0, 0))
            .map(|(e, _)| e)
            .expect("Should find unit");

        let vel = FixedVel {
            dx: fixed::types::I20F12::from_num(5),
            dy: fixed::types::I20F12::from_num(5),
        };
        world.entity_mut(entity).insert(vel);
        world.entity_mut(entity).remove::<Alive>();

        let obs = build_observation(&mut world, 0, 0);
        if let ServerMessage::Observe { units, .. } = obs {
            assert_eq!(units[0].alive, false);
            assert_eq!(units[0].vx, 0.0, "Dead unit vx should be 0.0");
            assert_eq!(units[0].vy, 0.0, "Dead unit vy should be 0.0");
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_observation_includes_visibility_grid() {
        let mut world = setup_test_world();

        // Reveal some cells for team 0
        let mut visibility = world.get_resource_mut::<TeamVisibility>().unwrap();
        visibility.grids[0].reveal_circle(10, 10, 3);
        drop(visibility);

        let obs = build_observation(&mut world, 0, 0);
        if let ServerMessage::Observe { visibility_grid, .. } = obs {
            // Test world uses 64x64 grids
            assert_eq!(visibility_grid.len(), 64 * 64, "Grid should be 64x64 = 4096 elements");
            // Check that at least the center is visible
            let idx = 10 * 64 + 10; // y=10, x=10
            assert_eq!(visibility_grid[idx], 1, "Revealed cell should be 1");
            // Check that a far cell is hidden
            let far_idx = 50 * 64 + 50; // y=50, x=50
            assert_eq!(visibility_grid[far_idx], 0, "Hidden cell should be 0");
        } else {
            panic!("Expected Observe message");
        }
    }

    #[test]
    fn test_full_view_empty_visibility_grid() {
        let mut world = setup_test_world();

        // Full view (team=255) should have empty visibility_grid
        let obs = build_observation(&mut world, 255, 0);
        if let ServerMessage::Observe { visibility_grid, .. } = obs {
            assert!(visibility_grid.is_empty(), "Full-view should have empty visibility_grid");
        } else {
            panic!("Expected Observe message");
        }
    }
}
