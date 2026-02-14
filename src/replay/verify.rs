use crate::replay::format::{ReplayFile, ReplayError};
use crate::replay::player::ReplayPlayer;
use crate::replay::snapshot::hash_world_state;
use std::path::Path;

/// Result of replay verification
#[derive(Debug, Clone)]
pub struct VerificationResult {
    pub deterministic: bool,
    pub original_hash: [u8; 32],
    pub replayed_hash: [u8; 32],
    pub snapshot_checks: Vec<SnapshotCheck>,
    pub ticks_replayed: u64,
}

/// Per-snapshot verification check
#[derive(Debug, Clone)]
pub struct SnapshotCheck {
    pub tick: u64,
    pub expected_hash: [u8; 32],
    pub actual_hash: [u8; 32],
    pub passed: bool,
}

/// Verify a replay by re-executing and comparing state hashes
pub fn verify_replay(replay: &ReplayFile) -> Result<VerificationResult, ReplayError> {
    // Create player from replay (clone since player consumes)
    let mut player = ReplayPlayer::new(replay.clone());

    let mut snapshot_checks = Vec::new();

    // Verify each snapshot
    for snapshot in &replay.snapshots {
        // Step to snapshot tick
        while player.current_tick() < snapshot.tick {
            if !player.step() {
                break;
            }
        }

        // Hash world state at this tick
        let actual_hash = hash_world_state(player.world_mut());

        // Compare with expected hash from snapshot
        let passed = actual_hash == snapshot.state_hash;

        snapshot_checks.push(SnapshotCheck {
            tick: snapshot.tick,
            expected_hash: snapshot.state_hash,
            actual_hash,
            passed,
        });
    }

    // Run to end if not already there
    player.run_to_end();

    // Get final hash
    let replayed_hash = hash_world_state(player.world_mut());

    // Original hash is the last snapshot hash (if it exists and is at final tick)
    let original_hash = if let Some(last_snapshot) = replay.snapshots.last() {
        if last_snapshot.tick == replay.metadata.duration_ticks {
            last_snapshot.state_hash
        } else {
            // If last snapshot isn't at final tick, use replayed hash as original
            replayed_hash
        }
    } else {
        // No snapshots - use replayed hash as original
        replayed_hash
    };

    // Deterministic if all snapshot checks passed
    let deterministic = snapshot_checks.iter().all(|check| check.passed);

    Ok(VerificationResult {
        deterministic,
        original_hash,
        replayed_hash,
        snapshot_checks,
        ticks_replayed: player.current_tick(),
    })
}

