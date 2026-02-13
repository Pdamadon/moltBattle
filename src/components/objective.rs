use bevy_ecs::prelude::Component;
use crate::types::ids::ObjectiveId;

/// Control point component - strategic objective that generates VP
#[derive(Component, Debug)]
pub struct ControlPoint {
    pub id: ObjectiveId,
    pub position: (usize, usize),
    pub capture_radius: u32,
    pub owner: Option<u8>,
    pub capture_progress: i32,
    pub capture_threshold: i32,
    pub vp_accumulator: u32,
}

impl ControlPoint {
    pub fn new(id: ObjectiveId, position: (usize, usize)) -> Self {
        Self {
            id,
            position,
            capture_radius: 3,
            owner: None,
            capture_progress: 0,
            capture_threshold: 100,
            vp_accumulator: 0,
        }
    }
}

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
