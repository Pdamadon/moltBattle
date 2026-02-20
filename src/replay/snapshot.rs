use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};
use crate::types::ids::UnitId;
use crate::components::unit::{Unit, Health, Alive, Dead, AttackState, MovementTarget};
use crate::components::objective::ResourceNode;
use crate::math::position::FixedPos;
use crate::resources::game_state::{MatchState, MatchPhase, WinReason};
use crate::simulation::tick::TickCounter;
use crate::replay::format::ReplayError;
use crate::resources::economy::TeamResources;
use crate::resources::upgrades::TeamUpgrades;
use crate::components::building::{Building, BuildingType, ConstructionState};
use crate::resources::events::EventLog;

/// World state snapshot at a specific tick
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub tick: u64,
    pub state_hash: [u8; 32],
    pub serialized_state: Vec<u8>,
}

/// Serializable representation of match state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchStateData {
    pub phase: u8, // 0=Setup, 1=Running, 2=Ended
    pub winner: Option<u8>,
    pub win_reason: Option<u8>, // 0=Forfeit, 1=Elimination, 2=Surrender, 3=Draw
}

impl From<&MatchState> for MatchStateData {
    fn from(ms: &MatchState) -> Self {
        let phase = match ms.phase {
            MatchPhase::Setup => 0,
            MatchPhase::Running => 1,
            MatchPhase::Ended => 2,
        };

        let win_reason = ms.win_reason.map(|wr| match wr {
            WinReason::Forfeit => 0,
            WinReason::Elimination => 1,
            WinReason::Surrender => 2,
            WinReason::Draw => 3,
        });

        Self {
            phase,
            winner: ms.winner,
            win_reason,
        }
    }
}

/// Serializable representation of unit state
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnitStateData {
    pub unit_id: UnitId,
    pub unit_type: u8, // 0=Worker, 1=Marine, 2=Marauder, 3=Tank, 4=Firebat, 5=Scout, 6=Disruptor, 7=Sniper
    pub team: u8,
    pub x: i32,
    pub y: i32,
    pub hp_current: i32,
    pub hp_max: i32,
    pub alive: bool,
    pub attack_cooldown: u32,
    pub respawn_timer: Option<u32>,
    pub movement_path: Option<Vec<(usize, usize)>>,
    pub movement_index: Option<usize>,
}

/// Serializable representation of resource node
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceNodeData {
    pub id: u8,
    pub position: (usize, usize),
    pub available: bool,
    pub respawn_timer: u32,
}

/// Per-team resource totals for a snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamResourceData {
    pub minerals: i32,
    pub gas: i32,
    pub supply_used: u32,
    pub supply_cap: u32,
}

/// Per-team upgrade state for a snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamUpgradeData {
    pub weapon_level: u8,
    pub armor_level: u8,
    pub unlocked_stim_pack: bool,
    pub unlocked_siege_mode: bool,
    pub unlocked_cloak: bool,
}

/// Serializable building state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildingStateData {
    pub building_id: u16,
    pub building_type: u8, // maps to BuildingType enum discriminant
    pub team: u8,
    pub position: (usize, usize),
    pub hp_current: i32,
    pub hp_max: i32,
    pub is_constructing: bool,
    pub construction_progress: u32,
}

/// Serializable event for snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotEventData {
    pub tick: u64,
    pub event: crate::types::event::GameEvent,
}

/// Complete serializable world state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldStateData {
    pub tick: u64,
    pub match_state: MatchStateData,
    pub units: Vec<UnitStateData>,
    pub resource_nodes: Vec<ResourceNodeData>,
    pub team_resources: [TeamResourceData; 2],
    pub team_upgrades: [TeamUpgradeData; 2],
    pub buildings: Vec<BuildingStateData>,
    pub events: Vec<SnapshotEventData>,
}

