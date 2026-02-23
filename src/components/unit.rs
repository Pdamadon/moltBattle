use bevy_ecs::prelude::{Commands, Component, Entity};
use serde::{Deserialize, Serialize};

use crate::math::combat::{Dmg, Hp};
use crate::math::position::{FixedPos, FixedVel, Pos, Vel};
use crate::types::ids::{BuildingId, TeamId, UnitId};

/// Unit type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnitType {
    Worker,
    Marine,
    Marauder,
    Tank,
    Firebat,
    Scout,
    Disruptor,
    Sniper,
}

/// Armor class for damage calculation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArmorClass {
    Light,
    Armored,
    Structure,
}

/// Damage type for damage calculation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageType {
    Normal,
    Concussive,
    Explosive,
    Fire,
    Piercing,
}

/// Unit stat table (not a component - data lookup only)
pub struct UnitStats {
    pub max_health: Hp,
    pub move_speed: Vel,        // grid cells per tick (at 10Hz)
    pub attack_damage: Dmg,
    pub attack_range: Pos,      // in grid units (fixed-point for precision)
    pub attack_cooldown: u32,   // ticks between attacks
    pub vision_radius: u32,     // in grid cells (integer for fog-of-war grid)
    pub armor_value: i32,       // flat armor reduction
}

impl UnitType {
    /// Get stats for this unit type
    pub fn stats(&self) -> UnitStats {
        match self {
            UnitType::Worker => UnitStats {
                max_health: Hp::from_num(60),
                move_speed: Vel::from_num(0.2),
                attack_damage: Dmg::from_num(5),
                attack_range: Pos::from_num(1),
                attack_cooldown: 15,
                vision_radius: 5,
                armor_value: 0,
            },
            UnitType::Marine => UnitStats {
                max_health: Hp::from_num(85),
                move_speed: Vel::from_num(0.2),
                attack_damage: Dmg::from_num(8),
                attack_range: Pos::from_num(5),
                attack_cooldown: 11,
                vision_radius: 6,
                armor_value: 0,
            },
            UnitType::Marauder => UnitStats {
                max_health: Hp::from_num(175),
                move_speed: Vel::from_num(0.16),
                attack_damage: Dmg::from_num(20),
                attack_range: Pos::from_num(5),
                attack_cooldown: 15,
                vision_radius: 5,
                armor_value: 1,
            },
            UnitType::Tank => UnitStats {
                max_health: Hp::from_num(280),
                move_speed: Vel::from_num(0.125),
                attack_damage: Dmg::from_num(25),
                attack_range: Pos::from_num(4),
                attack_cooldown: 15,
                vision_radius: 5,
                armor_value: 1,
            },
            UnitType::Firebat => UnitStats {
                max_health: Hp::from_num(140),
                move_speed: Vel::from_num(0.18),
                attack_damage: Dmg::from_num(15),
                attack_range: Pos::from_num(2),
                attack_cooldown: 12,
                vision_radius: 5,
                armor_value: 0,
            },
            UnitType::Scout => UnitStats {
                max_health: Hp::from_num(70),
                move_speed: Vel::from_num(0.375),
                attack_damage: Dmg::from_num(6),
                attack_range: Pos::from_num(3),
                attack_cooldown: 8,
                vision_radius: 10,
                armor_value: 0,
            },
            UnitType::Disruptor => UnitStats {
                max_health: Hp::from_num(140),
                move_speed: Vel::from_num(0.14),
                attack_damage: Dmg::from_num(45),
                attack_range: Pos::from_num(6),
                attack_cooldown: 23,
                vision_radius: 5,
                armor_value: 0,
            },
            UnitType::Sniper => UnitStats {
                max_health: Hp::from_num(85),
                move_speed: Vel::from_num(0.14),
                attack_damage: Dmg::from_num(50),
                attack_range: Pos::from_num(9),
                attack_cooldown: 30,
                vision_radius: 8,
                armor_value: 0,
            },
        }
    }

    /// Get armor class for this unit type
    pub fn armor_class(&self) -> ArmorClass {
        match self {
            UnitType::Worker | UnitType::Marine | UnitType::Scout | UnitType::Disruptor | UnitType::Sniper => ArmorClass::Light,
            UnitType::Marauder | UnitType::Tank | UnitType::Firebat => ArmorClass::Armored,
        }
    }

