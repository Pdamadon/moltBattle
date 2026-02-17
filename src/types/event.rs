use crate::types::UnitId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LodLevel {
    Lod0 = 0,  // Full detail: every projectile, every damage tick (replay)
    Lod1 = 1,  // Medium: unit deaths, captures, significant state changes (viewer)
    Lod2 = 2,  // Summary: match start/end, VP milestones (API/summary)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GameEvent {
    // LOD0 events (fine-grained, for replay)
    UnitMoved {
        unit_id: UnitId,
        from: (u16, u16),
        to: (u16, u16),
    },
    ProjectileFired {
        attacker_id: UnitId,
        target_id: UnitId,
    },
    DamageDealt {
        attacker_id: UnitId,
        target_id: UnitId,
        damage: i32,
        remaining_hp: i32,
    },
    AttackMissed {
        attacker_id: UnitId,
        target_id: UnitId,
    },
    HealingApplied {
        unit_id: UnitId,
        amount: i32,
        new_hp: i32,
    },
    EnergyChanged {
        team: u8,
        delta: i32,
        new_total: i32,
    },
    CaptureProgressChanged {
        objective_id: u8,
        team: u8,
        progress: i32,
    },
    ChannelingStarted {
        unit_id: UnitId,
        node_id: u8,
    },
    ChannelingCompleted {
        unit_id: UnitId,
        node_id: u8,
        energy_gained: i32,
    },
    TacticUsed {
        unit_id: UnitId,
        tactic: u8,
        target_x: u16,
        target_y: u16,
    },
    MineralsDeposited {
        unit_id: UnitId,
        team: u8,
        amount: u32,
        new_total: i32,
    },
    GasDeposited {
        unit_id: UnitId,
        team: u8,
        amount: u32,
        new_total: i32,
    },
    HarvestStarted {
        unit_id: UnitId,
        target_pos: (u16, u16),
        is_gas: bool,
    },
    BuildingStarted {
        building_id: u16,
        building_type: String,
        team: u8,
        position: (u16, u16),
    },
    ConstructionProgress {
        building_id: u16,
        progress: u32,
        current_hp: i32,
    },
    SplashDamage {
        attacker_id: UnitId,
        epicenter: (u16, u16),
        targets_hit: u8,
        total_damage: i32,
    },
    AbilityActivated {
        unit_id: UnitId,
        ability: String,
    },
    SiegeModeToggled {
        unit_id: UnitId,
        entered: bool,
    },

    // LOD1 events (medium, for viewer)
    UnitDied {
        unit_id: UnitId,
        killer_id: Option<UnitId>,
    },
    UnitRespawned {
        unit_id: UnitId,
        pos: (u16, u16),
    },
    ObjectiveCaptured {
        objective_id: u8,
        team: u8,
    },
    ObjectiveNeutralized {
        objective_id: u8,
    },
    MineralPatchDepleted {
        position: (u16, u16),
    },
    WorkerReassigned {
        unit_id: UnitId,
        new_target_pos: (u16, u16),
    },
    BuildingComplete {
        building_id: u16,
        building_type: String,
        team: u8,
    },
    BuildingDestroyed {
        building_id: u16,
        building_type: String,
        team: u8,
        position: (u16, u16),
    },
    UnitProduced {
        unit_id: UnitId,
        unit_type: String,
        building_id: u16,
        team: u8,
        position: (u16, u16),
    },
    UpgradeComplete {
        team: u8,
        upgrade_type: String,
    },
    UnitUnderAttack {
        unit_id: UnitId,
        attacker_id: UnitId,
        pos: (u16, u16),
    },
    BuildingUnderAttack {
        building_id: u16,
        attacker_id: UnitId,
        pos: (u16, u16),
    },
    TargetLost {
        unit_id: UnitId,
        target_id: UnitId,
        pos: (u16, u16),
    },

    // LOD2 events (summary)
    MatchStarted {
        seed: u64,
        tick: u64,
    },
    MatchEnded {
        winner: Option<u8>,
        final_vp: [u32; 2],
        reason: u8, // 0=VP threshold, 1=time limit, 2=forfeit
    },
    VpMilestone {
        team: u8,
        vp: u32,
    },
}

impl GameEvent {
    pub fn lod_level(&self) -> LodLevel {
        match self {
            // LOD0 events
            GameEvent::UnitMoved { .. }
            | GameEvent::ProjectileFired { .. }
            | GameEvent::DamageDealt { .. }
            | GameEvent::AttackMissed { .. }
            | GameEvent::HealingApplied { .. }
            | GameEvent::EnergyChanged { .. }
            | GameEvent::CaptureProgressChanged { .. }
            | GameEvent::ChannelingStarted { .. }
            | GameEvent::ChannelingCompleted { .. }
            | GameEvent::TacticUsed { .. }
            | GameEvent::MineralsDeposited { .. }
            | GameEvent::GasDeposited { .. }
            | GameEvent::HarvestStarted { .. }
            | GameEvent::BuildingStarted { .. }
            | GameEvent::ConstructionProgress { .. }
            | GameEvent::SplashDamage { .. }
            | GameEvent::AbilityActivated { .. }
            | GameEvent::SiegeModeToggled { .. } => LodLevel::Lod0,

            // LOD1 events
            GameEvent::UnitDied { .. }
            | GameEvent::UnitRespawned { .. }
            | GameEvent::ObjectiveCaptured { .. }
            | GameEvent::ObjectiveNeutralized { .. }
            | GameEvent::MineralPatchDepleted { .. }
            | GameEvent::WorkerReassigned { .. }
            | GameEvent::BuildingComplete { .. }
            | GameEvent::BuildingDestroyed { .. }
            | GameEvent::UnitProduced { .. }
            | GameEvent::UpgradeComplete { .. }
            | GameEvent::UnitUnderAttack { .. }
            | GameEvent::BuildingUnderAttack { .. }
            | GameEvent::TargetLost { .. } => LodLevel::Lod1,

            // LOD2 events
            GameEvent::MatchStarted { .. }
            | GameEvent::MatchEnded { .. }
            | GameEvent::VpMilestone { .. } => LodLevel::Lod2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimestampedEvent {
    pub tick: u64,
    pub event: GameEvent,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lod_classification() {
        // LOD0 events
        assert_eq!(
            GameEvent::UnitMoved {
                unit_id: UnitId::new(0, 0),
                from: (0, 0),
                to: (1, 1)
            }
            .lod_level(),
            LodLevel::Lod0
        );
        assert_eq!(
            GameEvent::DamageDealt {
                attacker_id: UnitId::new(0, 0),
                target_id: UnitId::new(0, 1),
                damage: 10,
                remaining_hp: 90
            }
            .lod_level(),
            LodLevel::Lod0
        );

        // LOD1 events
        assert_eq!(
            GameEvent::UnitDied {
                unit_id: UnitId::new(0, 0),
                killer_id: Some(UnitId::new(0, 1))
            }
            .lod_level(),
            LodLevel::Lod1
        );
        assert_eq!(
            GameEvent::ObjectiveCaptured {
                objective_id: 0,
                team: 0
            }
            .lod_level(),
            LodLevel::Lod1
        );

        // LOD2 events
        assert_eq!(
            GameEvent::MatchStarted { seed: 42, tick: 0 }.lod_level(),
            LodLevel::Lod2
        );
        assert_eq!(
            GameEvent::MatchEnded {
                winner: Some(0),
                final_vp: [500, 300],
                reason: 0
            }
            .lod_level(),
            LodLevel::Lod2
        );
    }
}