/// Verify a replay file from disk
pub fn verify_replay_file(path: &Path) -> Result<VerificationResult, ReplayError> {
    let replay = ReplayFile::load(path)?;
    verify_replay(&replay)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::format::{ActionBlob, ReplayHeader, ReplayMetadata, TickFrame};
    use crate::replay::snapshot::{create_snapshot, StateSnapshot};
    use crate::simulation::tick::Simulation;

    /// Helper: Create a replay from a real simulation run
    fn make_replay_from_sim(num_ticks: u64, seed: u64) -> (ReplayFile, Vec<[u8; 32]>) {
        let mut sim = Simulation::new_with_setup(seed);
        let mut frames = Vec::new();
        let mut snapshots = Vec::new();
        let mut snapshot_hashes = Vec::new();

        // Snapshot at tick 0
        let snapshot0 = create_snapshot(sim.world_mut(), 0);
        snapshot_hashes.push(snapshot0.state_hash);
        snapshots.push(snapshot0);

        for tick in 0..num_ticks {
            // Create empty frame
            frames.push(TickFrame {
                tick,
                team0_actions: ActionBlob::from_actions(&[]),
                team1_actions: ActionBlob::from_actions(&[]),
            });

            // Run simulation tick
            sim.tick();

            // Snapshot every 100 ticks
            if (tick + 1) % 100 == 0 || tick + 1 == num_ticks {
                let snapshot = create_snapshot(sim.world_mut(), tick + 1);
                snapshot_hashes.push(snapshot.state_hash);
                snapshots.push(snapshot);
            }
        }

        let replay = ReplayFile {
            header: ReplayHeader::new(),
            metadata: ReplayMetadata {
                sim_version: env!("CARGO_PKG_VERSION").to_string(),
                seed,
                map_width: 64,
                map_height: 64,
                duration_ticks: num_ticks,
                winner: None,
                final_vp: [0, 0],
                timestamp: 0,
                team_names: ["Team0".to_string(), "Team1".to_string()],
            },
            frames,
            snapshots,
        };

        (replay, snapshot_hashes)
    }

    #[test]
    fn test_verify_deterministic() {
        // Create replay from real simulation run (200 ticks)
        let (replay, _hashes) = make_replay_from_sim(200, 42);

        // Verify it
        let result = verify_replay(&replay).expect("Verification should succeed");

        // Should be deterministic
        assert!(result.deterministic, "Replay should be deterministic");
        assert_eq!(result.ticks_replayed, 200);

        // All snapshot checks should pass
        for check in &result.snapshot_checks {
            assert!(check.passed, "Snapshot at tick {} should pass", check.tick);
        }
    }

    #[test]
    fn test_verify_detects_tampered_hash() {
        // Create replay from real simulation run
        let (mut replay, _hashes) = make_replay_from_sim(200, 42);

        // Tamper with one snapshot hash
        if let Some(snapshot) = replay.snapshots.get_mut(1) {
            snapshot.state_hash = [0xFF; 32]; // Corrupt hash
        }

        // Verify it
        let result = verify_replay(&replay).expect("Verification should succeed");

        // Should NOT be deterministic
        assert!(!result.deterministic, "Tampered replay should fail verification");

        // Check which snapshot failed
        let failed_checks: Vec<_> = result.snapshot_checks.iter()
            .filter(|check| !check.passed)
            .collect();

        assert!(!failed_checks.is_empty(), "Should have at least one failed check");
    }

    #[test]
    fn test_verify_empty_replay() {
        // Create a minimal replay with 0 frames
        let replay = ReplayFile {
            header: ReplayHeader::new(),
            metadata: ReplayMetadata {
                sim_version: env!("CARGO_PKG_VERSION").to_string(),
                seed: 42,
                map_width: 64,
                map_height: 64,
                duration_ticks: 0,
                winner: None,
                final_vp: [0, 0],
                timestamp: 0,
                team_names: ["Team0".to_string(), "Team1".to_string()],
            },
            frames: vec![],
            snapshots: vec![],
        };

        // Should verify successfully (trivially deterministic)
        let result = verify_replay(&replay).expect("Empty replay should verify");

        assert!(result.deterministic);
        assert_eq!(result.ticks_replayed, 0);
    }

    #[test]
    fn test_full_roundtrip_determinism() {
        // Create first simulation
        let mut sim1 = Simulation::new_with_setup(42);

        // Run 500 ticks
        for _ in 0..500 {
            sim1.tick();
        }

        // Hash final state
        let hash1 = hash_world_state(sim1.world_mut());

        // Create second simulation with same seed
        let mut sim2 = Simulation::new_with_setup(42);

        // Run 500 ticks
        for _ in 0..500 {
            sim2.tick();
        }

        // Hash final state
        let hash2 = hash_world_state(sim2.world_mut());

        // Both hashes MUST match (determinism!)
        assert_eq!(hash1, hash2, "Same seed + same ticks must produce identical hash");

        // Now create a replay and verify it
        let (replay, _hashes) = make_replay_from_sim(500, 42);
        let result = verify_replay(&replay).expect("Replay verification should succeed");

        assert!(result.deterministic, "Replay verification must pass");
        assert_eq!(result.replayed_hash, hash1, "Replayed hash must match original");
    }
}
