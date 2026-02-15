use bevy_ecs::prelude::{Commands, Entity, Query, ResMut, With};

use crate::components::abilities::{
    Cloak, Cloaked, ConcussiveShells, DetectorPing, DetectorPingActive, DisruptionNova, SiegeMode,
    SniperSetup, Slowed, StimPack,
};
use crate::components::unit::UnitType;
use crate::math::position::{FixedVel, Vel};
use crate::resources::events::EventLog;
use crate::types::event::GameEvent;

/// System to decrement ability cooldowns and temporary effect durations
pub fn ability_cooldown_system(
    mut commands: Commands,
    mut detector_pings: Query<&mut DetectorPing>,
    mut disruption_novas: Query<&mut DisruptionNova>,
    mut slowed_entities: Query<(Entity, &mut Slowed)>,
    mut ping_active_entities: Query<(Entity, &mut DetectorPingActive)>,
    mut stim_packs: Query<&mut StimPack>,
    mut cloaks: Query<&mut Cloak>,
) {
    // Decrement DetectorPing cooldowns
    for mut ping in detector_pings.iter_mut() {
        if ping.cooldown_remaining > 0 {
            ping.cooldown_remaining -= 1;
        }
    }

    // Decrement DisruptionNova cooldowns
    for mut nova in disruption_novas.iter_mut() {
        if nova.cooldown_remaining > 0 {
            nova.cooldown_remaining -= 1;
        }
    }

    // Decrement Slowed duration and remove when expired
    for (entity, mut slowed) in slowed_entities.iter_mut() {
        if slowed.duration_remaining > 0 {
            slowed.duration_remaining -= 1;
        }
        if slowed.duration_remaining == 0 {
            commands.entity(entity).remove::<Slowed>();
        }
    }

    // Decrement DetectorPingActive duration and remove when expired
    for (entity, mut ping_active) in ping_active_entities.iter_mut() {
        if ping_active.duration_remaining > 0 {
            ping_active.duration_remaining -= 1;
        }
        if ping_active.duration_remaining == 0 {
            commands.entity(entity).remove::<DetectorPingActive>();
        }
    }

    // Decrement StimPack cooldowns (when inactive)
    for mut stim in stim_packs.iter_mut() {
        if !stim.is_active && stim.cooldown_remaining > 0 {
            stim.cooldown_remaining -= 1;
        }
    }

    // Decrement Cloak cooldowns (when inactive)
    for mut cloak in cloaks.iter_mut() {
        if !cloak.is_active && cloak.cooldown_remaining > 0 {
            cloak.cooldown_remaining -= 1;
        }
    }
}

/// System to track Sniper setup state (must be stationary to fire)
pub fn sniper_setup_system(
    mut snipers: Query<(&FixedVel, &mut SniperSetup)>,
) {
    for (vel, mut setup) in snipers.iter_mut() {
        let is_moving = vel.dx != 0 || vel.dy != 0;

        if is_moving {
            // Moving - reset setup progress
            setup.setup_ticks_elapsed = 0;
            setup.is_setup = false;
        } else {
            // Stationary - increment setup progress
            if setup.setup_ticks_elapsed < setup.setup_ticks_required {
                setup.setup_ticks_elapsed += 1;
            }

            // Check if setup complete
            if setup.setup_ticks_elapsed >= setup.setup_ticks_required {
                setup.is_setup = true;
            }
        }
    }
}

/// System to manage StimPack duration
pub fn stim_pack_system(mut marines: Query<&mut StimPack>) {
    for mut stim in marines.iter_mut() {
        if stim.is_active {
            if stim.duration_remaining > 0 {
                stim.duration_remaining -= 1;
            }

            if stim.duration_remaining == 0 {
                // Deactivate and start cooldown
                stim.is_active = false;
                stim.cooldown_remaining = 300; // 30s cooldown
            }
        }
    }
}

