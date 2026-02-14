use bevy_ecs::prelude::{Component, Entity};
use crate::types::ids::{BuildingId, TeamId};

/// Town Hall component — worker drop-off point and supply provider
#[derive(Component, Debug)]
pub struct TownHall {
    pub id: BuildingId,
    pub team: TeamId,
    pub position: (usize, usize),
}

/// Refinery component — built on a gas geyser to enable gas harvesting
#[derive(Component, Debug)]
pub struct Refinery {
    pub id: BuildingId,
    pub team: TeamId,
    pub geyser_entity: Entity,  // Links to GasGeyser entity
}
