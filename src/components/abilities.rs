use bevy_ecs::prelude::Component;

use crate::math::combat::Dmg;

/// Scout ability: Detector Ping reveals cloaked units in radius
#[derive(Debug, Clone, Component)]
pub struct DetectorPing {
    pub cooldown_remaining: u32, // ticks (300 = 30s at 10Hz)
    pub ping_radius: u32,        // grid cells
    pub ping_duration: u32,      // ticks of visibility (30 = 3s)
}

/// Disruptor ability: Disruption Nova deals AoE damage ignoring armor_value
#[derive(Debug, Clone, Component)]
pub struct DisruptionNova {
    pub cooldown_remaining: u32, // ticks (150 = 15s at 10Hz)
    pub nova_radius: u32,        // grid cells
    pub nova_damage: Dmg,        // fixed damage (60)
}

/// Marauder passive: Concussive Shells slow target on hit
#[derive(Debug, Clone, Component)]
pub struct ConcussiveShells {
    pub slow_duration: u32,  // ticks (15 = 1.5s)
    pub slow_percent: u32,   // speed reduction percentage (30 = 30%)
}

/// Sniper passive: Must remain stationary to fire, gains headshot bonus
#[derive(Debug, Clone, Component)]
pub struct SniperSetup {
    pub setup_ticks_required: u32, // ticks to setup (15 = 1.5s)
    pub setup_ticks_elapsed: u32,  // current progress
    pub is_setup: bool,            // ready to fire
    pub headshot_bonus: Dmg,       // extra damage vs low HP (25)
}

/// Debuff component: Target is slowed by Marauder attack
#[derive(Debug, Clone, Component)]
pub struct Slowed {
    pub duration_remaining: u32, // ticks
    pub speed_reduction_pct: u32, // percentage
}

/// Marker component: Scout has active Detector Ping
#[derive(Debug, Clone, Component)]
pub struct DetectorPingActive {
    pub duration_remaining: u32, // ticks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::unit::{spawn_unit, Unit, UnitType};
    use crate::math::position::FixedPos;
    use crate::types::ids::{TeamId, UnitId};
    use bevy_ecs::world::World;

    #[test]
    fn test_scout_spawns_with_detector_ping() {
        let mut world = World::new();
        let entity = spawn_unit(
            &mut world.commands(),
            UnitType::Scout,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        let ping = world.get::<DetectorPing>(entity);
        assert!(ping.is_some(), "Scout should have DetectorPing component");
        let ping = ping.unwrap();
        assert_eq!(ping.cooldown_remaining, 0);
        assert_eq!(ping.ping_radius, 5);
        assert_eq!(ping.ping_duration, 30);
    }

    #[test]
    fn test_disruptor_spawns_with_disruption_nova() {
        let mut world = World::new();
        let entity = spawn_unit(
            &mut world.commands(),
            UnitType::Disruptor,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        let nova = world.get::<DisruptionNova>(entity);
        assert!(nova.is_some(), "Disruptor should have DisruptionNova component");
        let nova = nova.unwrap();
        assert_eq!(nova.cooldown_remaining, 0);
        assert_eq!(nova.nova_radius, 3);
        assert_eq!(nova.nova_damage, Dmg::from_num(60));
    }

    #[test]
    fn test_marauder_spawns_with_concussive_shells() {
        let mut world = World::new();
        let entity = spawn_unit(
            &mut world.commands(),
            UnitType::Marauder,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        let shells = world.get::<ConcussiveShells>(entity);
        assert!(shells.is_some(), "Marauder should have ConcussiveShells component");
        let shells = shells.unwrap();
        assert_eq!(shells.slow_duration, 15);
        assert_eq!(shells.slow_percent, 30);
    }

    #[test]
    fn test_sniper_spawns_with_sniper_setup() {
        let mut world = World::new();
        let entity = spawn_unit(
            &mut world.commands(),
            UnitType::Sniper,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(5, 5),
        );
        world.flush();

        let setup = world.get::<SniperSetup>(entity);
        assert!(setup.is_some(), "Sniper should have SniperSetup component");
        let setup = setup.unwrap();
        assert_eq!(setup.setup_ticks_required, 15);
        assert_eq!(setup.setup_ticks_elapsed, 0);
        assert_eq!(setup.is_setup, false);
        assert_eq!(setup.headshot_bonus, Dmg::from_num(25));
    }
}
