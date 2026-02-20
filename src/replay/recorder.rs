use crate::replay::format::{ActionBlob, ReplayError, ReplayFile, ReplayHeader, ReplayMetadata, TickFrame, SNAPSHOT_INTERVAL};
use crate::replay::snapshot::{create_snapshot, StateSnapshot};
use crate::resources::game_state::MatchState;
use crate::server::protocol::UnitAction;
use bevy_ecs::world::World;
use std::path::PathBuf;
use std::time::SystemTime;

/// Replay recorder that captures actions and snapshots during match execution
pub struct ReplayRecorder {
    seed: u64,
    team_names: [String; 2],
    frames: Vec<TickFrame>,
    snapshots: Vec<StateSnapshot>,
    start_time: u64,
    output_path: Option<PathBuf>,
}

impl ReplayRecorder {
    /// Create a new replay recorder
    pub fn new(seed: u64, team_names: [String; 2], output_path: Option<PathBuf>) -> Self {
        let start_time = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        Self {
            seed,
            team_names,
            frames: Vec::new(),
            snapshots: Vec::new(),
            start_time,
            output_path,
        }
    }

    /// Record a single tick's actions and create snapshot if needed
    pub fn record_tick(
        &mut self,
        tick: u64,
        team0_actions: &[UnitAction],
        team1_actions: &[UnitAction],
        world: &mut World,
    ) {
        // Serialize actions to JSON bytes for postcard-compatible storage
        let frame = TickFrame {
            tick,
            team0_actions: ActionBlob::from_actions(team0_actions),
            team1_actions: ActionBlob::from_actions(team1_actions),
        };
        self.frames.push(frame);

        // Create snapshot at tick 0 (initial state)
        if tick == 0 {
            let snapshot = create_snapshot(world, tick);
            self.snapshots.push(snapshot);
        }

        // Create snapshot every SNAPSHOT_INTERVAL ticks
        if tick % SNAPSHOT_INTERVAL == 0 && tick > 0 {
            let snapshot = create_snapshot(world, tick);
            self.snapshots.push(snapshot);
        }
    }

    /// Finish recording and save replay file
    /// Returns the saved path (if any) and the in-memory ReplayFile for downstream use (e.g. auto-export).
    pub fn finish(mut self, world: &mut World) -> Result<(Option<PathBuf>, ReplayFile), ReplayError> {
        // Create final snapshot at match end
        let current_tick = self.frames.last().map(|f| f.tick).unwrap_or(0);
        let final_snapshot = create_snapshot(world, current_tick);
        self.snapshots.push(final_snapshot);

        // Build ReplayFile
        let replay_file = self.build_replay_file(world)?;

        // Save to disk if output_path is provided
        let saved_path = if let Some(ref path) = self.output_path {
            replay_file.save(path)?;
            Some(path.clone())
        } else {
            None
        };

        Ok((saved_path, replay_file))
    }

    /// Finish recording and return ReplayFile without saving to disk (for testing)
    pub fn finish_to_replay(mut self, world: &mut World) -> Result<ReplayFile, ReplayError> {
        // Create final snapshot at match end
        let current_tick = self.frames.last().map(|f| f.tick).unwrap_or(0);
        let final_snapshot = create_snapshot(world, current_tick);
        self.snapshots.push(final_snapshot);

        // Build and return ReplayFile
        self.build_replay_file(world)
    }

