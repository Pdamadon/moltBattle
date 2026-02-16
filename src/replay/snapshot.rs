use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};
use crate::types::ids::UnitId;
use crate::components::unit::{Unit, Health, Alive, Dead, AttackState, MovementTarget};
use crate::components::objective::{ControlPoint, ResourceNode};
use crate::math::position::FixedPos;
use crate::resources::game_state::{MatchState, MatchPhase, WinReason};
use crate::simulation::tick::TickCounter;
use crate::replay::format::ReplayError;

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
    pub vp: [u32; 2],
    pub winner: Option<u8>,
    pub win_reason: Option<u8>, // 0=VpThreshold, 1=TimeLimit, 2=Forfeit, 3=Elimination, 4=Surrender
    pub owned_objectives: [u8; 2],
}

impl From<&MatchState> for MatchStateData {
    fn from(ms: &MatchState) -> Self {
        let phase = match ms.phase {
            MatchPhase::Setup => 0,
            MatchPhase::Running => 1,
            MatchPhase::Ended => 2,
        };

        let win_reason = ms.win_reason.map(|wr| match wr {
            WinReason::VpThreshold => 0,
            WinReason::TimeLimit => 1,
            WinReason::Forfeit => 2,
            WinReason::Elimination => 3,
            WinReason::Surrender => 4,
        });

        Self {
            phase,
            vp: ms.vp,
            winner: ms.winner,
            win_reason,
            owned_objectives: ms.owned_objectives,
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

/// Serializable representation of control point
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ControlPointData {
    pub id: u8,
    pub position: (usize, usize),
    pub owner: Option<u8>,
    pub capture_progress: i32,
    pub vp_accumulator: u32,
}

/// Serializable representation of resource node
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceNodeData {
    pub id: u8,
    pub position: (usize, usize),
    pub available: bool,
    pub respawn_timer: u32,
}

/// Complete serializable world state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldStateData {
    pub tick: u64,
    pub match_state: MatchStateData,
    pub units: Vec<UnitStateData>,
    pub control_points: Vec<ControlPointData>,
    pub resource_nodes: Vec<ResourceNodeData>,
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
            vp: [0, 0],
            winner: None,
            win_reason: None,
            owned_objectives: [0, 0],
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

    // Query and serialize control points (MUST be sorted for determinism)
    let mut control_points = Vec::new();
    let mut cp_query = world.query::<&ControlPoint>();

    for cp in cp_query.iter(world) {
        let cp_data = ControlPointData {
            id: cp.id.0,
            position: cp.position,
            owner: cp.owner,
            capture_progress: cp.capture_progress,
            vp_accumulator: cp.vp_accumulator,
        };

        control_points.push(cp_data);
    }

    // Sort control points by id for determinism
    control_points.sort_by_key(|cp| cp.id);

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

    WorldStateData {
        tick,
        match_state,
        units,
        control_points,
        resource_nodes,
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