    /// Get damage type for this unit type
    pub fn damage_type(&self) -> DamageType {
        match self {
            UnitType::Worker | UnitType::Marine | UnitType::Scout => DamageType::Normal,
            UnitType::Marauder => DamageType::Concussive,
            UnitType::Tank | UnitType::Disruptor => DamageType::Explosive,
            UnitType::Firebat => DamageType::Fire,
            UnitType::Sniper => DamageType::Piercing,
        }
    }

    /// Get balance config key for this unit type
    pub fn balance_key(&self) -> &'static str {
        match self {
            UnitType::Worker => "Worker",
            UnitType::Marine => "Marine",
            UnitType::Marauder => "Marauder",
            UnitType::Tank => "Tank",
            UnitType::Firebat => "Firebat",
            UnitType::Scout => "Scout",
            UnitType::Disruptor => "Disruptor",
            UnitType::Sniper => "Sniper",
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

/// Persistent attack target — unit will chase and attack this entity.
/// Inserted by apply_single_action when Attack has target_id or AttackBuilding is issued.
/// Managed by chase_target_system each tick.
#[derive(Component, Debug)]
pub enum AttackTarget {
    /// Actively chasing a visible enemy unit
    Unit {
        target_entity: Entity,
        target_unit_id: UnitId,
    },
    /// Actively chasing an enemy building
    Building {
        target_entity: Entity,
        target_building_id: BuildingId,
    },
    /// Target lost (left vision or died) — moving to last known position
    LostTarget {
        last_known_pos: (u16, u16),
        original_target_id: UnitId,
    },
}

/// Marker component for auto-attack hold-position behavior.
/// When present, chase_target_system removes AttackTarget instead of
/// pathfinding to chase when the target leaves attack range.
/// Inserted by auto_attack_system. Removed by agent Attack commands.
#[derive(Component)]
pub struct HoldPosition;

/// Alive marker component - removed on death
#[derive(Component)]
pub struct Alive;

/// Dead component - added on death with respawn countdown
#[derive(Component)]
pub struct Dead {
    pub respawn_timer: u32,
}

/// Debounce component for under-attack alert events.
/// Tracks the tick when the last alert was emitted for this entity.
/// Used by combat_system to throttle UnitUnderAttack/BuildingUnderAttack events
/// to at most once per 20 ticks (2 seconds at 10Hz).
#[derive(Component, Debug)]
pub struct LastAttackAlert {
    pub tick: u64,
}

/// Spawn a unit entity with all required components
/// Returns the entity ID for adding additional components
pub fn spawn_unit(
    commands: &mut Commands,
    unit_type: UnitType,
    id: UnitId,
    team: TeamId,
    pos: FixedPos,
) -> bevy_ecs::prelude::Entity {
    let stats = unit_type.stats();

    let entity = commands.spawn((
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
    )).id();

    // Add ability components based on unit type
    match unit_type {
        UnitType::Marine => {
            commands.entity(entity).insert(crate::components::abilities::StimPack {
                is_active: false,
                duration_remaining: 0,
                cooldown_remaining: 0,
                hp_cost: 10,
                attack_speed_bonus_pct: 50,
            });
        },
        UnitType::Tank => {
            commands.entity(entity).insert(crate::components::abilities::SiegeMode {
                is_active: false,
                is_transforming: false,
                transform_ticks_remaining: 0,
            });
        },
        UnitType::Scout => {
            commands.entity(entity).insert(crate::components::abilities::DetectorPing {
                cooldown_remaining: 0,
                ping_radius: 5,
                ping_duration: 30,
            });
            commands.entity(entity).insert(crate::components::abilities::Cloak {
                is_active: false,
                duration_remaining: 0,
                cooldown_remaining: 0,
            });
        },
        UnitType::Disruptor => {
            commands.entity(entity).insert(crate::components::abilities::DisruptionNova {
                cooldown_remaining: 0,
                nova_radius: 3,
                nova_damage: Dmg::from_num(60),
            });
        },
        UnitType::Marauder => {
            commands.entity(entity).insert(crate::components::abilities::ConcussiveShells {
                slow_duration: 15,
                slow_percent: 30,
            });
        },
        UnitType::Sniper => {
            commands.entity(entity).insert(crate::components::abilities::SniperSetup {
                setup_ticks_required: 15,
                setup_ticks_elapsed: 0,
                is_setup: false,
                headshot_bonus: Dmg::from_num(25),
            });
        },
        _ => {
            // Other unit types don't have special abilities
        }
    }

    entity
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

        let marine_stats = UnitType::Marine.stats();
        assert!(marine_stats.max_health > Hp::from_num(0));

        let disruptor_stats = UnitType::Disruptor.stats();
        assert!(disruptor_stats.max_health > Hp::from_num(0));

        let scout_stats = UnitType::Scout.stats();
        assert!(scout_stats.max_health > Hp::from_num(0));

        // Verify Worker has attack stats now
        let worker_stats = UnitType::Worker.stats();
        assert_eq!(worker_stats.attack_damage, Dmg::from_num(5));
        assert_eq!(worker_stats.attack_range, Pos::from_num(1));
        assert_eq!(worker_stats.attack_cooldown, 15);
    }

    #[test]
    fn test_tank_is_slowest() {
        let tank_speed = UnitType::Tank.stats().move_speed;
        let marine_speed = UnitType::Marine.stats().move_speed;
        let disruptor_speed = UnitType::Disruptor.stats().move_speed;
        let scout_speed = UnitType::Scout.stats().move_speed;
        let sniper_speed = UnitType::Sniper.stats().move_speed;

        assert!(tank_speed < marine_speed, "Tank should be slower than Marine");
        assert!(tank_speed < scout_speed, "Tank should be slower than Scout");
        // Tank (0.125) is slower than Disruptor/Sniper (0.14)
        assert!(tank_speed < disruptor_speed, "Tank should be slower than Disruptor");
        assert!(tank_speed < sniper_speed, "Tank should be slower than Sniper");
    }

    #[test]
    fn test_scout_has_best_vision() {
        let tank_vision = UnitType::Tank.stats().vision_radius;
        let marine_vision = UnitType::Marine.stats().vision_radius;
        let disruptor_vision = UnitType::Disruptor.stats().vision_radius;
        let scout_vision = UnitType::Scout.stats().vision_radius;
        let sniper_vision = UnitType::Sniper.stats().vision_radius;

        // Scout has vision=10, which is the best
        assert_eq!(scout_vision, 10);
        assert!(scout_vision > tank_vision, "Scout should have better vision than Tank");
        assert!(scout_vision > marine_vision, "Scout should have better vision than Marine");
        assert!(scout_vision > disruptor_vision, "Scout should have better vision than Disruptor");
        assert!(scout_vision > sniper_vision, "Scout should have better vision than Sniper");
    }

    #[test]
    fn test_armor_class() {
        // Light units
        assert_eq!(UnitType::Worker.armor_class(), ArmorClass::Light);
        assert_eq!(UnitType::Marine.armor_class(), ArmorClass::Light);
        assert_eq!(UnitType::Scout.armor_class(), ArmorClass::Light);
        assert_eq!(UnitType::Disruptor.armor_class(), ArmorClass::Light);
        assert_eq!(UnitType::Sniper.armor_class(), ArmorClass::Light);

        // Armored units
        assert_eq!(UnitType::Marauder.armor_class(), ArmorClass::Armored);
        assert_eq!(UnitType::Tank.armor_class(), ArmorClass::Armored);
        assert_eq!(UnitType::Firebat.armor_class(), ArmorClass::Armored);
    }

    #[test]
    fn test_damage_type() {
        // Normal damage
        assert_eq!(UnitType::Worker.damage_type(), DamageType::Normal);
        assert_eq!(UnitType::Marine.damage_type(), DamageType::Normal);
        assert_eq!(UnitType::Scout.damage_type(), DamageType::Normal);

        // Concussive
        assert_eq!(UnitType::Marauder.damage_type(), DamageType::Concussive);

        // Explosive
        assert_eq!(UnitType::Tank.damage_type(), DamageType::Explosive);
        assert_eq!(UnitType::Disruptor.damage_type(), DamageType::Explosive);

        // Fire
        assert_eq!(UnitType::Firebat.damage_type(), DamageType::Fire);

        // Piercing
        assert_eq!(UnitType::Sniper.damage_type(), DamageType::Piercing);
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
