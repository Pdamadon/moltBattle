use bevy_ecs::prelude::Resource;
use crate::math::combat::Energy;  // I16F16 type, reuse for minerals/gas

/// Fixed-point type aliases for resource quantities (deterministic)
pub type Minerals = Energy;  // I16F16
pub type Gas = Energy;       // I16F16

/// Team resources — tracks minerals, gas, supply for each team
/// Replaces TeamEnergy from v1.0 with full economy tracking.
#[derive(Resource, Debug)]
pub struct TeamResources {
    pub minerals: [Minerals; 2],
    pub gas: [Gas; 2],
    pub supply_used: [u32; 2],
    pub supply_cap: [u32; 2],
}

impl TeamResources {
    /// Create with starting conditions
    pub fn new(starting_minerals: u32, starting_gas: u32, starting_supply_used: u32, starting_supply_cap: u32) -> Self {
        Self {
            minerals: [Minerals::from_num(starting_minerals), Minerals::from_num(starting_minerals)],
            gas: [Gas::from_num(starting_gas), Gas::from_num(starting_gas)],
            supply_used: [starting_supply_used, starting_supply_used],
            supply_cap: [starting_supply_cap, starting_supply_cap],
        }
    }

    pub fn add_minerals(&mut self, team: u8, amount: u32) {
        self.minerals[team as usize] += Minerals::from_num(amount);
    }

    pub fn add_gas(&mut self, team: u8, amount: u32) {
        self.gas[team as usize] += Gas::from_num(amount);
    }

    pub fn get_minerals(&self, team: u8) -> i32 {
        self.minerals[team as usize].to_num::<i32>()
    }

    pub fn get_gas(&self, team: u8) -> i32 {
        self.gas[team as usize].to_num::<i32>()
    }
}

impl Default for TeamResources {
    fn default() -> Self {
        // Default matches ECON-06: 100 minerals, 0 gas, 6 supply used, 10 supply cap
        Self::new(100, 0, 6, 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_starting_resources() {
        let res = TeamResources::default();
        assert_eq!(res.get_minerals(0), 100);
        assert_eq!(res.get_minerals(1), 100);
        assert_eq!(res.get_gas(0), 0);
        assert_eq!(res.get_gas(1), 0);
        assert_eq!(res.supply_used[0], 6);
        assert_eq!(res.supply_cap[0], 10);
    }

    #[test]
    fn test_add_minerals() {
        let mut res = TeamResources::default();
        res.add_minerals(0, 50);
        assert_eq!(res.get_minerals(0), 150);
        assert_eq!(res.get_minerals(1), 100);  // Team 1 unchanged
    }

    #[test]
    fn test_add_gas() {
        let mut res = TeamResources::default();
        res.add_gas(1, 25);
        assert_eq!(res.get_gas(0), 0);   // Team 0 unchanged
        assert_eq!(res.get_gas(1), 25);
    }
}
