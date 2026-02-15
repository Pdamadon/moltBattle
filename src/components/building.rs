use bevy_ecs::prelude::{Component, Entity};
use serde::{Deserialize, Serialize};
use crate::types::ids::{BuildingId, TeamId};
use crate::components::unit::ArmorClass;

/// BuildingType enum with 8 variants matching balance.ron keys
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum BuildingType {
    TownHall,
    Barracks,
    Armory,
    TechLab,
    Refinery,
    Turret,
    SupplyDepot,
    Watchtower,
}

impl BuildingType {
    /// Returns the prerequisite building type required before this building can be constructed
    pub fn prerequisite(&self) -> Option<BuildingType> {
        match self {
            BuildingType::Barracks => Some(BuildingType::TownHall),
            BuildingType::Armory => Some(BuildingType::Barracks),
            BuildingType::TechLab => Some(BuildingType::Armory),
            _ => None,
        }
    }

    /// Returns the string key matching balance.ron for config lookup
    pub fn balance_key(&self) -> &'static str {
        match self {
            BuildingType::TownHall => "TownHall",
            BuildingType::Barracks => "Barracks",
            BuildingType::Armory => "Armory",
            BuildingType::TechLab => "TechLab",
            BuildingType::Refinery => "Refinery",
            BuildingType::Turret => "Turret",
            BuildingType::SupplyDepot => "SupplyDepot",
            BuildingType::Watchtower => "Watchtower",
        }
    }

    /// Returns true if this building type can produce units
    pub fn can_produce(&self) -> bool {
        matches!(
            self,
            BuildingType::TownHall
                | BuildingType::Barracks
                | BuildingType::Armory
                | BuildingType::TechLab
        )
    }

    /// Returns armor class for this building type
    pub fn armor_class(&self) -> ArmorClass {
        // All buildings have Structure armor class
        ArmorClass::Structure
    }
}

/// Base Building component — attached to all building entities
#[derive(Component, Debug)]
pub struct Building {
    pub id: BuildingId,
    pub building_type: BuildingType,
    pub team: TeamId,
    pub position: (usize, usize),   // Top-left corner of footprint
    pub footprint: (usize, usize),  // (width, height)
    pub vision_radius: u32,         // Vision radius for fog-of-war
}

/// ConstructionState component — tracks construction progress
#[derive(Component, Debug)]
pub struct ConstructionState {
    pub progress: u32,         // 0-100 (percentage)
    pub constructor: Entity,   // Worker entity performing construction
    pub build_rate: u32,       // Progress per tick (100 / build_time from balance)
}

impl ConstructionState {
    /// Returns true if construction is complete (progress >= 100)
    pub fn is_complete(&self) -> bool {
        self.progress >= 100
    }

    /// Returns current HP fraction as percentage (10% base + 90% from progress)
    pub fn current_hp_fraction(&self) -> u32 {
        10 + (self.progress * 90 / 100)
    }
}

/// ProductionQueue component — holds up to 5 queued units
#[derive(Component, Debug)]
pub struct ProductionQueue {
    pub queue: Vec<String>,          // Unit type names, up to 5
    pub current_timer: Option<u32>,  // Ticks remaining for current production
}

impl ProductionQueue {
    /// Returns true if more units can be queued (max 5)
    pub fn can_queue(&self) -> bool {
        self.queue.len() < 5
    }

    /// Returns true if currently producing a unit
    pub fn is_producing(&self) -> bool {
        self.current_timer.is_some()
    }
}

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

/// RallyPoint component — spawned units auto-move to this position
#[derive(Component, Debug)]
pub struct RallyPoint {
    pub position: (usize, usize),
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::world::World;

    #[test]
    fn test_building_type_prerequisites() {
        // TownHall has no prerequisite
        assert_eq!(BuildingType::TownHall.prerequisite(), None);

        // Tech tree chain: TownHall <- Barracks <- Armory <- TechLab
        assert_eq!(BuildingType::Barracks.prerequisite(), Some(BuildingType::TownHall));
        assert_eq!(BuildingType::Armory.prerequisite(), Some(BuildingType::Barracks));
        assert_eq!(BuildingType::TechLab.prerequisite(), Some(BuildingType::Armory));

        // Other buildings have no prerequisite
        assert_eq!(BuildingType::Refinery.prerequisite(), None);
        assert_eq!(BuildingType::Turret.prerequisite(), None);
        assert_eq!(BuildingType::SupplyDepot.prerequisite(), None);
        assert_eq!(BuildingType::Watchtower.prerequisite(), None);
    }

