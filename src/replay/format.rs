use crate::server::protocol::UnitAction;
use crate::replay::snapshot::StateSnapshot;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;

/// Wrapper for Vec<UnitAction> that serializes to/from JSON bytes for postcard compatibility.
/// Postcard cannot handle serde internally-tagged enums (#[serde(tag = "type")]),
/// so we pre-serialize actions as JSON bytes for storage.
#[derive(Debug, Clone)]
pub struct ActionBlob(pub Vec<u8>);

impl ActionBlob {
    pub fn from_actions(actions: &[UnitAction]) -> Self {
        Self(serde_json::to_vec(actions).expect("action serialization should not fail"))
    }

    pub fn to_actions(&self) -> Vec<UnitAction> {
        if self.0.is_empty() {
            return vec![];
        }
        serde_json::from_slice(&self.0).expect("action deserialization should not fail")
    }
}

impl Serialize for ActionBlob {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ActionBlob {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<u8>::deserialize(deserializer).map(ActionBlob)
    }
}

/// Magic bytes for replay files: "MBRS" (MoltBots Replay System)
pub const REPLAY_MAGIC: [u8; 4] = *b"MBRS";

/// Current replay file format version
pub const CURRENT_FORMAT_VERSION: u16 = 2;

/// Snapshot interval (every 100 ticks = 10 seconds at 10Hz)
pub const SNAPSHOT_INTERVAL: u64 = 100;

/// Replay file header (written as raw bytes, not serialized with postcard)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayHeader {
    pub magic: [u8; 4],
    pub format_version: u16,
    pub compression: u8, // 0=none, 1=zstd
}

impl ReplayHeader {
    pub fn new() -> Self {
        Self {
            magic: REPLAY_MAGIC,
            format_version: CURRENT_FORMAT_VERSION,
            compression: 1, // zstd enabled by default
        }
    }
}

impl Default for ReplayHeader {
    fn default() -> Self {
        Self::new()
    }
}

/// Replay metadata (simulation configuration and match results)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayMetadata {
    pub sim_version: String,
    pub seed: u64,
    pub map_width: u16,
    pub map_height: u16,
    pub duration_ticks: u64,
    pub winner: Option<u8>,
    pub timestamp: u64,
    pub team_names: [String; 2],
}

/// Per-tick actions from both teams
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickFrame {
    pub tick: u64,
    pub team0_actions: ActionBlob,
    pub team1_actions: ActionBlob,
}

/// Complete replay file structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayFile {
    pub header: ReplayHeader,
    pub metadata: ReplayMetadata,
    pub frames: Vec<TickFrame>,
    pub snapshots: Vec<StateSnapshot>,
}

/// Replay error types
#[derive(Debug)]
pub enum ReplayError {
    InvalidMagic,
    UnsupportedVersion(u16),
    IoError(std::io::Error),
    SerializationError(String),
    CompressionError(String),
    CorruptedSnapshot { tick: u64 },
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplayError::InvalidMagic => write!(f, "Invalid replay file magic bytes"),
            ReplayError::UnsupportedVersion(v) => write!(f, "Unsupported replay format version: {}", v),
            ReplayError::IoError(e) => write!(f, "I/O error: {}", e),
            ReplayError::SerializationError(e) => write!(f, "Serialization error: {}", e),
            ReplayError::CompressionError(e) => write!(f, "Compression error: {}", e),
            ReplayError::CorruptedSnapshot { tick } => write!(f, "Corrupted snapshot at tick {}", tick),
        }
    }
}

impl std::error::Error for ReplayError {}

impl From<std::io::Error> for ReplayError {
    fn from(e: std::io::Error) -> Self {
        ReplayError::IoError(e)
    }
}

impl From<postcard::Error> for ReplayError {
    fn from(e: postcard::Error) -> Self {
        ReplayError::SerializationError(e.to_string())
    }
}

impl ReplayFile {
    /// Save replay to file with zstd compression
    pub fn save(&self, path: &Path) -> Result<(), ReplayError> {
        // Serialize the entire ReplayFile (including header) with postcard
        let serialized = postcard::to_allocvec(self)?;

        // Compress with zstd level 3
        let mut compressed = Vec::new();
        zstd::stream::copy_encode(&serialized[..], &mut compressed, 3)
            .map_err(|e| ReplayError::CompressionError(e.to_string()))?;

        // Write raw header (magic + version + compression flag) followed by compressed data
        let mut file = std::fs::File::create(path)?;
        file.write_all(&REPLAY_MAGIC)?;
        file.write_all(&CURRENT_FORMAT_VERSION.to_le_bytes())?;
        file.write_all(&[1u8])?; // compression=1 (zstd)
        file.write_all(&compressed)?;

        Ok(())
    }

