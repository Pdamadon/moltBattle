use bevy_ecs::prelude::Component;
use serde::{Deserialize, Serialize};

/// Stable unit identifier (deterministic, not bevy Entity)
/// Uses (team, index) for human-debuggable identifiers
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UnitId {
    pub team: u8,
    pub index: u16,
}

impl UnitId {
    pub fn new(team: u8, index: u16) -> Self {
        Self { team, index }
    }
}

/// Team identifier (0 or 1)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TeamId(pub u8);

impl TeamId {
    pub fn new(id: u8) -> Self {
        Self(id)
    }
}

/// Control point / resource node identifier
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectiveId(pub u8);

impl ObjectiveId {
    pub fn new(id: u8) -> Self {
        Self(id)
    }
}

/// Building identifier
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BuildingId(pub u16);

impl BuildingId {
    pub fn new(id: u16) -> Self {
        Self(id)
    }
}
