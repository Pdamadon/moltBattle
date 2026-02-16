use serde::{Serialize, Deserialize};

/// Match lifecycle state machine
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchLifecycleState {
    /// Both agents connected, waiting to start
    Lobby,
    /// Countdown before match starts
    Countdown { seconds_remaining: u8 },
    /// Match is running
    Running,
    /// Match has ended
    Complete { winner: u8, reason: String },
}
