use bevy_ecs::prelude::Resource;
use crate::math::combat::Energy;  // I16F16 type, reuse for minerals/gas

/// Fixed-point type aliases for resource quantities (deterministic)
pub type Minerals = Energy;  // I16F16
pub type Gas = Energy;       // I16F16

/// Maximum supply cap allowed (100)
pub const MAX_SUPPLY_CAP: u32 = 100;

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

    /// Spend minerals if team has enough. Returns true if successful.
    pub fn spend_minerals(&mut self, team: u8, amount: u32) -> bool {
        if self.get_minerals(team) >= amount as i32 {
            self.minerals[team as usize] -= Minerals::from_num(amount);
            true
        } else {
            false
        }
    }

    /// Spend gas if team has enough. Returns true if successful.
    pub fn spend_gas(&mut self, team: u8, amount: u32) -> bool {
        if self.get_gas(team) >= amount as i32 {
            self.gas[team as usize] -= Gas::from_num(amount);
            true
        } else {
            false
        }
    }

    /// Add to supply_used when producing a unit
    pub fn add_supply_used(&mut self, team: u8, amount: u32) {
        self.supply_used[team as usize] += amount;
    }

    /// Free supply when a unit dies
    pub fn free_supply(&mut self, team: u8, amount: u32) {
        self.supply_used[team as usize] = self.supply_used[team as usize].saturating_sub(amount);
    }

    /// Add to supply_cap when a supply building completes (capped at MAX_SUPPLY_CAP)
    pub fn add_supply_cap(&mut self, team: u8, amount: u32) {
        self.supply_cap[team as usize] = (self.supply_cap[team as usize] + amount).min(MAX_SUPPLY_CAP);
    }

    /// Remove from supply_cap when a supply building is destroyed, clamp supply_used
    pub fn remove_supply_cap(&mut self, team: u8, amount: u32) {
        self.supply_cap[team as usize] = self.supply_cap[team as usize].saturating_sub(amount);
        // Clamp supply_used to supply_cap to prevent deadlock
        self.supply_used[team as usize] = self.supply_used[team as usize].min(self.supply_cap[team as usize]);
    }

    /// Check if team has enough supply for a unit
    pub fn has_supply(&self, team: u8, amount: u32) -> bool {
        self.supply_used[team as usize] + amount <= self.supply_cap[team as usize]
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

    #[test]
    fn test_spend_minerals_sufficient() {
        let mut res = TeamResources::default();
        assert_eq!(res.get_minerals(0), 100);

        let success = res.spend_minerals(0, 50);
        assert!(success, "Should successfully spend 50 minerals");
        assert_eq!(res.get_minerals(0), 50, "50 minerals remaining");
    }

    #[test]
    fn test_spend_minerals_insufficient() {
        let mut res = TeamResources::default();
        assert_eq!(res.get_minerals(0), 100);

        let success = res.spend_minerals(0, 150);
        assert!(!success, "Should fail to spend 150 minerals when only 100 available");
        assert_eq!(res.get_minerals(0), 100, "Minerals unchanged after failed spend");
    }

    #[test]
    fn test_spend_minerals_exact() {
        let mut res = TeamResources::default();
        assert_eq!(res.get_minerals(0), 100);

        let success = res.spend_minerals(0, 100);
        assert!(success, "Should spend exact amount");
        assert_eq!(res.get_minerals(0), 0, "All minerals spent");
    }

    #[test]
    fn test_spend_gas_sufficient() {
        let mut res = TeamResources::default();
        res.add_gas(0, 100);
        assert_eq!(res.get_gas(0), 100);

        let success = res.spend_gas(0, 25);
        assert!(success, "Should successfully spend 25 gas");
        assert_eq!(res.get_gas(0), 75, "75 gas remaining");
    }

    #[test]
    fn test_spend_gas_insufficient() {
        let mut res = TeamResources::default();
        assert_eq!(res.get_gas(0), 0);

        let success = res.spend_gas(0, 50);
        assert!(!success, "Should fail to spend gas when none available");
        assert_eq!(res.get_gas(0), 0, "Gas unchanged after failed spend");
    }

    #[test]
    fn test_add_supply_used() {
        let mut res = TeamResources::default();
        assert_eq!(res.supply_used[0], 6); // Default starting supply

        res.add_supply_used(0, 2);
        assert_eq!(res.supply_used[0], 8);
        assert_eq!(res.supply_used[1], 6); // Other team unchanged
    }

    #[test]
    fn test_free_supply() {
        let mut res = TeamResources::default();
        res.supply_used[0] = 10;

        res.free_supply(0, 2);
        assert_eq!(res.supply_used[0], 8);
    }

    #[test]
    fn test_free_supply_saturating() {
        let mut res = TeamResources::default();
        res.supply_used[0] = 2;

        // Freeing more than available should saturate to 0, not underflow
        res.free_supply(0, 5);
        assert_eq!(res.supply_used[0], 0);
    }

    #[test]
    fn test_add_supply_cap() {
        let mut res = TeamResources::default();
        assert_eq!(res.supply_cap[0], 10); // Default starting cap

        res.add_supply_cap(0, 10);
        assert_eq!(res.supply_cap[0], 20);
    }

    #[test]
    fn test_add_supply_cap_capped_at_100() {
        let mut res = TeamResources::default();
        res.supply_cap[0] = 95;

        res.add_supply_cap(0, 10);
        assert_eq!(res.supply_cap[0], 100, "Supply cap should be capped at MAX_SUPPLY_CAP (100)");

        // Try adding more - should stay at 100
        res.add_supply_cap(0, 10);
        assert_eq!(res.supply_cap[0], 100);
    }

    #[test]
    fn test_remove_supply_cap() {
        let mut res = TeamResources::default();
        res.supply_cap[0] = 30;
        res.supply_used[0] = 15;

        res.remove_supply_cap(0, 10);
        assert_eq!(res.supply_cap[0], 20);
        assert_eq!(res.supply_used[0], 15, "Supply used unchanged when still below cap");
    }

    #[test]
    fn test_remove_supply_cap_clamps_used() {
        let mut res = TeamResources::default();
        res.supply_cap[0] = 20;
        res.supply_used[0] = 15;

        // Reduce cap below used
        res.remove_supply_cap(0, 10);
        assert_eq!(res.supply_cap[0], 10);
        assert_eq!(res.supply_used[0], 10, "Supply used should be clamped to new cap");
    }

    #[test]
    fn test_has_supply() {
        let mut res = TeamResources::default();
        res.supply_cap[0] = 20;
        res.supply_used[0] = 10;

        assert!(res.has_supply(0, 5), "Should have supply for 5 when 10/20 used");
        assert!(res.has_supply(0, 10), "Should have supply for 10 when 10/20 used");
        assert!(!res.has_supply(0, 11), "Should not have supply for 11 when 10/20 used");
    }

    #[test]
    fn test_has_supply_exact() {
        let mut res = TeamResources::default();
        res.supply_cap[0] = 20;
        res.supply_used[0] = 20;

        assert!(!res.has_supply(0, 1), "Should not have supply when at cap");
        assert!(res.has_supply(0, 0), "Should always have supply for 0");
    }
}
