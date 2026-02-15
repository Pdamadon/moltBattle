use bevy_ecs::prelude::{Component, Resource};
use serde::{Deserialize, Serialize};
use crate::components::building::BuildingType;

/// UpgradeType enum with 9 variants
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UpgradeType {
    WeaponLv1,
    WeaponLv2,
    WeaponLv3,
    ArmorLv1,
    ArmorLv2,
    ArmorLv3,
    StimPack,
    SiegeMode,
    Cloak,
}

impl UpgradeType {
    /// Check if this upgrade is valid for the given building type
    pub fn is_valid_for_building(&self, building_type: BuildingType) -> bool {
        match self {
            UpgradeType::WeaponLv1 | UpgradeType::WeaponLv2 | UpgradeType::WeaponLv3 |
            UpgradeType::ArmorLv1 | UpgradeType::ArmorLv2 | UpgradeType::ArmorLv3 => {
                building_type == BuildingType::Armory
            }
            UpgradeType::StimPack | UpgradeType::SiegeMode | UpgradeType::Cloak => {
                building_type == BuildingType::TechLab
            }
        }
    }

    /// Returns the required upgrade level for sequential upgrades
    /// WeaponLv2 requires weapon_level >= 1, WeaponLv3 requires >= 2, same for armor
    /// None for abilities (no prerequisites)
    pub fn required_level(&self) -> Option<u8> {
        match self {
            UpgradeType::WeaponLv1 | UpgradeType::ArmorLv1 => Some(0),
            UpgradeType::WeaponLv2 | UpgradeType::ArmorLv2 => Some(1),
            UpgradeType::WeaponLv3 | UpgradeType::ArmorLv3 => Some(2),
            UpgradeType::StimPack | UpgradeType::SiegeMode | UpgradeType::Cloak => None,
        }
    }

    /// Parse from string for protocol validation
    pub fn from_str(s: &str) -> Option<UpgradeType> {
        match s {
            "WeaponLv1" => Some(UpgradeType::WeaponLv1),
            "WeaponLv2" => Some(UpgradeType::WeaponLv2),
            "WeaponLv3" => Some(UpgradeType::WeaponLv3),
            "ArmorLv1" => Some(UpgradeType::ArmorLv1),
            "ArmorLv2" => Some(UpgradeType::ArmorLv2),
            "ArmorLv3" => Some(UpgradeType::ArmorLv3),
            "StimPack" => Some(UpgradeType::StimPack),
            "SiegeMode" => Some(UpgradeType::SiegeMode),
            "Cloak" => Some(UpgradeType::Cloak),
            _ => None,
        }
    }
}

/// TeamUpgrades resource tracks per-team upgrade state
#[derive(Debug, Clone, Resource)]
pub struct TeamUpgrades {
    pub weapon_level: [u8; 2],
    pub armor_level: [u8; 2],
    pub unlocked_stim_pack: [bool; 2],
    pub unlocked_siege_mode: [bool; 2],
    pub unlocked_cloak: [bool; 2],
}

impl Default for TeamUpgrades {
    fn default() -> Self {
        Self {
            weapon_level: [0, 0],
            armor_level: [0, 0],
            unlocked_stim_pack: [false, false],
            unlocked_siege_mode: [false, false],
            unlocked_cloak: [false, false],
        }
    }
}

impl TeamUpgrades {
    /// Upgrade weapon level for a team
    pub fn upgrade_weapon(&mut self, team: u8) {
        let idx = team as usize;
        if self.weapon_level[idx] < 3 {
            self.weapon_level[idx] += 1;
        }
    }

    /// Upgrade armor level for a team
    pub fn upgrade_armor(&mut self, team: u8) {
        let idx = team as usize;
        if self.armor_level[idx] < 3 {
            self.armor_level[idx] += 1;
        }
    }

    /// Unlock an ability for a team
    pub fn unlock_ability(&mut self, team: u8, upgrade: UpgradeType) {
        let idx = team as usize;
        match upgrade {
            UpgradeType::StimPack => self.unlocked_stim_pack[idx] = true,
            UpgradeType::SiegeMode => self.unlocked_siege_mode[idx] = true,
            UpgradeType::Cloak => self.unlocked_cloak[idx] = true,
            _ => {} // Weapon/Armor upgrades handled by upgrade_weapon/upgrade_armor
        }
    }