/// Serialize world state to WorldStateData (deterministic)
pub fn serialize_world_state(world: &mut World) -> WorldStateData {
    // Get tick counter
    let tick = world
        .get_resource::<TickCounter>()
        .map(|tc| tc.current)
        .unwrap_or(0);

    // Get match state
    let match_state = world
        .get_resource::<MatchState>()
        .map(|ms| MatchStateData::from(ms))
        .unwrap_or_else(|| MatchStateData {
            phase: 0,
            winner: None,
            win_reason: None,
        });

    // Query and serialize units (MUST be sorted for determinism)
    let mut units = Vec::new();
    let mut query = world.query::<(
        &Unit,
        &FixedPos,
        &Health,
        &AttackState,
        Option<&Alive>,
        Option<&Dead>,
        Option<&MovementTarget>,
    )>();

    for (unit, pos, health, attack, alive, dead, movement) in query.iter(world) {
        let unit_type_id = match unit.unit_type {
            crate::components::unit::UnitType::Worker => 0,
            crate::components::unit::UnitType::Marine => 1,
            crate::components::unit::UnitType::Marauder => 2,
            crate::components::unit::UnitType::Tank => 3,
            crate::components::unit::UnitType::Firebat => 4,
            crate::components::unit::UnitType::Scout => 5,
            crate::components::unit::UnitType::Disruptor => 6,
            crate::components::unit::UnitType::Sniper => 7,
        };

        let unit_data = UnitStateData {
            unit_id: unit.id,
            unit_type: unit_type_id,
            team: unit.team.0,
            x: pos.x.to_bits(),
            y: pos.y.to_bits(),
            hp_current: health.current.to_bits(),
            hp_max: health.max.to_bits(),
            alive: alive.is_some(),
            attack_cooldown: attack.cooldown_remaining,
            respawn_timer: dead.map(|d| d.respawn_timer),
            movement_path: movement.map(|m| m.path.clone()),
            movement_index: movement.map(|m| m.path_index),
        };

        units.push(unit_data);
    }

    // Sort units by UnitId for determinism
    units.sort_by_key(|u| u.unit_id);

    // Query and serialize resource nodes (MUST be sorted for determinism)
    let mut resource_nodes = Vec::new();
    let mut rn_query = world.query::<&ResourceNode>();

    for rn in rn_query.iter(world) {
        let rn_data = ResourceNodeData {
            id: rn.id.0,
            position: rn.position,
            available: rn.available,
            respawn_timer: rn.respawn_timer,
        };

        resource_nodes.push(rn_data);
    }

    // Sort resource nodes by id for determinism
    resource_nodes.sort_by_key(|rn| rn.id);

    // Query team resources
    let team_resources = world
        .get_resource::<TeamResources>()
        .map(|tr| {
            [
                TeamResourceData {
                    minerals: tr.get_minerals(0),
                    gas: tr.get_gas(0),
                    supply_used: tr.supply_used[0],
                    supply_cap: tr.supply_cap[0],
                },
                TeamResourceData {
                    minerals: tr.get_minerals(1),
                    gas: tr.get_gas(1),
                    supply_used: tr.supply_used[1],
                    supply_cap: tr.supply_cap[1],
                },
            ]
        })
        .unwrap_or_else(|| {
            [
                TeamResourceData { minerals: 0, gas: 0, supply_used: 0, supply_cap: 0 },
                TeamResourceData { minerals: 0, gas: 0, supply_used: 0, supply_cap: 0 },
            ]
        });

    // Query team upgrades
    let team_upgrades = world
        .get_resource::<TeamUpgrades>()
        .map(|tu| {
            [
                TeamUpgradeData {
                    weapon_level: tu.weapon_level[0],
                    armor_level: tu.armor_level[0],
                    unlocked_stim_pack: tu.unlocked_stim_pack[0],
                    unlocked_siege_mode: tu.unlocked_siege_mode[0],
                    unlocked_cloak: tu.unlocked_cloak[0],
                },
                TeamUpgradeData {
                    weapon_level: tu.weapon_level[1],
                    armor_level: tu.armor_level[1],
                    unlocked_stim_pack: tu.unlocked_stim_pack[1],
                    unlocked_siege_mode: tu.unlocked_siege_mode[1],
                    unlocked_cloak: tu.unlocked_cloak[1],
                },
            ]
        })
        .unwrap_or_else(|| {
            [
                TeamUpgradeData {
                    weapon_level: 0, armor_level: 0,
                    unlocked_stim_pack: false, unlocked_siege_mode: false, unlocked_cloak: false,
                },
                TeamUpgradeData {
                    weapon_level: 0, armor_level: 0,
                    unlocked_stim_pack: false, unlocked_siege_mode: false, unlocked_cloak: false,
                },
            ]
        });

    // Query and serialize buildings (MUST be sorted for determinism)
    let mut buildings = Vec::new();
    let mut bldg_query = world.query::<(&Building, &Health, Option<&FixedPos>, Option<&ConstructionState>)>();

    for (building, health, fixed_pos, construction) in bldg_query.iter(world) {
        let building_type_id = match building.building_type {
            BuildingType::TownHall => 0,
            BuildingType::Barracks => 1,
            BuildingType::Armory => 2,
            BuildingType::TechLab => 3,
            BuildingType::Refinery => 4,
            BuildingType::Turret => 5,
            BuildingType::SupplyDepot => 6,
            BuildingType::Watchtower => 7,
        };

        let position = if let Some(fp) = fixed_pos {
            // Convert FixedPos back to grid coordinates
            (fp.x.to_num::<usize>(), fp.y.to_num::<usize>())
        } else {
            building.position
        };

        let bldg_data = BuildingStateData {
            building_id: building.id.0,
            building_type: building_type_id,
            team: building.team.0,
            position,
            hp_current: health.current.to_bits(),
            hp_max: health.max.to_bits(),
            is_constructing: construction.is_some(),
            construction_progress: construction.map(|c| c.progress).unwrap_or(100),
        };

        buildings.push(bldg_data);
    }

    // Sort buildings by building_id for determinism
    buildings.sort_by_key(|b| b.building_id);

    // Query events from EventLog
    let events = world
        .get_resource::<EventLog>()
        .map(|log| {
            log.all_events()
                .iter()
                .map(|te| SnapshotEventData {
                    tick: te.tick,
                    event: te.event.clone(),
                })
                .collect()
        })
        .unwrap_or_else(Vec::new);

    WorldStateData {
        tick,
        match_state,
        units,
        resource_nodes,
        team_resources,
        team_upgrades,
        buildings,
        events,
    }
}

