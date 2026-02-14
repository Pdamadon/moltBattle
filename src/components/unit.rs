use bevy_ecs::prelude::{Commands, Component};
use serde::{Deserialize, Serialize};

use crate::math::combat::{Dmg, Hp};
use crate::math::position::{FixedPos, FixedVel, Pos, Vel};
use crate::types::ids::{TeamId, UnitId};

/// Unit type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnitType {
    Tank,
    Skirmisher,
    Disruptor,
    Scout,
    Worker,
}

/// Unit stat table (not a component - data lookup only)
pub struct UnitStats {
    pub max_health: Hp,
    pub move_speed: Vel,        // grid cells per tick (at 10Hz)
    pub attack_damage: Dmg,
    pub attack_range: Pos,      // in grid units (fixed-point for precision)
    pub attack_cooldown: u32,   // ticks between attacks
    pub vision_radius: u32,     // in grid cells (integer for fog-of-war grid)
    pub respawn_ticks: u32,     // ticks until respawn after death
}

impl UnitType {
    /// Get stats for this unit type
    pub fn stats(&self) -> UnitStats {
        match self {
            UnitType::Tank => UnitStats {
                max_health: Hp::from_num(200),
                move_speed: Vel::from_num(0.3),
                attack_damage: Dmg::from_num(25),
                attack_range: Pos::from_num(3),
                attack_cooldown: 10,  // 1 second at 10Hz
                vision_radius: 5,
                respawn_ticks: 50,  // 5 seconds
            },
            UnitType::Skirmisher => UnitStats {
                max_health: Hp::from_num(100),
                move_speed: Vel::from_num(0.6),
                attack_damage: Dmg::from_num(15),
                attack_range: Pos::from_num(5),
                attack_cooldown: 7,  // 0.7 seconds
                vision_radius: 6,
                respawn_ticks: 40,  // 4 seconds
            },
            UnitType::Disruptor => UnitStats {
                max_health: Hp::from_num(120),
                move_speed: Vel::from_num(0.4),
                attack_damage: Dmg::from_num(35),
                attack_range: Pos::from_num(4),
                attack_cooldown: 15,  // 1.5 seconds
                vision_radius: 4,
                respawn_ticks: 60,  // 6 seconds
            },
            UnitType::Scout => UnitStats {
                max_health: Hp::from_num(80),
                move_speed: Vel::from_num(0.8),
                attack_damage: Dmg::from_num(10),
                attack_range: Pos::from_num(3),
                attack_cooldown: 5,  // 0.5 seconds
                vision_radius: 8,
                respawn_ticks: 30,  // 3 seconds
            },
            UnitType::Worker => UnitStats {
                max_health: Hp::from_num(40),
                move_speed: Vel::from_num(0.5),
                attack_damage: Dmg::from_num(0),
                attack_range: Pos::from_num(0),
                attack_cooldown: 0,
                vision_radius: 4,
                respawn_ticks: 0,  // Workers don't respawn (v2.0: no free respawns)
            },
        }
    }
}

/// Unit component - identifies unit type, ID, and team
#[derive(Component)]
pub struct Unit {
    pub unit_type: UnitType,
    pub id: UnitId,
    pub team: TeamId,
}

/// Health component - tracks current and max health
#[derive(Component)]
pub struct Health {
    pub current: Hp,
    pub max: Hp,
}

/// Attack state component - tracks attack cooldown
#[derive(Component)]
pub struct AttackState {
    pub cooldown_remaining: u32,
}

/// Movement target component - stores A* path and current progress
#[derive(Component)]
pub struct MovementTarget {
    pub path: Vec<(usize, usize)>,
    pub path_index: usize,
}

/// Alive marker component - removed on death
#[derive(Component)]
pub struct Alive;

/// Dead component - added on death with respawn countdown
#[derive(Component)]
pub struct Dead {
    pub respawn_timer: u32,
}

/// Spawn a unit entity with all required components
pub fn spawn_unit(
    commands: &mut Commands,
    unit_type: UnitType,
    id: UnitId,
    team: TeamId,
    pos: FixedPos,
) {
    let stats = unit_type.stats();

    commands.spawn((
        Unit {
            unit_type,
            id,
            team,
        },
        Health {
            current: stats.max_health,
            max: stats.max_health,
        },
        pos,
        FixedVel::zero(),
        AttackState {
            cooldown_remaining: 0,
        },
        Alive,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::world::World;

    #[test]
    fn test_unit_stats_exist() {
        // All unit types should return non-zero stats
        let tank_stats = UnitType::Tank.stats();
        assert!(tank_stats.max_health > Hp::from_num(0));
        assert!(tank_stats.move_speed > Vel::from_num(0));
        assert!(tank_stats.attack_damage > Dmg::from_num(0));

        let skirmisher_stats = UnitType::Skirmisher.stats();
        assert!(skirmisher_stats.max_health > Hp::from_num(0));

        let disruptor_stats = UnitType::Disruptor.stats();
        assert!(disruptor_stats.max_health > Hp::from_num(0));

        let scout_stats = UnitType::Scout.stats();
        assert!(scout_stats.max_health > Hp::from_num(0));
    }

    #[test]
    fn test_tank_is_slowest() {
        let tank_speed = UnitType::Tank.stats().move_speed;
        let skirmisher_speed = UnitType::Skirmisher.stats().move_speed;
        let disruptor_speed = UnitType::Disruptor.stats().move_speed;
        let scout_speed = UnitType::Scout.stats().move_speed;

        assert!(tank_speed < skirmisher_speed, "Tank should be slower than Skirmisher");
        assert!(tank_speed < disruptor_speed, "Tank should be slower than Disruptor");
        assert!(tank_speed < scout_speed, "Tank should be slower than Scout");
    }

    #[test]
    fn test_scout_has_best_vision() {
        let tank_vision = UnitType::Tank.stats().vision_radius;
        let skirmisher_vision = UnitType::Skirmisher.stats().vision_radius;
        let disruptor_vision = UnitType::Disruptor.stats().vision_radius;
        let scout_vision = UnitType::Scout.stats().vision_radius;

        assert!(scout_vision > tank_vision, "Scout should have better vision than Tank");
        assert!(scout_vision > skirmisher_vision, "Scout should have better vision than Skirmisher");
        assert!(scout_vision > disruptor_vision, "Scout should have better vision than Disruptor");
    }

    #[test]
    fn test_spawn_unit() {
        let mut world = World::new();
        let mut commands = world.commands();

        let unit_id = UnitId::new(0, 1);
        let team_id = TeamId::new(0);
        let pos = FixedPos::new(10, 10);

        spawn_unit(&mut commands, UnitType::Tank, unit_id, team_id, pos);

        // Apply commands
        world.flush();

        // Verify entity was created with all components
        let mut query = world.query::<(&Unit, &Health, &FixedPos, &FixedVel, &AttackState, &Alive)>();
        let results: Vec<_> = query.iter(&world).collect();

        assert_eq!(results.len(), 1, "Should spawn exactly one unit");

        let (unit, health, unit_pos, vel, attack, _alive) = results[0];
        assert_eq!(unit.unit_type, UnitType::Tank);
        assert_eq!(unit.id, unit_id);
        assert_eq!(unit.team, team_id);
        assert_eq!(health.current, health.max);
        assert_eq!(*unit_pos, pos);
        assert_eq!(vel.dx, Vel::from_num(0));
        assert_eq!(vel.dy, Vel::from_num(0));
        assert_eq!(attack.cooldown_remaining, 0);
    }
}
