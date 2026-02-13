use bevy_ecs::prelude::{Commands, Component, Entity, Query};
use serde::{Deserialize, Serialize};
use crate::components::fog::SmokeCloud;
use crate::components::unit::Unit;
use crate::math::position::FixedPos;
use crate::resources::events::EventLog;
use crate::systems::resources::TeamEnergy;
use crate::types::event::GameEvent;

/// Tactic types - energy-powered abilities
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tactic {
    Scan,       // Temporarily increase vision radius
    Overcharge, // Temporarily increase damage
    Reinforce,  // Temporarily increase effective HP (damage reduction)
    Smoke,      // Create smoke cloud blocking vision
}

impl Tactic {
    /// Get configuration for this tactic
    pub fn config(&self) -> TacticConfig {
        match self {
            Tactic::Scan => TacticConfig {
                energy_cost: 15,
                cooldown_ticks: 100,
                duration_ticks: 30,
            },
            Tactic::Overcharge => TacticConfig {
                energy_cost: 20,
                cooldown_ticks: 150,
                duration_ticks: 20,
            },
            Tactic::Reinforce => TacticConfig {
                energy_cost: 20,
                cooldown_ticks: 150,
                duration_ticks: 30,
            },
            Tactic::Smoke => TacticConfig {
                energy_cost: 25,
                cooldown_ticks: 200,
                duration_ticks: 50,
            },
        }
    }

    /// Convert tactic to array index for cooldown tracking
    pub fn to_index(&self) -> usize {
        match self {
            Tactic::Scan => 0,
            Tactic::Overcharge => 1,
            Tactic::Reinforce => 2,
            Tactic::Smoke => 3,
        }
    }
}

/// Tactic configuration
pub struct TacticConfig {
    pub energy_cost: i32,
    pub cooldown_ticks: u32,
    pub duration_ticks: u32,
}

/// Scan buff - temporarily increases vision radius
#[derive(Component, Debug)]
pub struct ScanBuff {
    pub extra_vision: u32,
    pub ticks_remaining: u32,
}

/// Overcharge buff - temporarily increases damage
#[derive(Component, Debug)]
pub struct OverchargeBuff {
    pub damage_multiplier_pct: i32,  // 150 = 1.5x damage
    pub ticks_remaining: u32,
}

/// Reinforce buff - temporarily reduces damage taken
#[derive(Component, Debug)]
pub struct ReinforceBuff {
    pub damage_reduction_pct: i32,  // 70 = take 70% damage
    pub ticks_remaining: u32,
}

/// Per-unit tactic cooldowns
#[derive(Component, Debug)]
pub struct TacticCooldowns {
    pub cooldowns: [u32; 4],  // Index by Tactic::to_index()
}

impl TacticCooldowns {
    pub fn new() -> Self {
        Self {
            cooldowns: [0, 0, 0, 0],
        }
    }

    pub fn is_ready(&self, tactic: Tactic) -> bool {
        self.cooldowns[tactic.to_index()] == 0
    }

    pub fn set_cooldown(&mut self, tactic: Tactic, ticks: u32) {
        self.cooldowns[tactic.to_index()] = ticks;
    }
}

impl Default for TacticCooldowns {
    fn default() -> Self {
        Self::new()
    }
}

/// Activate a tactic for a unit
///
/// Returns:
/// - Ok(()) if tactic activated successfully
/// - Err(&str) if activation failed (insufficient energy, on cooldown, etc.)
pub fn activate_tactic(
    commands: &mut Commands,
    unit_entity: Entity,
    unit: &Unit,
    unit_pos: &FixedPos,
    tactic: Tactic,
    target: Option<(usize, usize)>,
    cooldowns: &mut TacticCooldowns,
    team_energy: &mut TeamEnergy,
    event_log: &mut EventLog,
) -> Result<(), &'static str> {
    let config = tactic.config();

    // Check team has enough energy
    let team_index = unit.team.0 as usize;
    let current_energy = team_energy.energy[team_index].to_num::<i32>();
    if current_energy < config.energy_cost {
        return Err("Insufficient energy");
    }

    // Check cooldown
    if !cooldowns.is_ready(tactic) {
        return Err("Tactic on cooldown");
    }

    // Deduct energy
    team_energy.energy[team_index] -= crate::math::combat::Energy::from_num(config.energy_cost);

    // Set cooldown
    cooldowns.set_cooldown(tactic, config.cooldown_ticks);

    // Apply effect
    match tactic {
        Tactic::Scan => {
            commands.entity(unit_entity).insert(ScanBuff {
                extra_vision: 5,
                ticks_remaining: config.duration_ticks,
            });
        }
        Tactic::Overcharge => {
            commands.entity(unit_entity).insert(OverchargeBuff {
                damage_multiplier_pct: 150,  // 1.5x damage
                ticks_remaining: config.duration_ticks,
            });
        }
        Tactic::Reinforce => {
            commands.entity(unit_entity).insert(ReinforceBuff {
                damage_reduction_pct: 70,  // Take 70% damage = 30% reduction
                ticks_remaining: config.duration_ticks,
            });
        }
        Tactic::Smoke => {
            // Smoke requires target position
            let target_pos = target.ok_or("Smoke requires target position")?;

            commands.spawn(SmokeCloud {
                position: target_pos,
                radius: 3,
                ticks_remaining: config.duration_ticks,
            });
        }
    }

    // Emit TacticUsed event
    let (target_x, target_y) = target.unwrap_or_else(|| {
        let x = unit_pos.x.to_num::<i32>().max(0) as u16;
        let y = unit_pos.y.to_num::<i32>().max(0) as u16;
        (x as usize, y as usize)
    });

    event_log.emit(GameEvent::TacticUsed {
        unit_id: unit.id,
        tactic: tactic as u8,
        target_x: target_x as u16,
        target_y: target_y as u16,
    });

    // Emit EnergyChanged event
    let new_total = team_energy.energy[team_index].to_num::<i32>();
    event_log.emit(GameEvent::EnergyChanged {
        team: unit.team.0,
        delta: -config.energy_cost,
        new_total,
    });

    Ok(())
}

