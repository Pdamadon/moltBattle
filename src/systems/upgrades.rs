use bevy_ecs::prelude::{Commands, Entity, Query, ResMut};
use crate::components::building::Building;
use crate::resources::events::EventLog;
use crate::resources::upgrades::{TeamUpgrades, UpgradeState, UpgradeType};

/// Upgrade research system - decrements timers and applies completed upgrades
pub fn upgrade_research_system(
    mut commands: Commands,
    mut buildings: Query<(Entity, &Building, &mut UpgradeState)>,
    mut team_upgrades: ResMut<TeamUpgrades>,
    mut events: ResMut<EventLog>,
) {
    // Collect all buildings with UpgradeState, sorted by BuildingId for determinism
    let mut building_list: Vec<_> = buildings.iter_mut().collect();
    building_list.sort_by_key(|(_, building, _)| building.id.0);

    for (entity, building, mut upgrade_state) in building_list {
        // Decrement timer
        upgrade_state.ticks_remaining = upgrade_state.ticks_remaining.saturating_sub(1);

        // Check if upgrade is complete
        if upgrade_state.ticks_remaining == 0 {
            // Apply upgrade to TeamUpgrades resource
            let upgrade_type = upgrade_state.upgrade_type;
            let team = building.team.0;

            match upgrade_type {
                UpgradeType::WeaponLv1 | UpgradeType::WeaponLv2 | UpgradeType::WeaponLv3 => {
                    team_upgrades.upgrade_weapon(team);
                }
                UpgradeType::ArmorLv1 | UpgradeType::ArmorLv2 | UpgradeType::ArmorLv3 => {
                    team_upgrades.upgrade_armor(team);
                }
                UpgradeType::StimPack | UpgradeType::SiegeMode | UpgradeType::Cloak => {
                    team_upgrades.unlock_ability(team, upgrade_type);
                }
            }

            // Emit UpgradeComplete event
            events.emit(crate::types::event::GameEvent::UpgradeComplete {
                team,
                upgrade_type: format!("{:?}", upgrade_type),
            });

            // Remove UpgradeState component from building
            commands.entity(entity).remove::<UpgradeState>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::building::{Building, BuildingType};
    use crate::math::position::FixedPos;
    use crate::resources::upgrades::{TeamUpgrades, UpgradeState, UpgradeType};
    use crate::types::ids::{BuildingId, TeamId};

    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(TeamUpgrades::default());
        world
    }

    #[test]
    fn test_upgrade_research_decrements_timer() {
        let mut world = create_test_world();

        // Spawn building with UpgradeState
        world.spawn((
            Building {
                id: BuildingId::new(0),
                building_type: BuildingType::Armory,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 3),
                vision_radius: 5,
            },
            UpgradeState {
                upgrade_type: UpgradeType::WeaponLv1,
                ticks_remaining: 10,
            },
            FixedPos::new(10, 10),
        ));
        world.flush();

        // Run system
        world.run_system_once(upgrade_research_system).unwrap();

        // Verify timer decremented
        let mut query = world.query::<&UpgradeState>();
        let upgrade_state = query.iter(&world).next().unwrap();
        assert_eq!(upgrade_state.ticks_remaining, 9, "Timer should decrement by 1");
    }

    #[test]
    fn test_upgrade_research_completes() {
        let mut world = create_test_world();

        // Spawn building with UpgradeState at 1 tick remaining
        let building = world.spawn((
            Building {
                id: BuildingId::new(0),
                building_type: BuildingType::Armory,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 3),
                vision_radius: 5,
            },
            UpgradeState {
                upgrade_type: UpgradeType::WeaponLv1,
                ticks_remaining: 1,
            },
            FixedPos::new(10, 10),
        )).id();
        world.flush();

        // Run system
        world.run_system_once(upgrade_research_system).unwrap();
        world.flush();

        // Verify UpgradeState removed
        assert!(
            world.get::<UpgradeState>(building).is_none(),
            "UpgradeState should be removed on completion"
        );

        // Verify TeamUpgrades updated
        let team_upgrades = world.resource::<TeamUpgrades>();
        assert_eq!(team_upgrades.weapon_level[0], 1, "Weapon level should be 1 after completion");
    }

    #[test]
    fn test_weapon_upgrade_increases_level() {
        let mut world = create_test_world();

        // Spawn building with WeaponLv1 at 0 ticks (will complete immediately)
        world.spawn((
            Building {
                id: BuildingId::new(0),
                building_type: BuildingType::Armory,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 3),
                vision_radius: 5,
            },
            UpgradeState {
                upgrade_type: UpgradeType::WeaponLv1,
                ticks_remaining: 0,
            },
            FixedPos::new(10, 10),
        ));
        world.flush();

        // Run system
        world.run_system_once(upgrade_research_system).unwrap();

        // Verify weapon level increased
        let team_upgrades = world.resource::<TeamUpgrades>();
        assert_eq!(team_upgrades.weapon_level[0], 1, "Team 0 weapon level should be 1");
    }

    #[test]
    fn test_armor_upgrade_increases_level() {
        let mut world = create_test_world();

        // Spawn building with ArmorLv1 at 0 ticks
        world.spawn((
            Building {
                id: BuildingId::new(0),
                building_type: BuildingType::Armory,
                team: TeamId::new(1),
                position: (10, 10),
                footprint: (3, 3),
                vision_radius: 5,
            },
            UpgradeState {
                upgrade_type: UpgradeType::ArmorLv1,
                ticks_remaining: 0,
            },
            FixedPos::new(10, 10),
        ));
        world.flush();

        // Run system
        world.run_system_once(upgrade_research_system).unwrap();

        // Verify armor level increased
        let team_upgrades = world.resource::<TeamUpgrades>();
        assert_eq!(team_upgrades.armor_level[1], 1, "Team 1 armor level should be 1");
    }

    #[test]
    fn test_ability_unlock_on_complete() {
        let mut world = create_test_world();

        // Spawn building with StimPack at 0 ticks
        world.spawn((
            Building {
                id: BuildingId::new(0),
                building_type: BuildingType::TechLab,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 3),
                vision_radius: 5,
            },
            UpgradeState {
                upgrade_type: UpgradeType::StimPack,
                ticks_remaining: 0,
            },
            FixedPos::new(10, 10),
        ));
        world.flush();

        // Run system
        world.run_system_once(upgrade_research_system).unwrap();

        // Verify ability unlocked
        let team_upgrades = world.resource::<TeamUpgrades>();
        assert!(team_upgrades.unlocked_stim_pack[0], "StimPack should be unlocked for team 0");
    }

    #[test]
    fn test_building_destruction_cancels_upgrade() {
        let mut world = create_test_world();

        // Spawn building with UpgradeState
        let building = world.spawn((
            Building {
                id: BuildingId::new(0),
                building_type: BuildingType::Armory,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 3),
                vision_radius: 5,
            },
            UpgradeState {
                upgrade_type: UpgradeType::WeaponLv1,
                ticks_remaining: 50,
            },
            FixedPos::new(10, 10),
        )).id();
        world.flush();

        // Despawn building
        world.entity_mut(building).despawn();
        world.flush();

        // Verify building no longer exists
        assert!(world.get_entity(building).is_err(), "Building should be despawned");

        // Run system (should not crash)
        world.run_system_once(upgrade_research_system).unwrap();

        // Verify no upgrade applied (weapon level should still be 0)
        let team_upgrades = world.resource::<TeamUpgrades>();
        assert_eq!(team_upgrades.weapon_level[0], 0, "Weapon level should still be 0 after building destruction");
    }
}
