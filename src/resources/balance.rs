use serde::Deserialize;
use bevy_ecs::prelude::Resource;
use indexmap::IndexMap;  // NOT HashMap — deterministic iteration

#[derive(Deserialize, Debug, Clone)]
pub struct ResourceCost {
    pub minerals: u32,
    pub gas: u32,
    pub supply: u32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct UnitStatsConfig {
    pub max_health: u32,
    pub move_speed_thousandths: u32,
    pub attack_damage: u32,
    pub attack_range: u32,
    pub attack_cooldown: u32,
    pub vision_radius: u32,
    pub build_time: u32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct WorkerStatsConfig {
    pub max_health: u32,
    pub move_speed_thousandths: u32,
    pub vision_radius: u32,
    pub harvest_amount: u32,
    pub harvest_duration: u32,
    pub deposit_duration: u32,
    pub gas_harvest_amount: u32,
    pub gas_harvest_duration: u32,
    pub build_time: u32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct UnitBalanceConfig {
    pub cost: ResourceCost,
    pub stats: UnitStatsConfig,
}

#[derive(Deserialize, Debug, Clone)]
pub struct WorkerBalanceConfig {
    pub cost: ResourceCost,
    pub stats: WorkerStatsConfig,
}

#[derive(Deserialize, Debug, Clone)]
pub struct MineralPatchConfig {
    pub total_minerals: u32,
    pub optimal_workers: u8,
    pub max_workers: u8,
}

#[derive(Deserialize, Debug, Clone)]
pub struct GasGeyserConfig {
    pub optimal_workers: u8,
    pub requires_refinery: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct ResourceNodeConfig {
    pub mineral_patch: MineralPatchConfig,
    pub gas_geyser: GasGeyserConfig,
}

#[derive(Deserialize, Debug, Clone)]
pub struct BuildingStatsConfig {
    pub max_health: u32,
    pub vision_radius: u32,
    pub provides_supply: u32,
    pub build_time: u32,
    pub footprint: (u32, u32),
    pub produces: Vec<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct BuildingBalanceConfig {
    pub cost: ResourceCost,
    pub stats: BuildingStatsConfig,
}

#[derive(Deserialize, Debug, Clone)]
pub struct StartingConditions {
    pub minerals: u32,
    pub gas: u32,
    pub workers: u32,
    pub town_halls: u32,
    pub mineral_patches_per_base: u32,
    pub gas_geysers_per_base: u32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct UpgradeLevelConfig {
    pub minerals: u32,
    pub gas: u32,
    pub research_time: u32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct AbilityResearchConfig {
    pub minerals: u32,
    pub gas: u32,
    pub research_time: u32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct UpgradesConfig {
    pub weapon: Vec<UpgradeLevelConfig>,
    pub armor: Vec<UpgradeLevelConfig>,
    pub abilities: IndexMap<String, AbilityResearchConfig>,
}

#[derive(Deserialize, Debug, Clone, Resource)]
pub struct BalanceConfig {
    pub worker: WorkerBalanceConfig,
    pub units: IndexMap<String, UnitBalanceConfig>,
    pub buildings: IndexMap<String, BuildingBalanceConfig>,
    pub resource_nodes: ResourceNodeConfig,
    pub starting_conditions: StartingConditions,
    pub upgrades: UpgradesConfig,
}

impl BalanceConfig {
    pub fn load() -> Self {
        let file = std::fs::File::open("data/balance.ron")
            .expect("Failed to open data/balance.ron - file must exist");
        ron::de::from_reader(file).expect("Failed to parse data/balance.ron - check RON syntax")
    }

    pub fn load_from(path: &str) -> Self {
        let file = std::fs::File::open(path)
            .unwrap_or_else(|e| panic!("Failed to open {}: {}", path, e));
        ron::de::from_reader(file)
            .unwrap_or_else(|e| panic!("Failed to parse {}: {}", path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_balance_config_loads() {
        let config = BalanceConfig::load();
        assert_eq!(config.starting_conditions.minerals, 100, "ECON-06: start with 100 minerals");
        assert_eq!(config.starting_conditions.gas, 0, "ECON-06: start with 0 gas");
        assert_eq!(config.starting_conditions.workers, 6, "ECON-06: start with 6 workers");
        assert_eq!(config.starting_conditions.town_halls, 1, "ECON-06: start with 1 Town Hall");
        assert_eq!(config.resource_nodes.mineral_patch.total_minerals, 1500, "ECON-03: 1500 per patch");
        assert_eq!(config.resource_nodes.mineral_patch.optimal_workers, 2, "ECON-07: 2 workers optimal");
        assert_eq!(config.resource_nodes.gas_geyser.optimal_workers, 3, "ECON-07: 3 workers optimal for gas");
        assert!(config.resource_nodes.gas_geyser.requires_refinery, "ECON-04: gas requires refinery");
        assert_eq!(config.worker.stats.harvest_amount, 5);
        assert_eq!(config.worker.stats.harvest_duration, 10);
        assert_eq!(config.worker.stats.build_time, 100, "Worker build time should be 100 ticks");

        // Verify all 8 unit types exist
        assert!(config.units.contains_key("Marine"), "Marine must be in balance config");
        assert!(config.units.contains_key("Marauder"), "Marauder must be in balance config");
        assert!(config.units.contains_key("Tank"), "Tank must be in balance config");
        assert!(config.units.contains_key("Firebat"), "Firebat must be in balance config");
        assert!(config.units.contains_key("Scout"), "Scout must be in balance config");
        assert!(config.units.contains_key("Disruptor"), "Disruptor must be in balance config");
        assert!(config.units.contains_key("Sniper"), "Sniper must be in balance config");

        // Verify Skirmisher no longer exists
        assert!(!config.units.contains_key("Skirmisher"), "Skirmisher should not be in v2.0 config");

        // Verify build_time and produces fields
        assert_eq!(config.units["Marine"].stats.build_time, 120, "Marine build time should be 120 ticks");
        assert!(config.buildings["Barracks"].stats.produces.contains(&"Marine".to_string()), "Barracks should produce Marine");

        assert!(config.buildings.contains_key("TownHall"), "TownHall must be in config");
        assert!(config.buildings.contains_key("Refinery"), "Refinery must be in config");
    }

    #[test]
    fn test_balance_config_loads_upgrades() {
        let config = BalanceConfig::load();

        // Verify weapon upgrades (3 levels)
        assert_eq!(config.upgrades.weapon.len(), 3, "Should have 3 weapon upgrade levels");
        assert_eq!(config.upgrades.weapon[0].minerals, 100);
        assert_eq!(config.upgrades.weapon[0].gas, 100);
        assert_eq!(config.upgrades.weapon[0].research_time, 400);
        assert_eq!(config.upgrades.weapon[2].minerals, 200);
        assert_eq!(config.upgrades.weapon[2].research_time, 600);

        // Verify armor upgrades (3 levels)
        assert_eq!(config.upgrades.armor.len(), 3, "Should have 3 armor upgrade levels");
        assert_eq!(config.upgrades.armor[0].minerals, 100);
        assert_eq!(config.upgrades.armor[0].gas, 100);
        assert_eq!(config.upgrades.armor[2].minerals, 200);

        // Verify ability upgrades
        assert_eq!(config.upgrades.abilities.len(), 3, "Should have 3 ability upgrades");
        assert!(config.upgrades.abilities.contains_key("StimPack"));
        assert!(config.upgrades.abilities.contains_key("SiegeMode"));
        assert!(config.upgrades.abilities.contains_key("Cloak"));

        assert_eq!(config.upgrades.abilities["StimPack"].minerals, 100);
        assert_eq!(config.upgrades.abilities["StimPack"].research_time, 300);
        assert_eq!(config.upgrades.abilities["Cloak"].minerals, 150);
        assert_eq!(config.upgrades.abilities["Cloak"].research_time, 400);
    }
}