    /// Build ReplayFile from captured data
    fn build_replay_file(&self, world: &mut World) -> Result<ReplayFile, ReplayError> {
        // Extract match state data
        let match_state = world
            .get_resource::<MatchState>()
            .ok_or_else(|| ReplayError::SerializationError("MatchState resource not found".to_string()))?;

        let duration_ticks = self.frames.last().map(|f| f.tick).unwrap_or(0);

        let metadata = ReplayMetadata {
            sim_version: env!("CARGO_PKG_VERSION").to_string(),
            seed: self.seed,
            map_width: 64,
            map_height: 64,
            duration_ticks,
            winner: match_state.winner,
            timestamp: self.start_time,
            team_names: self.team_names.clone(),
        };

        Ok(ReplayFile {
            header: ReplayHeader::new(),
            metadata,
            frames: self.frames.clone(),
            snapshots: self.snapshots.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::tick::Simulation;

    #[test]
    fn test_recorder_captures_frames() {
        let mut sim = Simulation::new_with_setup(42);
        let mut recorder = ReplayRecorder::new(
            42,
            ["Team A".to_string(), "Team B".to_string()],
            None,
        );

        // Record 5 ticks with empty actions
        for tick in 0..5 {
            recorder.record_tick(tick, &[], &[], sim.world_mut());
        }

        // Verify frame count
        assert_eq!(recorder.frames.len(), 5, "Should have 5 frames recorded");

        // Verify tick sequence
        for (i, frame) in recorder.frames.iter().enumerate() {
            assert_eq!(frame.tick, i as u64, "Frame tick should match index");
        }
    }

    #[test]
    fn test_recorder_creates_snapshots() {
        let mut sim = Simulation::new_with_setup(42);
        let mut recorder = ReplayRecorder::new(
            42,
            ["Team A".to_string(), "Team B".to_string()],
            None,
        );

        // Record 200 ticks (should create snapshots at 0, 100, 200)
        for tick in 0..=200 {
            recorder.record_tick(tick, &[], &[], sim.world_mut());
            sim.tick();
        }

        // Should have 3 snapshots from recording (0, 100, 200)
        // Note: finish() adds final snapshot, but we haven't called it yet
        assert_eq!(
            recorder.snapshots.len(),
            3,
            "Should have snapshots at tick 0, 100, 200"
        );

        // Verify snapshot ticks
        assert_eq!(recorder.snapshots[0].tick, 0, "First snapshot at tick 0");
        assert_eq!(recorder.snapshots[1].tick, 100, "Second snapshot at tick 100");
        assert_eq!(recorder.snapshots[2].tick, 200, "Third snapshot at tick 200");
    }

    #[test]
    fn test_recorder_finish_builds_replay() {
        let mut sim = Simulation::new_with_setup(42);
        let mut recorder = ReplayRecorder::new(
            42,
            ["Team A".to_string(), "Team B".to_string()],
            None,
        );

        // Record some ticks
        for tick in 0..10 {
            recorder.record_tick(tick, &[], &[], sim.world_mut());
            sim.tick();
        }

        // Finish and get replay file
        let replay = recorder
            .finish_to_replay(sim.world_mut())
            .expect("Failed to build replay");

        // Verify metadata
        assert_eq!(replay.metadata.seed, 42, "Seed should match");
        assert_eq!(replay.metadata.map_width, 64, "Map width should be 64");
        assert_eq!(replay.metadata.map_height, 64, "Map height should be 64");
        assert_eq!(
            replay.metadata.duration_ticks, 9,
            "Duration should be last tick (9)"
        );
        assert_eq!(
            replay.metadata.team_names,
            ["Team A".to_string(), "Team B".to_string()],
            "Team names should match"
        );

        // Verify frames
        assert_eq!(replay.frames.len(), 10, "Should have 10 frames");

        // Verify snapshots (tick 0 + final)
        assert_eq!(
            replay.snapshots.len(),
            2,
            "Should have 2 snapshots (initial + final)"
        );
    }

    #[test]
    fn test_recorder_saves_to_disk() {
        let mut sim = Simulation::new_with_setup(42);

        // Create temp file path
        let temp_dir = std::env::temp_dir();
        let temp_path = temp_dir.join("test_recorder_output.mbreplay");

        let mut recorder = ReplayRecorder::new(
            42,
            ["Team A".to_string(), "Team B".to_string()],
            Some(temp_path.clone()),
        );

        // Record some ticks
        for tick in 0..5 {
            recorder.record_tick(tick, &[], &[], sim.world_mut());
            sim.tick();
        }

        // Finish and save
        let (saved_path, _replay_file) = recorder
            .finish(sim.world_mut())
            .expect("Failed to save replay");

        // Verify file was saved
        assert_eq!(saved_path, Some(temp_path.clone()), "Should return saved path");
        assert!(temp_path.exists(), "Replay file should exist on disk");

        // Verify we can load it back
        let loaded = ReplayFile::load(&temp_path).expect("Failed to load replay");
        assert_eq!(loaded.metadata.seed, 42, "Loaded replay should have correct seed");
        assert_eq!(loaded.frames.len(), 5, "Loaded replay should have 5 frames");

        // Cleanup
        std::fs::remove_file(temp_path).ok();
    }

    #[test]
    fn test_recorder_without_output_path() {
        let mut sim = Simulation::new_with_setup(42);
        let mut recorder = ReplayRecorder::new(
            42,
            ["Team A".to_string(), "Team B".to_string()],
            None, // No output path
        );

        // Record some ticks
        for tick in 0..5 {
            recorder.record_tick(tick, &[], &[], sim.world_mut());
            sim.tick();
        }

        // Finish without saving
        let (saved_path, _replay_file) = recorder
            .finish(sim.world_mut())
            .expect("Failed to finish recording");

        // Should return None (no file saved)
        assert_eq!(saved_path, None, "Should return None when no output path");
    }
}
