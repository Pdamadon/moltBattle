use crate::replay::format::{ReplayFile, ReplayError};
use crate::simulation::tick::Simulation;
use crate::server::orchestrator::apply_single_action;
use crate::replay::snapshot::hash_world_state;
use bevy_ecs::world::World;
use std::path::Path;

/// Replay player - loads and re-executes replay files
pub struct ReplayPlayer {
    replay: ReplayFile,
    sim: Simulation,
    current_tick: u64,
}

impl ReplayPlayer {
    /// Create new player from existing ReplayFile
    pub fn new(replay: ReplayFile) -> Self {
        let seed = replay.metadata.seed;
        let sim = Simulation::new_with_setup(seed);

        Self {
            replay,
            sim,
            current_tick: 0,
        }
    }

    /// Load replay from file and create player
    pub fn from_file(path: &Path) -> Result<Self, ReplayError> {
        let replay = ReplayFile::load(path)?;

        // Check version compatibility
        let replay_version = &replay.metadata.sim_version;
        let current_version = env!("CARGO_PKG_VERSION");
        if replay_version != current_version {
            return Err(ReplayError::SerializationError(
                format!("Version mismatch: replay is {}, current is {}", replay_version, current_version)
            ));
        }

        Ok(Self::new(replay))
    }

    /// Step forward one tick
    /// Returns true if more ticks available, false if replay ended
    pub fn step(&mut self) -> bool {
        // Check if replay has ended
        if self.current_tick >= self.replay.metadata.duration_ticks {
            return false;
        }

        // Find the TickFrame for current_tick
        let frame_opt = self.replay.frames.iter()
            .find(|f| f.tick == self.current_tick);

        if let Some(frame) = frame_opt {
            // Deserialize and apply team0 actions
            for action in &frame.team0_actions.to_actions() {
                apply_single_action(self.sim.world_mut(), 0, action);
            }

            // Deserialize and apply team1 actions
            for action in &frame.team1_actions.to_actions() {
                apply_single_action(self.sim.world_mut(), 1, action);
            }
        }

        // Run simulation tick
        self.sim.tick();

        // Increment current tick
        self.current_tick += 1;

        true
    }

    /// Run replay to completion
    pub fn run_to_end(&mut self) {
        while self.step() {
            // Continue until step returns false
        }
    }

    /// Seek to a specific tick
    pub fn seek(&mut self, target_tick: u64) -> Result<(), ReplayError> {
        // Clamp target to valid range
        let target_tick = target_tick.min(self.replay.metadata.duration_ticks);

        // No-op if already at target
        if target_tick == self.current_tick {
            return Ok(());
        }

        // Forward seeking - just step forward
        if target_tick > self.current_tick {
            while self.current_tick < target_tick {
                self.step();
            }
            return Ok(());
        }

        // Backward seeking - reset and replay from 0
        // (Snapshot-based optimization deferred to future version)
        let seed = self.replay.metadata.seed;
        self.sim = Simulation::new_with_setup(seed);
        self.current_tick = 0;

        // Replay to target
        while self.current_tick < target_tick {
            self.step();
        }

        Ok(())
    }

    /// Get current tick
    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    /// Get total duration in ticks
    pub fn duration_ticks(&self) -> u64 {
        self.replay.metadata.duration_ticks
    }

    /// Get read access to world
    pub fn world(&self) -> &World {
        self.sim.world()
    }

    /// Get write access to world
    pub fn world_mut(&mut self) -> &mut World {
        self.sim.world_mut()
    }

    /// Get final state hash (runs to end if not already there)
    pub fn final_state_hash(&mut self) -> [u8; 32] {
        // Run to end if not already there
        self.run_to_end();

        // Hash final world state
        hash_world_state(self.sim.world_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::format::{ActionBlob, ReplayHeader, ReplayMetadata, TickFrame};

    /// Helper: Create a test replay with N frames (empty actions)
    fn make_test_replay(num_ticks: u64, seed: u64) -> ReplayFile {
        let mut frames = Vec::new();
        for tick in 0..num_ticks {
            frames.push(TickFrame {
                tick,
                team0_actions: ActionBlob::from_actions(&[]),
                team1_actions: ActionBlob::from_actions(&[]),
            });
        }

        ReplayFile {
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
            snapshots: vec![],
        }
    }

    #[test]
    fn test_replay_player_step() {
        let replay = make_test_replay(10, 42);
        let mut player = ReplayPlayer::new(replay);

        // Step 10 times - should succeed
        for i in 0..10 {
            assert_eq!(player.current_tick(), i);
            assert!(player.step(), "Step {} should succeed", i);
        }

        // Now at tick 10 (end of replay)
        assert_eq!(player.current_tick(), 10);

        // Step 11 should return false (replay ended)
        assert!(!player.step(), "Step beyond duration should return false");
    }

    #[test]
    fn test_replay_player_run_to_end() {
        let replay = make_test_replay(50, 42);
        let mut player = ReplayPlayer::new(replay);

        player.run_to_end();

        assert_eq!(player.current_tick(), 50);
    }

    #[test]
    fn test_replay_player_seek_forward() {
        let replay = make_test_replay(20, 42);
        let mut player = ReplayPlayer::new(replay);

        // Seek from tick 0 to tick 5
        player.seek(5).expect("Seek should succeed");
        assert_eq!(player.current_tick(), 5);
    }

    #[test]
    fn test_replay_player_seek_backward() {
        let replay = make_test_replay(20, 42);
        let mut player = ReplayPlayer::new(replay);

        // Step to tick 10
        for _ in 0..10 {
            player.step();
        }
        assert_eq!(player.current_tick(), 10);

        // Seek back to tick 3
        player.seek(3).expect("Seek should succeed");
        assert_eq!(player.current_tick(), 3);
    }

    #[test]
    fn test_replay_player_seek_clamped() {
        let replay = make_test_replay(20, 42);
        let mut player = ReplayPlayer::new(replay);

        // Seek to tick 99999 (way beyond duration)
        player.seek(99999).expect("Seek should succeed");

        // Should be clamped to duration_ticks
        assert_eq!(player.current_tick(), 20);
    }

    #[test]
    fn test_replay_player_world_access() {
        let replay = make_test_replay(10, 42);
        let mut player = ReplayPlayer::new(replay);

        // Should have read/write access to world
        let _world_ref = player.world();
        let _world_mut = player.world_mut();

        // If we get here, world access works
    }

    #[test]
    fn test_replay_player_final_hash() {
        let replay = make_test_replay(10, 42);
        let mut player = ReplayPlayer::new(replay);

        // Get final hash (should run to end)
        let hash = player.final_state_hash();

        // Should be 32 bytes
        assert_eq!(hash.len(), 32);

        // Player should be at end
        assert_eq!(player.current_tick(), 10);
    }
}
