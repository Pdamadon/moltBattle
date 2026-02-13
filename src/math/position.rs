use bevy_ecs::prelude::Component;
use fixed::types::{I20F12};
use serde::{Deserialize, Serialize};

/// Fixed-point type for positions and velocities
/// Range: ±524,288, Precision: 1/4096
pub type Pos = I20F12;
pub type Vel = I20F12;

/// 2D position component using fixed-point arithmetic
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixedPos {
    pub x: Pos,
    pub y: Pos,
}

impl FixedPos {
    /// Create a position from integer grid coordinates
    pub fn new(x: i32, y: i32) -> Self {
        Self {
            x: Pos::from_num(x),
            y: Pos::from_num(y),
        }
    }

    /// Calculate squared distance to another position (avoids sqrt for performance)
    pub fn distance_squared(&self, other: &FixedPos) -> Pos {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }
}

/// 2D velocity component using fixed-point arithmetic
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixedVel {
    pub dx: Vel,
    pub dy: Vel,
}

impl FixedVel {
    /// Create a velocity from integer values
    pub fn new(dx: i32, dy: i32) -> Self {
        Self {
            dx: Vel::from_num(dx),
            dy: Vel::from_num(dy),
        }
    }

    /// Create a zero velocity
    pub fn zero() -> Self {
        Self {
            dx: Vel::from_num(0),
            dy: Vel::from_num(0),
        }
    }
}
