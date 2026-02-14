use serde::{Deserialize, Serialize};

/// World state snapshot at a specific tick
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub tick: u64,
    pub state_hash: [u8; 32],
    pub serialized_state: Vec<u8>,
}
