use bevy_ecs::prelude::Component;

/// Per-unit vision radius component
/// Set from UnitStats at spawn time, can be temporarily modified by Scan tactic
#[derive(Component, Debug)]
pub struct VisionRadius {
    pub radius: u32,
}

/// Smoke cloud entity - blocks vision in area for both teams
#[derive(Component, Debug)]
pub struct SmokeCloud {
    pub position: (usize, usize),
    pub radius: u32,
    pub ticks_remaining: u32,
}
