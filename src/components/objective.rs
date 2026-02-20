use bevy_ecs::prelude::Component;
use crate::types::ids::ObjectiveId;

/// Resource node component - provides energy when channeled
#[derive(Component, Debug)]
pub struct ResourceNode {
    pub id: ObjectiveId,
    pub position: (usize, usize),
    pub available: bool,
    pub respawn_timer: u32,
    pub energy_grant: i32,
    pub channel_duration: u32,
}

impl ResourceNode {
    pub fn new(id: ObjectiveId, position: (usize, usize)) -> Self {
        Self {
            id,
            position,
            available: true,
            respawn_timer: 120,
            energy_grant: 25,
            channel_duration: 15,
        }
    }
}

/// Channeling component - tracks unit actively channeling a resource node
#[derive(Component, Debug)]
pub struct Channeling {
    pub node_entity: bevy_ecs::entity::Entity,
    pub ticks_remaining: u32,
}
