use bevy_ecs::prelude::{Commands, Entity, Query, With};

use crate::components::abilities::{
    ConcussiveShells, DetectorPing, DetectorPingActive, DisruptionNova, SniperSetup, Slowed,
};
use crate::components::unit::UnitType;
use crate::math::position::{FixedVel, Vel};

/// System to decrement ability cooldowns and temporary effect durations
pub fn ability_cooldown_system(
    mut commands: Commands,
    mut detector_pings: Query<&mut DetectorPing>,
    mut disruption_novas: Query<&mut DisruptionNova>,
    mut slowed_entities: Query<(Entity, &mut Slowed)>,
    mut ping_active_entities: Query<(Entity, &mut DetectorPingActive)>,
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
}
