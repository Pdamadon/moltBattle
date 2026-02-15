use fixed::types::I16F16;
use crate::components::unit::{ArmorClass, DamageType};

/// Fixed-point type for health points
/// Range: ±32,768, Precision: 1/65536
pub type Hp = I16F16;

/// Fixed-point type for damage values
pub type Dmg = I16F16;

/// Fixed-point type for energy/mana
pub type Energy = I16F16;

/// Convenience constructor for health points from integer
pub fn hp(value: i32) -> Hp {
    Hp::from_num(value)
}

/// Convenience constructor for damage from integer
pub fn dmg(value: i32) -> Dmg {
    Dmg::from_num(value)
}

/// Convenience constructor for energy from integer
pub fn energy(value: i32) -> Energy {
    Energy::from_num(value)
}

/// Returns damage multiplier for a given damage type and armor class combination
/// Uses I16F16 fixed-point math for all calculations
pub fn damage_multiplier(damage_type: DamageType, armor_class: ArmorClass) -> Dmg {
    match (damage_type, armor_class) {
        // Normal: 1.0x vs all
        (DamageType::Normal, _) => Dmg::from_num(1),

        // Concussive: Light 1.0x, Armored 1.5x, Structure 0.5x
        (DamageType::Concussive, ArmorClass::Light) => Dmg::from_num(1),
        (DamageType::Concussive, ArmorClass::Armored) => Dmg::from_bits(98304), // 1.5
        (DamageType::Concussive, ArmorClass::Structure) => Dmg::from_bits(32768), // 0.5

        // Explosive: Light 0.5x, Armored 1.0x, Structure 1.5x
        (DamageType::Explosive, ArmorClass::Light) => Dmg::from_bits(32768), // 0.5
        (DamageType::Explosive, ArmorClass::Armored) => Dmg::from_num(1),
        (DamageType::Explosive, ArmorClass::Structure) => Dmg::from_bits(98304), // 1.5

        // Fire: Light 1.5x, Armored 1.0x, Structure 0.5x
        (DamageType::Fire, ArmorClass::Light) => Dmg::from_bits(98304), // 1.5
        (DamageType::Fire, ArmorClass::Armored) => Dmg::from_num(1),
        (DamageType::Fire, ArmorClass::Structure) => Dmg::from_bits(32768), // 0.5

        // Piercing: 1.0x vs all
        (DamageType::Piercing, _) => Dmg::from_num(1),
    }
}

