use bevy_ecs::prelude::{Component, Entity};

/// Marker component identifying a unit as a Worker (can harvest resources)
#[derive(Component, Debug)]
pub struct Worker;

/// Worker AI state machine — determines what the worker is currently doing
/// Each state has the data needed for that behavior.
/// Transitions happen in worker_ai systems.
#[derive(Component, Debug, PartialEq)]
pub enum HarvestState {
    /// Worker has no task. Will be assigned to nearest available resource.
    Idle,
    /// Worker is moving toward a resource node to harvest.
    MoveToResource { target: Entity },
    /// Worker is actively harvesting. Decrements ticks_remaining each tick.
    Harvesting { target: Entity, ticks_remaining: u32 },
    /// Worker is moving back to Town Hall to deposit cargo.
    MoveToTownHall { target: Entity },
    /// Worker is depositing cargo. Decrements ticks_remaining each tick.
    Depositing { ticks_remaining: u32 },
    /// Worker is actively constructing a building.
    Building { target: Entity },
}

/// Cargo carried by a worker — deposited at Town Hall
#[derive(Component, Debug, Default)]
pub struct CarriedCargo {
    pub minerals: u32,
    pub gas: u32,
}

impl CarriedCargo {
    pub fn is_empty(&self) -> bool {
        self.minerals == 0 && self.gas == 0
    }

    pub fn clear(&mut self) {
        self.minerals = 0;
        self.gas = 0;
    }
}

/// Mineral patch component — finite resource node
/// Workers mine from patches until depleted (remaining reaches 0).
#[derive(Component, Debug)]
pub struct MineralPatch {
    pub remaining: u32,         // Starts at 1500 (from BalanceConfig)
    pub assigned_workers: u8,   // Saturation tracking (optimal: 2)
    pub position: (usize, usize),
    pub depleted: bool,         // Set to true when remaining reaches 0 (for event emission)
}

impl MineralPatch {
    pub fn new(remaining: u32, position: (usize, usize)) -> Self {
        Self {
            remaining,
            assigned_workers: 0,
            position,
            depleted: false,
        }
    }

    pub fn is_depleted(&self) -> bool {
        self.remaining == 0
    }

    /// Harvest minerals, returns amount actually harvested (may be less if patch nearly depleted)
    pub fn harvest(&mut self, amount: u32) -> u32 {
        let actual = amount.min(self.remaining);
        self.remaining -= actual;
        actual
    }
}

/// Gas geyser component — infinite resource but requires Refinery
/// Workers can only harvest gas if refinery_built is true.
#[derive(Component, Debug)]
pub struct GasGeyser {
    pub refinery_built: bool,
    pub assigned_workers: u8,   // Saturation tracking (optimal: 3)
    pub position: (usize, usize),
}

impl GasGeyser {
    pub fn new(position: (usize, usize)) -> Self {
        Self {
            refinery_built: false,
            assigned_workers: 0,
            position,
        }
    }
}