    #[test]
    fn test_building_type_balance_key() {
        // All keys match balance.ron PascalCase format
        assert_eq!(BuildingType::TownHall.balance_key(), "TownHall");
        assert_eq!(BuildingType::Barracks.balance_key(), "Barracks");
        assert_eq!(BuildingType::Armory.balance_key(), "Armory");
        assert_eq!(BuildingType::TechLab.balance_key(), "TechLab");
        assert_eq!(BuildingType::Refinery.balance_key(), "Refinery");
        assert_eq!(BuildingType::Turret.balance_key(), "Turret");
        assert_eq!(BuildingType::SupplyDepot.balance_key(), "SupplyDepot");
        assert_eq!(BuildingType::Watchtower.balance_key(), "Watchtower");
    }

    #[test]
    fn test_building_type_can_produce() {
        // Production buildings
        assert!(BuildingType::TownHall.can_produce());
        assert!(BuildingType::Barracks.can_produce());
        assert!(BuildingType::Armory.can_produce());
        assert!(BuildingType::TechLab.can_produce());

        // Non-production buildings
        assert!(!BuildingType::Refinery.can_produce());
        assert!(!BuildingType::Turret.can_produce());
        assert!(!BuildingType::SupplyDepot.can_produce());
        assert!(!BuildingType::Watchtower.can_produce());
    }

    #[test]
    fn test_construction_state_is_complete() {
        let mut world = World::new();
        let worker = world.spawn_empty().id();

        let incomplete = ConstructionState {
            progress: 50,
            constructor: worker,
            build_rate: 1,
        };
        assert!(!incomplete.is_complete());

        let complete = ConstructionState {
            progress: 100,
            constructor: worker,
            build_rate: 1,
        };
        assert!(complete.is_complete());

        let over_complete = ConstructionState {
            progress: 150,
            constructor: worker,
            build_rate: 1,
        };
        assert!(over_complete.is_complete());
    }

    #[test]
    fn test_construction_state_current_hp_fraction() {
        let mut world = World::new();
        let worker = world.spawn_empty().id();

        // At 0% progress: 10% HP
        let state_0 = ConstructionState {
            progress: 0,
            constructor: worker,
            build_rate: 1,
        };
        assert_eq!(state_0.current_hp_fraction(), 10);

        // At 50% progress: 10% + (50 * 90 / 100) = 10% + 45% = 55%
        let state_50 = ConstructionState {
            progress: 50,
            constructor: worker,
            build_rate: 1,
        };
        assert_eq!(state_50.current_hp_fraction(), 55);

        // At 100% progress: 10% + (100 * 90 / 100) = 10% + 90% = 100%
        let state_100 = ConstructionState {
            progress: 100,
            constructor: worker,
            build_rate: 1,
        };
        assert_eq!(state_100.current_hp_fraction(), 100);
    }

    #[test]
    fn test_production_queue_can_queue() {
        // Empty queue - can queue
        let queue_0 = ProductionQueue {
            queue: vec![],
            current_timer: None,
        };
        assert!(queue_0.can_queue());

        // 4 items - can queue
        let queue_4 = ProductionQueue {
            queue: vec!["Tank".to_string(), "Scout".to_string(), "Tank".to_string(), "Marine".to_string()],
            current_timer: None,
        };
        assert!(queue_4.can_queue());

        // 5 items - cannot queue
        let queue_5 = ProductionQueue {
            queue: vec!["Tank".to_string(), "Scout".to_string(), "Tank".to_string(), "Marine".to_string(), "Disruptor".to_string()],
            current_timer: None,
        };
        assert!(!queue_5.can_queue());
    }

    #[test]
    fn test_production_queue_is_producing() {
        // No timer - not producing
        let not_producing = ProductionQueue {
            queue: vec!["Tank".to_string()],
            current_timer: None,
        };
        assert!(!not_producing.is_producing());

        // Has timer - producing
        let producing = ProductionQueue {
            queue: vec!["Tank".to_string()],
            current_timer: Some(50),
        };
        assert!(producing.is_producing());
    }
}