/// Applies flat armor reduction to damage, clamping to minimum 1
pub fn apply_armor_reduction(damage: Dmg, armor_value: i32) -> Dmg {
    let reduced = damage - Dmg::from_num(armor_value);
    let minimum = Dmg::from_num(1);
    if reduced < minimum {
        minimum
    } else {
        reduced
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::unit::{ArmorClass, DamageType};

    #[test]
    fn test_damage_multiplier_normal() {
        // Normal damage deals 1.0x to all armor classes
        assert_eq!(damage_multiplier(DamageType::Normal, ArmorClass::Light), Dmg::from_num(1));
        assert_eq!(damage_multiplier(DamageType::Normal, ArmorClass::Armored), Dmg::from_num(1));
        assert_eq!(damage_multiplier(DamageType::Normal, ArmorClass::Structure), Dmg::from_num(1));
    }

    #[test]
    fn test_damage_multiplier_concussive() {
        // Concussive: Light 1.0x, Armored 1.5x, Structure 0.5x
        assert_eq!(damage_multiplier(DamageType::Concussive, ArmorClass::Light), Dmg::from_num(1));
        assert_eq!(damage_multiplier(DamageType::Concussive, ArmorClass::Armored), Dmg::from_bits(98304)); // 1.5 in I16F16
        assert_eq!(damage_multiplier(DamageType::Concussive, ArmorClass::Structure), Dmg::from_bits(32768)); // 0.5 in I16F16
    }

    #[test]
    fn test_damage_multiplier_explosive() {
        // Explosive: Light 0.5x, Armored 1.0x, Structure 1.5x
        assert_eq!(damage_multiplier(DamageType::Explosive, ArmorClass::Light), Dmg::from_bits(32768)); // 0.5 in I16F16
        assert_eq!(damage_multiplier(DamageType::Explosive, ArmorClass::Armored), Dmg::from_num(1));
        assert_eq!(damage_multiplier(DamageType::Explosive, ArmorClass::Structure), Dmg::from_bits(98304)); // 1.5 in I16F16
    }

    #[test]
    fn test_damage_multiplier_fire() {
        // Fire: Light 1.5x, Armored 1.0x, Structure 0.5x
        assert_eq!(damage_multiplier(DamageType::Fire, ArmorClass::Light), Dmg::from_bits(98304)); // 1.5 in I16F16
        assert_eq!(damage_multiplier(DamageType::Fire, ArmorClass::Armored), Dmg::from_num(1));
        assert_eq!(damage_multiplier(DamageType::Fire, ArmorClass::Structure), Dmg::from_bits(32768)); // 0.5 in I16F16
    }

    #[test]
    fn test_damage_multiplier_piercing() {
        // Piercing deals 1.0x to all armor classes
        assert_eq!(damage_multiplier(DamageType::Piercing, ArmorClass::Light), Dmg::from_num(1));
        assert_eq!(damage_multiplier(DamageType::Piercing, ArmorClass::Armored), Dmg::from_num(1));
        assert_eq!(damage_multiplier(DamageType::Piercing, ArmorClass::Structure), Dmg::from_num(1));
    }

    #[test]
    fn test_armor_reduction_no_armor() {
        let damage = Dmg::from_num(10);
        let armor_value = 0;
        let final_damage = apply_armor_reduction(damage, armor_value);
        assert_eq!(final_damage, Dmg::from_num(10));
    }

    #[test]
    fn test_armor_reduction_partial() {
        let damage = Dmg::from_num(10);
        let armor_value = 2;
        let final_damage = apply_armor_reduction(damage, armor_value);
        assert_eq!(final_damage, Dmg::from_num(8));
    }

    #[test]
    fn test_armor_reduction_minimum_damage() {
        // Armor exceeds damage - should clamp to 1
        let damage = Dmg::from_num(10);
        let armor_value = 15;
        let final_damage = apply_armor_reduction(damage, armor_value);
        assert_eq!(final_damage, Dmg::from_num(1));
    }

    #[test]
    fn test_full_pipeline_firebat_vs_marine() {
        // Firebat (Fire, 15 dmg) vs Marine (Light, armor 0): 15 * 1.5 = 22.5 -> 22
        let base_damage = Dmg::from_num(15);
        let multiplier = damage_multiplier(DamageType::Fire, ArmorClass::Light);
        let type_modified = base_damage * multiplier;
        let final_damage = apply_armor_reduction(type_modified, 0);

        // 15 * 1.5 = 22.5, which rounds to 22 in fixed-point
        assert_eq!(final_damage.to_num::<i32>(), 22);
    }

    #[test]
    fn test_full_pipeline_marauder_vs_tank() {
        // Marauder (Concussive, 20 dmg) vs Tank (Armored, armor 1): 20 * 1.5 - 1 = 29
        let base_damage = Dmg::from_num(20);
        let multiplier = damage_multiplier(DamageType::Concussive, ArmorClass::Armored);
        let type_modified = base_damage * multiplier;
        let final_damage = apply_armor_reduction(type_modified, 1);

        assert_eq!(final_damage.to_num::<i32>(), 29);
    }

    #[test]
    fn test_full_pipeline_tank_vs_scout() {
        // Tank (Explosive, 25 dmg) vs Scout (Light, armor 0): 25 * 0.5 = 12.5 -> 12
        let base_damage = Dmg::from_num(25);
        let multiplier = damage_multiplier(DamageType::Explosive, ArmorClass::Light);
        let type_modified = base_damage * multiplier;
        let final_damage = apply_armor_reduction(type_modified, 0);

        assert_eq!(final_damage.to_num::<i32>(), 12);
    }

    #[test]
    fn test_full_pipeline_marine_vs_marine() {
        // Marine (Normal, 8 dmg) vs Marine (Light, armor 0): 8 * 1.0 = 8
        let base_damage = Dmg::from_num(8);
        let multiplier = damage_multiplier(DamageType::Normal, ArmorClass::Light);
        let type_modified = base_damage * multiplier;
        let final_damage = apply_armor_reduction(type_modified, 0);

        assert_eq!(final_damage, Dmg::from_num(8));
    }
}