    /// Check if an upgrade can be researched (sequential ordering and not already researched)
    pub fn can_research(&self, team: u8, upgrade: UpgradeType) -> bool {
        let idx = team as usize;
        match upgrade {
            UpgradeType::WeaponLv1 => self.weapon_level[idx] == 0,
            UpgradeType::WeaponLv2 => self.weapon_level[idx] == 1,
            UpgradeType::WeaponLv3 => self.weapon_level[idx] == 2,
            UpgradeType::ArmorLv1 => self.armor_level[idx] == 0,
            UpgradeType::ArmorLv2 => self.armor_level[idx] == 1,
            UpgradeType::ArmorLv3 => self.armor_level[idx] == 2,
            UpgradeType::StimPack => !self.unlocked_stim_pack[idx],
            UpgradeType::SiegeMode => !self.unlocked_siege_mode[idx],
            UpgradeType::Cloak => !self.unlocked_cloak[idx],
        }
    }
}

/// UpgradeState component attached to buildings during research
#[derive(Debug, Clone, Component)]
pub struct UpgradeState {
    pub upgrade_type: UpgradeType,
    pub ticks_remaining: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_team_upgrades_default() {
        let upgrades = TeamUpgrades::default();
        assert_eq!(upgrades.weapon_level[0], 0);
        assert_eq!(upgrades.weapon_level[1], 0);
        assert_eq!(upgrades.armor_level[0], 0);
        assert_eq!(upgrades.armor_level[1], 0);
        assert!(!upgrades.unlocked_stim_pack[0]);
        assert!(!upgrades.unlocked_stim_pack[1]);
        assert!(!upgrades.unlocked_siege_mode[0]);
        assert!(!upgrades.unlocked_siege_mode[1]);
        assert!(!upgrades.unlocked_cloak[0]);
        assert!(!upgrades.unlocked_cloak[1]);
    }