    /// Load replay from file with zstd decompression
    pub fn load(path: &Path) -> Result<Self, ReplayError> {
        // Read entire file
        let mut file = std::fs::File::open(path)?;
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;

        // Validate minimum size (magic:4 + version:2 + compression:1 = 7 bytes)
        if data.len() < 7 {
            return Err(ReplayError::InvalidMagic);
        }

        // Validate magic bytes
        let magic: [u8; 4] = data[0..4].try_into().unwrap();
        if magic != REPLAY_MAGIC {
            return Err(ReplayError::InvalidMagic);
        }

        // Read format version
        let version = u16::from_le_bytes([data[4], data[5]]);
        if version != CURRENT_FORMAT_VERSION {
            return Err(ReplayError::UnsupportedVersion(version));
        }

        // Read compression flag
        let compression = data[6];

        // Get compressed data (everything after header)
        let compressed_data = &data[7..];

        // Decompress if needed
        let decompressed = if compression == 1 {
            let mut decompressed = Vec::new();
            zstd::stream::copy_decode(compressed_data, &mut decompressed)
                .map_err(|e| ReplayError::CompressionError(e.to_string()))?;
            decompressed
        } else {
            compressed_data.to_vec()
        };

        // Deserialize with postcard
        let replay: ReplayFile = postcard::from_bytes(&decompressed)?;

        Ok(replay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_replay_roundtrip() {
        // Create a sample replay file
        let replay = ReplayFile {
            header: ReplayHeader::new(),
            metadata: ReplayMetadata {
                sim_version: env!("CARGO_PKG_VERSION").to_string(),
                seed: 42,
                map_width: 64,
                map_height: 64,
                duration_ticks: 1000,
                winner: Some(0),
                timestamp: 1234567890,
                team_names: ["Team A".to_string(), "Team B".to_string()],
            },
            frames: vec![
                TickFrame {
                    tick: 0,
                    team0_actions: ActionBlob::from_actions(&[]),
                    team1_actions: ActionBlob::from_actions(&[]),
                },
                TickFrame {
                    tick: 1,
                    team0_actions: ActionBlob::from_actions(&[]),
                    team1_actions: ActionBlob::from_actions(&[]),
                },
            ],
            snapshots: vec![],
        };

        // Save to temp file
        let temp_dir = std::env::temp_dir();
        let temp_path = temp_dir.join("test_replay.mbrs");

        replay.save(&temp_path).expect("Failed to save replay");

        // Load it back
        let loaded = ReplayFile::load(&temp_path).expect("Failed to load replay");

        // Verify all fields match
        assert_eq!(loaded.metadata.seed, 42);
        assert_eq!(loaded.metadata.map_width, 64);
        assert_eq!(loaded.metadata.map_height, 64);
        assert_eq!(loaded.metadata.duration_ticks, 1000);
        assert_eq!(loaded.metadata.winner, Some(0));
        assert_eq!(loaded.frames.len(), 2);
        assert_eq!(loaded.frames[0].tick, 0);
        assert_eq!(loaded.frames[1].tick, 1);

        // Cleanup
        std::fs::remove_file(temp_path).ok();
    }

    #[test]
    fn test_invalid_magic() {
        // Write a file with invalid magic bytes
        let temp_dir = std::env::temp_dir();
        let temp_path = temp_dir.join("test_invalid_magic.mbrs");

        let mut file = std::fs::File::create(&temp_path).unwrap();
        file.write_all(b"XXXX").unwrap(); // Wrong magic
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&[1u8]).unwrap();

        // Try to load - should fail with InvalidMagic
        let result = ReplayFile::load(&temp_path);
        assert!(matches!(result, Err(ReplayError::InvalidMagic)));

        // Cleanup
        std::fs::remove_file(temp_path).ok();
    }

    #[test]
    fn test_format_version_check_future() {
        // Write a file with future version
        let temp_dir = std::env::temp_dir();
        let temp_path = temp_dir.join("test_future_version.mbrs");

        let mut file = std::fs::File::create(&temp_path).unwrap();
        file.write_all(&REPLAY_MAGIC).unwrap();
        file.write_all(&999u16.to_le_bytes()).unwrap(); // Version 999
        file.write_all(&[1u8]).unwrap();

        // Try to load - should fail with UnsupportedVersion
        let result = ReplayFile::load(&temp_path);
        assert!(matches!(result, Err(ReplayError::UnsupportedVersion(999))));

        // Cleanup
        std::fs::remove_file(temp_path).ok();
    }

    #[test]
    fn test_format_version_check_old() {
        // Write a file with old version 1 (no longer supported)
        let temp_dir = std::env::temp_dir();
        let temp_path = temp_dir.join("test_old_version.mbrs");

        let mut file = std::fs::File::create(&temp_path).unwrap();
        file.write_all(&REPLAY_MAGIC).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap(); // Version 1 (old)
        file.write_all(&[1u8]).unwrap();

        // Try to load - should fail with UnsupportedVersion (exact match required)
        let result = ReplayFile::load(&temp_path);
        assert!(matches!(result, Err(ReplayError::UnsupportedVersion(1))));

        // Cleanup
        std::fs::remove_file(temp_path).ok();
    }
}
