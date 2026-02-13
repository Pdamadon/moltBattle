use fixed::types::I16F16;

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