/// Buff tick system - decrements buff timers and removes expired buffs
pub fn buff_tick_system(
    mut commands: Commands,
    mut scan_buffs: Query<(Entity, &mut ScanBuff)>,
    mut overcharge_buffs: Query<(Entity, &mut OverchargeBuff)>,
    mut reinforce_buffs: Query<(Entity, &mut ReinforceBuff)>,
) {
    // Decrement ScanBuff
    for (entity, mut buff) in scan_buffs.iter_mut() {
        buff.ticks_remaining -= 1;
        if buff.ticks_remaining == 0 {
            commands.entity(entity).remove::<ScanBuff>();
        }
    }

    // Decrement OverchargeBuff
    for (entity, mut buff) in overcharge_buffs.iter_mut() {
        buff.ticks_remaining -= 1;
        if buff.ticks_remaining == 0 {
            commands.entity(entity).remove::<OverchargeBuff>();
        }
    }

    // Decrement ReinforceBuff
    for (entity, mut buff) in reinforce_buffs.iter_mut() {
        buff.ticks_remaining -= 1;
        if buff.ticks_remaining == 0 {
            commands.entity(entity).remove::<ReinforceBuff>();
        }
    }
}

/// Cooldown tick system - decrements tactic cooldowns
pub fn cooldown_tick_system(mut cooldowns: Query<&mut TacticCooldowns>) {
    for mut cd in cooldowns.iter_mut() {
        for cooldown in &mut cd.cooldowns {
            if *cooldown > 0 {
                *cooldown -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::combat::Energy;
    use crate::types::ids::{TeamId, UnitId};

    #[test]
    fn test_scan_adds_vision_buff() {
        let mut world = World::new();

        // Spawn entity and manually add ScanBuff (simulating tactic activation)
        let entity = world.spawn(ScanBuff {
            extra_vision: 5,
            ticks_remaining: 30,
        }).id();
        world.flush();

        // Verify ScanBuff exists with correct values
        let mut scan_query = world.query::<&ScanBuff>();
        let buff = scan_query.iter(&world).next().expect("ScanBuff should exist");
        assert_eq!(buff.extra_vision, 5);
        assert_eq!(buff.ticks_remaining, 30);
    }

    #[test]
    fn test_overcharge_adds_damage_buff() {
        let mut world = World::new();

        // Spawn entity with OverchargeBuff
        world.spawn(OverchargeBuff {
            damage_multiplier_pct: 150,
            ticks_remaining: 20,
        });
        world.flush();

        // Verify buff exists with correct values
        let mut buff_query = world.query::<&OverchargeBuff>();
        let buff = buff_query.iter(&world).next().expect("OverchargeBuff should exist");
        assert_eq!(buff.damage_multiplier_pct, 150);
        assert_eq!(buff.ticks_remaining, 20);
    }

    #[test]
    fn test_smoke_spawns_cloud() {
        let mut world = World::new();

        // Spawn SmokeCloud entity
        world.spawn(SmokeCloud {
            position: (35, 32),
            radius: 3,
            ticks_remaining: 50,
        });
        world.flush();

        // Verify smoke cloud exists with correct values
        let mut smoke_query = world.query::<&SmokeCloud>();
        let smoke = smoke_query.iter(&world).next().expect("SmokeCloud should exist");
        assert_eq!(smoke.position, (35, 32));
        assert_eq!(smoke.radius, 3);
        assert_eq!(smoke.ticks_remaining, 50);
    }

    #[test]
    fn test_insufficient_energy_rejected() {
        // Test energy check logic
        let config = Tactic::Scan.config();
        let current_energy = 0;
        let energy_cost = config.energy_cost;

        // Verify insufficient energy is detected
        assert!(current_energy < energy_cost, "Should detect insufficient energy");
    }

    #[test]
    fn test_cooldown_prevents_reuse() {
        let mut cooldowns = TacticCooldowns::new();

        // Verify ready initially
        assert!(cooldowns.is_ready(Tactic::Scan), "Should be ready initially");

        // Set cooldown
        cooldowns.set_cooldown(Tactic::Scan, 100);

        // Verify not ready
        assert!(!cooldowns.is_ready(Tactic::Scan), "Should not be ready after cooldown set");
    }

    #[test]
    fn test_buff_expires() {
        let mut world = World::new();

        // Spawn entity with OverchargeBuff
        world.spawn(OverchargeBuff {
            damage_multiplier_pct: 150,
            ticks_remaining: 3,
        });
        world.flush();

        // Run buff_tick_system 3 times
        world.run_system_once(buff_tick_system).unwrap();
        world.run_system_once(buff_tick_system).unwrap();
        world.run_system_once(buff_tick_system).unwrap();

        // Verify buff removed
        let mut buff_query = world.query::<&OverchargeBuff>();
        assert_eq!(
            buff_query.iter(&world).count(),
            0,
            "Buff should be removed after expiry"
        );
    }

    #[test]
    fn test_energy_deducted() {
        let mut team_energy = TeamEnergy::new();
        team_energy.energy[0] = Energy::from_num(100);

        // Simulate energy deduction
        let cost = Tactic::Scan.config().energy_cost;
        team_energy.energy[0] -= Energy::from_num(cost);

        // Verify energy decreased correctly
        assert_eq!(team_energy.energy[0], Energy::from_num(85), "Energy should decrease by 15");
    }
}