/// Hash world state with blake3 (deterministic)
pub fn hash_world_state(world: &mut World) -> [u8; 32] {
    // Serialize world state
    let world_data = serialize_world_state(world);

    // Serialize to bytes with postcard
    let bytes = postcard::to_allocvec(&world_data).expect("Failed to serialize world state");

    // Hash with blake3
    let hash = blake3::hash(&bytes);

    // Convert to [u8; 32]
    *hash.as_bytes()
}

/// Create a snapshot of the world state
pub fn create_snapshot(world: &mut World, tick: u64) -> StateSnapshot {
    // Serialize world state
    let world_data = serialize_world_state(world);

    // Serialize to bytes with postcard
    let serialized_state = postcard::to_allocvec(&world_data).expect("Failed to serialize world state");

    // Hash the serialized bytes
    let hash = blake3::hash(&serialized_state);
    let state_hash = *hash.as_bytes();

    StateSnapshot {
        tick,
        state_hash,
        serialized_state,
    }
}

/// Deserialize world state from bytes
pub fn deserialize_world_state(data: &[u8]) -> Result<WorldStateData, ReplayError> {
    postcard::from_bytes(data).map_err(|e| ReplayError::SerializationError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::tick::Simulation;

    #[test]
    fn test_hash_determinism() {
        // Create two identical simulations with same seed
        let mut sim1 = Simulation::new_with_setup(42);
        let mut sim2 = Simulation::new_with_setup(42);

        // Run 10 ticks on each
        for _ in 0..10 {
            sim1.tick();
            sim2.tick();
        }

        // Hash both worlds
        let hash1 = hash_world_state(sim1.world_mut());
        let hash2 = hash_world_state(sim2.world_mut());

        // Hashes must be identical (determinism!)
        assert_eq!(hash1, hash2, "Same seed and ticks must produce identical hash");
    }

    #[test]
    fn test_snapshot_roundtrip() {
        // Create a simulation
        let mut sim = Simulation::new_with_setup(42);

        // Run a few ticks
        for _ in 0..5 {
            sim.tick();
        }

        // Get tick before borrowing world
        let current_tick = sim.current_tick();

        // Create snapshot
        let snapshot = create_snapshot(sim.world_mut(), current_tick);

        // Verify fields
        assert_eq!(snapshot.tick, 5);
        assert_eq!(snapshot.state_hash.len(), 32);
        assert!(!snapshot.serialized_state.is_empty());

        // Deserialize and verify
        let world_data = deserialize_world_state(&snapshot.serialized_state).expect("Failed to deserialize");
        assert_eq!(world_data.tick, 5);
        assert!(!world_data.units.is_empty());
    }

    #[test]
    fn test_hash_changes_with_state() {
        // Create simulation
        let mut sim = Simulation::new_with_setup(42);

        // Hash at tick 0
        let hash_tick0 = hash_world_state(sim.world_mut());

        // Run one tick
        sim.tick();

        // Hash at tick 1
        let hash_tick1 = hash_world_state(sim.world_mut());

        // Hashes must differ (state changed)
        assert_ne!(hash_tick0, hash_tick1, "Hash must change when state changes");
    }

    #[test]
    fn test_unit_serialization() {
        // Create simulation with units
        let mut sim = Simulation::new_with_setup(42);

        // Serialize world state
        let world_data = serialize_world_state(sim.world_mut());

        // Should have units from setup (2 teams × (5 combat + 6 workers) = 22 units)
        assert_eq!(world_data.units.len(), 22, "Should have 22 units from setup (10 combat + 12 workers)");

        // Units should be sorted by UnitId
        for i in 1..world_data.units.len() {
            assert!(
                world_data.units[i - 1].unit_id <= world_data.units[i].unit_id,
                "Units must be sorted by UnitId"
            );
        }
    }
}