    #[test]
    fn test_weapon_upgrade_sequential() {
        let mut upgrades = TeamUpgrades::default();

        // Team 0 can research WeaponLv1 initially
        assert!(upgrades.can_research(0, UpgradeType::WeaponLv1));
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv2));
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv3));

        // After upgrading to Lv1
        upgrades.upgrade_weapon(0);
        assert_eq!(upgrades.weapon_level[0], 1);
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv1));
        assert!(upgrades.can_research(0, UpgradeType::WeaponLv2));
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv3));

        // After upgrading to Lv2
        upgrades.upgrade_weapon(0);
        assert_eq!(upgrades.weapon_level[0], 2);
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv1));
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv2));
        assert!(upgrades.can_research(0, UpgradeType::WeaponLv3));

        // After upgrading to Lv3
        upgrades.upgrade_weapon(0);
        assert_eq!(upgrades.weapon_level[0], 3);
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv1));
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv2));
        assert!(!upgrades.can_research(0, UpgradeType::WeaponLv3));

        // Team 1 unaffected
        assert!(upgrades.can_research(1, UpgradeType::WeaponLv1));
        assert_eq!(upgrades.weapon_level[1], 0);
    }

    #[test]
    fn test_armor_upgrade_sequential() {
        let mut upgrades = TeamUpgrades::default();

        // Team 1 can research ArmorLv1 initially
        assert!(upgrades.can_research(1, UpgradeType::ArmorLv1));
        assert!(!upgrades.can_research(1, UpgradeType::ArmorLv2));
        assert!(!upgrades.can_research(1, UpgradeType::ArmorLv3));

        // After upgrading to Lv1
        upgrades.upgrade_armor(1);
        assert_eq!(upgrades.armor_level[1], 1);
        assert!(!upgrades.can_research(1, UpgradeType::ArmorLv1));
        assert!(upgrades.can_research(1, UpgradeType::ArmorLv2));
        assert!(!upgrades.can_research(1, UpgradeType::ArmorLv3));

        // After upgrading to Lv2
        upgrades.upgrade_armor(1);
        assert_eq!(upgrades.armor_level[1], 2);
        assert!(upgrades.can_research(1, UpgradeType::ArmorLv3));

        // After upgrading to Lv3
        upgrades.upgrade_armor(1);
        assert_eq!(upgrades.armor_level[1], 3);
        assert!(!upgrades.can_research(1, UpgradeType::ArmorLv3));
    }

    #[test]
    fn test_ability_unlock() {
        let mut upgrades = TeamUpgrades::default();

        // Can research StimPack initially
        assert!(upgrades.can_research(0, UpgradeType::StimPack));

        // After unlocking
        upgrades.unlock_ability(0, UpgradeType::StimPack);
        assert!(upgrades.unlocked_stim_pack[0]);
        assert!(!upgrades.can_research(0, UpgradeType::StimPack));

        // Other abilities still researchable
        assert!(upgrades.can_research(0, UpgradeType::SiegeMode));
        assert!(upgrades.can_research(0, UpgradeType::Cloak));

        // Team 1 unaffected
        assert!(upgrades.can_research(1, UpgradeType::StimPack));
        assert!(!upgrades.unlocked_stim_pack[1]);
    }

    #[test]
    fn test_upgrade_type_building_mapping() {
        // Weapon/Armor upgrades valid for Armory
        assert!(UpgradeType::WeaponLv1.is_valid_for_building(BuildingType::Armory));
        assert!(UpgradeType::WeaponLv2.is_valid_for_building(BuildingType::Armory));
        assert!(UpgradeType::WeaponLv3.is_valid_for_building(BuildingType::Armory));
        assert!(UpgradeType::ArmorLv1.is_valid_for_building(BuildingType::Armory));
        assert!(UpgradeType::ArmorLv2.is_valid_for_building(BuildingType::Armory));
        assert!(UpgradeType::ArmorLv3.is_valid_for_building(BuildingType::Armory));

        // Abilities valid for TechLab
        assert!(UpgradeType::StimPack.is_valid_for_building(BuildingType::TechLab));
        assert!(UpgradeType::SiegeMode.is_valid_for_building(BuildingType::TechLab));
        assert!(UpgradeType::Cloak.is_valid_for_building(BuildingType::TechLab));

        // Cross-validation: Weapon/Armor not valid for TechLab
        assert!(!UpgradeType::WeaponLv1.is_valid_for_building(BuildingType::TechLab));
        assert!(!UpgradeType::ArmorLv1.is_valid_for_building(BuildingType::TechLab));

        // Cross-validation: Abilities not valid for Armory
        assert!(!UpgradeType::StimPack.is_valid_for_building(BuildingType::Armory));
        assert!(!UpgradeType::SiegeMode.is_valid_for_building(BuildingType::Armory));
        assert!(!UpgradeType::Cloak.is_valid_for_building(BuildingType::Armory));

        // Not valid for other buildings
        assert!(!UpgradeType::WeaponLv1.is_valid_for_building(BuildingType::Barracks));
        assert!(!UpgradeType::StimPack.is_valid_for_building(BuildingType::TownHall));
    }

    #[test]
    fn test_upgrade_type_from_str() {
        assert_eq!(UpgradeType::from_str("WeaponLv1"), Some(UpgradeType::WeaponLv1));
        assert_eq!(UpgradeType::from_str("WeaponLv2"), Some(UpgradeType::WeaponLv2));
        assert_eq!(UpgradeType::from_str("WeaponLv3"), Some(UpgradeType::WeaponLv3));
        assert_eq!(UpgradeType::from_str("ArmorLv1"), Some(UpgradeType::ArmorLv1));
        assert_eq!(UpgradeType::from_str("ArmorLv2"), Some(UpgradeType::ArmorLv2));
        assert_eq!(UpgradeType::from_str("ArmorLv3"), Some(UpgradeType::ArmorLv3));
        assert_eq!(UpgradeType::from_str("StimPack"), Some(UpgradeType::StimPack));
        assert_eq!(UpgradeType::from_str("SiegeMode"), Some(UpgradeType::SiegeMode));
        assert_eq!(UpgradeType::from_str("Cloak"), Some(UpgradeType::Cloak));
        assert_eq!(UpgradeType::from_str("Invalid"), None);
        assert_eq!(UpgradeType::from_str("weaponlv1"), None); // Case sensitive
    }

    #[test]
    fn test_upgrade_type_required_level() {
        assert_eq!(UpgradeType::WeaponLv1.required_level(), Some(0));
        assert_eq!(UpgradeType::WeaponLv2.required_level(), Some(1));
        assert_eq!(UpgradeType::WeaponLv3.required_level(), Some(2));
        assert_eq!(UpgradeType::ArmorLv1.required_level(), Some(0));
        assert_eq!(UpgradeType::ArmorLv2.required_level(), Some(1));
        assert_eq!(UpgradeType::ArmorLv3.required_level(), Some(2));
        assert_eq!(UpgradeType::StimPack.required_level(), None);
        assert_eq!(UpgradeType::SiegeMode.required_level(), None);
        assert_eq!(UpgradeType::Cloak.required_level(), None);
    }
}