/// System to manage Siege Mode transformation
pub fn siege_mode_system(
    mut tanks: Query<(&crate::components::unit::Unit, &mut SiegeMode)>,
    mut events: ResMut<EventLog>,
) {
    for (unit, mut siege) in tanks.iter_mut() {
        if siege.is_transforming {
            if siege.transform_ticks_remaining > 0 {
                siege.transform_ticks_remaining -= 1;
            }

            if siege.transform_ticks_remaining == 0 {
                // Complete transformation
                siege.is_transforming = false;
                siege.is_active = !siege.is_active; // Toggle active state

                // Emit SiegeModeToggled event
                events.emit(GameEvent::SiegeModeToggled {
                    unit_id: unit.id,
                    entered: siege.is_active,
                });
            }
        }
    }
}

/// System to manage Cloak duration
pub fn cloak_system(
    mut commands: Commands,
    mut scouts: Query<(Entity, &mut Cloak)>,
) {
    for (entity, mut cloak) in scouts.iter_mut() {
        if cloak.is_active {
            if cloak.duration_remaining > 0 {
                cloak.duration_remaining -= 1;
            }

            if cloak.duration_remaining == 0 {
                // Deactivate and start cooldown
                cloak.is_active = false;
                cloak.cooldown_remaining = 250; // 25s cooldown

                // Remove Cloaked marker
                commands.entity(entity).remove::<Cloaked>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::abilities::{DetectorPing, DisruptionNova, SniperSetup, Slowed, DetectorPingActive};
    use crate::components::unit::{spawn_unit, Unit, UnitType};
    use crate::math::combat::Dmg;
    use crate::math::position::{FixedPos, FixedVel, Vel};
    use crate::types::ids::{TeamId, UnitId};
    use bevy_ecs::world::World;
    use bevy_ecs::system::RunSystemOnce;

    #[test]
    fn test_ability_cooldown_decrements() {
        let mut world = World::new();

        // Spawn a Scout with DetectorPing on cooldown
        let scout = spawn_unit(
            &mut world.commands(),
            UnitType::Scout,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Set cooldown to 10
        if let Some(mut ping) = world.get_mut::<DetectorPing>(scout) {
            ping.cooldown_remaining = 10;
        }

        // Run system once
        world.run_system_once(ability_cooldown_system);

        // Check cooldown decremented
        let ping = world.get::<DetectorPing>(scout).unwrap();
        assert_eq!(ping.cooldown_remaining, 9, "DetectorPing cooldown should decrement");
    }

    #[test]
    fn test_slowed_component_expires() {
        let mut world = World::new();

        // Spawn a Marine and add Slowed component
        let marine = spawn_unit(
            &mut world.commands(),
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        world.entity_mut(marine).insert(Slowed {
            duration_remaining: 1,
            speed_reduction_pct: 30,
        });

        // Run system once - should decrement to 0 and remove component
        world.run_system_once(ability_cooldown_system);
        world.flush();

        // Check component removed
        assert!(world.get::<Slowed>(marine).is_none(), "Slowed component should be removed when duration reaches 0");
    }

    #[test]
    fn test_sniper_setup_stationary_countdown() {
        let mut world = World::new();

        // Spawn a stationary Sniper
        let sniper = spawn_unit(
            &mut world.commands(),
            UnitType::Sniper,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Verify starts at 0 ticks elapsed
        {
            let setup = world.get::<SniperSetup>(sniper).unwrap();
            assert_eq!(setup.setup_ticks_elapsed, 0);
            assert_eq!(setup.is_setup, false);
        }

        // Run system 5 times
        for _ in 0..5 {
            world.run_system_once(sniper_setup_system);
        }

        // Check ticks elapsed incremented
        let setup = world.get::<SniperSetup>(sniper).unwrap();
        assert_eq!(setup.setup_ticks_elapsed, 5, "Stationary Sniper should count up setup ticks");
        assert_eq!(setup.is_setup, false, "Sniper should not be setup yet (needs 15 ticks)");
    }

    #[test]
    fn test_sniper_setup_resets_on_movement() {
        let mut world = World::new();

        // Spawn a Sniper
        let sniper = spawn_unit(
            &mut world.commands(),
            UnitType::Sniper,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Set setup_ticks_elapsed to 10 manually
        if let Some(mut setup) = world.get_mut::<SniperSetup>(sniper) {
            setup.setup_ticks_elapsed = 10;
            setup.is_setup = false;
        }

        // Give sniper velocity (moving)
        if let Some(mut vel) = world.get_mut::<FixedVel>(sniper) {
            vel.dx = Vel::from_num(1);
            vel.dy = Vel::from_num(0);
        }

        // Run system once
        world.run_system_once(sniper_setup_system);

        // Check setup reset
        let setup = world.get::<SniperSetup>(sniper).unwrap();
        assert_eq!(setup.setup_ticks_elapsed, 0, "Moving Sniper should reset setup timer");
        assert_eq!(setup.is_setup, false, "Moving Sniper should not be setup");
    }

    #[test]
    fn test_sniper_is_setup_after_required_ticks() {
        let mut world = World::new();

        // Spawn a stationary Sniper
        let sniper = spawn_unit(
            &mut world.commands(),
            UnitType::Sniper,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Run system 15 times (setup_ticks_required = 15)
        for _ in 0..15 {
            world.run_system_once(sniper_setup_system);
        }

        // Check setup complete
        let setup = world.get::<SniperSetup>(sniper).unwrap();
        assert_eq!(setup.setup_ticks_elapsed, 15, "Sniper should have 15 ticks elapsed");
        assert_eq!(setup.is_setup, true, "Sniper should be setup after 15 stationary ticks");
    }

    #[test]
    fn test_stim_pack_duration_ticks_down() {
        use crate::components::abilities::StimPack;

        let mut world = World::new();

        // Spawn a Marine
        let marine = spawn_unit(
            &mut world.commands(),
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Activate StimPack
        if let Some(mut stim) = world.get_mut::<StimPack>(marine) {
            stim.is_active = true;
            stim.duration_remaining = 10;
        }

        // Run system once
        world.run_system_once(stim_pack_system);

        // Check duration decremented
        let stim = world.get::<StimPack>(marine).unwrap();
        assert_eq!(stim.duration_remaining, 9, "StimPack duration should decrement");
        assert_eq!(stim.is_active, true, "StimPack should still be active");
    }

    #[test]
    fn test_stim_pack_deactivates_at_zero() {
        use crate::components::abilities::StimPack;

        let mut world = World::new();

        // Spawn a Marine
        let marine = spawn_unit(
            &mut world.commands(),
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Activate StimPack with 1 tick remaining
        if let Some(mut stim) = world.get_mut::<StimPack>(marine) {
            stim.is_active = true;
            stim.duration_remaining = 1;
            stim.cooldown_remaining = 0;
        }

        // Run system once
        world.run_system_once(stim_pack_system);

        // Check deactivation
        let stim = world.get::<StimPack>(marine).unwrap();
        assert_eq!(stim.is_active, false, "StimPack should be inactive");
        assert_eq!(stim.duration_remaining, 0, "Duration should be 0");
        assert_eq!(stim.cooldown_remaining, 300, "Cooldown should start at 300");
    }

    #[test]
    fn test_siege_mode_transformation() {
        use crate::components::abilities::SiegeMode;
        use crate::resources::events::EventLog;

        let mut world = World::new();
        world.insert_resource(EventLog::new());

        // Spawn a Tank
        let tank = spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Start transformation
        if let Some(mut siege) = world.get_mut::<SiegeMode>(tank) {
            siege.is_transforming = true;
            siege.transform_ticks_remaining = 5;
            siege.is_active = false;
        }

        // Run system 4 times
        for _ in 0..4 {
            world.run_system_once(siege_mode_system);
        }

        // Check transformation in progress
        {
            let siege = world.get::<SiegeMode>(tank).unwrap();
            assert_eq!(siege.transform_ticks_remaining, 1, "Transform should count down");
            assert_eq!(siege.is_transforming, true, "Should still be transforming");
            assert_eq!(siege.is_active, false, "Should not be active yet");
        }

        // Run one more time to complete
        world.run_system_once(siege_mode_system);

        // Check transformation complete
        let siege = world.get::<SiegeMode>(tank).unwrap();
        assert_eq!(siege.is_transforming, false, "Transformation should be complete");
        assert_eq!(siege.is_active, true, "Siege mode should be active");
        assert_eq!(siege.transform_ticks_remaining, 0, "Transform ticks should be 0");
    }

    #[test]
    fn test_cloak_duration_ticks_down() {
        use crate::components::abilities::{Cloak, Cloaked};

        let mut world = World::new();

        // Spawn a Scout
        let scout = spawn_unit(
            &mut world.commands(),
            UnitType::Scout,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Activate Cloak
        if let Some(mut cloak) = world.get_mut::<Cloak>(scout) {
            cloak.is_active = true;
            cloak.duration_remaining = 10;
        }
        world.entity_mut(scout).insert(Cloaked);

        // Run system once
        world.run_system_once(cloak_system);
        world.flush();

        // Check duration decremented
        let cloak = world.get::<Cloak>(scout).unwrap();
        assert_eq!(cloak.duration_remaining, 9, "Cloak duration should decrement");
        assert_eq!(cloak.is_active, true, "Cloak should still be active");
        assert!(world.get::<Cloaked>(scout).is_some(), "Cloaked marker should remain");
    }

    #[test]
    fn test_cloak_deactivates_at_zero() {
        use crate::components::abilities::{Cloak, Cloaked};

        let mut world = World::new();

        // Spawn a Scout
        let scout = spawn_unit(
            &mut world.commands(),
            UnitType::Scout,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Activate Cloak with 1 tick remaining
        if let Some(mut cloak) = world.get_mut::<Cloak>(scout) {
            cloak.is_active = true;
            cloak.duration_remaining = 1;
            cloak.cooldown_remaining = 0;
        }
        world.entity_mut(scout).insert(Cloaked);

        // Run system once
        world.run_system_once(cloak_system);
        world.flush();

        // Check deactivation
        let cloak = world.get::<Cloak>(scout).unwrap();
        assert_eq!(cloak.is_active, false, "Cloak should be inactive");
        assert_eq!(cloak.duration_remaining, 0, "Duration should be 0");
        assert_eq!(cloak.cooldown_remaining, 250, "Cooldown should start at 250");
        assert!(world.get::<Cloaked>(scout).is_none(), "Cloaked marker should be removed");
    }

    #[test]
    fn test_stim_pack_cooldown_ticks_down() {
        use crate::components::abilities::StimPack;

        let mut world = World::new();

        // Spawn a Marine
        let marine = spawn_unit(
            &mut world.commands(),
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Set cooldown
        if let Some(mut stim) = world.get_mut::<StimPack>(marine) {
            stim.is_active = false;
            stim.cooldown_remaining = 10;
        }

        // Run ability_cooldown_system once
        world.run_system_once(ability_cooldown_system);

        // Check cooldown decremented
        let stim = world.get::<StimPack>(marine).unwrap();
        assert_eq!(stim.cooldown_remaining, 9, "StimPack cooldown should decrement when inactive");
    }

    #[test]
    fn test_cloak_cooldown_ticks_down() {
        use crate::components::abilities::Cloak;

        let mut world = World::new();

        // Spawn a Scout
        let scout = spawn_unit(
            &mut world.commands(),
            UnitType::Scout,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        // Set cooldown
        if let Some(mut cloak) = world.get_mut::<Cloak>(scout) {
            cloak.is_active = false;
            cloak.cooldown_remaining = 10;
        }

        // Run ability_cooldown_system once
        world.run_system_once(ability_cooldown_system);

        // Check cooldown decremented
        let cloak = world.get::<Cloak>(scout).unwrap();
        assert_eq!(cloak.cooldown_remaining, 9, "Cloak cooldown should decrement when inactive");
    }
}
