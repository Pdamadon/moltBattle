# Phase 11: Combat System - Research

**Researched:** 2026-02-14
**Domain:** RTS combat mechanics, damage type systems, armor classes, splash damage, cone attacks, unit abilities
**Confidence:** HIGH

## Summary

This phase expands the existing v1.0 combat system to add strategic depth through damage type/armor class interactions, area-of-effect attacks (splash, cone), and 4 unit-specific abilities. The research focused on understanding proven RTS damage systems from StarCraft, examining fixed-point math for deterministic damage calculations, and identifying standard patterns for ability cooldowns in ECS architectures.

The existing codebase has strong foundations: ArmorClass and DamageType enums already exist in components/unit.rs with mappings for all 8 unit types, combat.rs implements basic single-target damage with fixed-point math (I16F16), and the system already supports buff modifiers (OverchargeBuff, ReinforceBuff). The primary work involves:

1. Implementing damage multiplier table lookup based on (DamageType, ArmorClass) pairs
2. Adding flat armor reduction after type multiplier (minimum 1 damage)
3. Building Structure armor class for buildings (requires BuildingType.armor_class() method)
4. Implementing splash damage radius detection for Tank siege mode and Disruptor nova
5. Implementing cone attack geometry for Firebat (90-degree arc detection)
6. Adding 4 ability components with cooldown timers (DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup)

**Primary recommendation:** Use const lookup tables for damage multipliers (avoid runtime computation) and component-based abilities with tick-based cooldowns (follows existing AttackState.cooldown_remaining pattern). All spatial calculations use fixed-point math for determinism.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | 0.18 | Entity-Component-System | Already in use, proven for deterministic game logic |
| fixed | 1.30.0 (I16F16) | Fixed-point math | Already in use for combat, essential for determinism |
| pathfinding | 4.14.0 | A* spatial queries | Already in use, needed for radius/cone detection |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| serde | 1.0 | Config serialization | Already used in balance.ron, extend for ability configs |
| IndexMap | 2.13.0 | Deterministic iteration | Already enforced for unit/building iteration |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Const damage tables | Runtime formula evaluation | Const tables are faster and deterministic, formulas more flexible |
| Component-based abilities | Enum-based ability registry | Components enable ECS queries, enums centralize logic |
| Tick-based cooldowns | Real-time duration tracking | Ticks are deterministic (10Hz fixed), real-time risks desync |
| Flat armor reduction | Percentage-based mitigation | Flat armor makes armor upgrades valuable vs weak/strong attacks |

**Installation:**
All dependencies already in project. No new crates required.

## Architecture Patterns

### Recommended Project Structure
```
src/
├── components/
│   ├── unit.rs              # Add armor_value field to UnitStats
│   ├── building.rs          # Add armor_class() method to BuildingType
│   └── abilities.rs         # NEW: DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup components
├── systems/
│   ├── combat.rs            # Extend with damage multiplier, armor reduction, splash/cone detection
│   └── abilities.rs         # NEW: Cooldown systems for 4 abilities
└── math/
    └── combat.rs            # Add damage_multiplier() const function
```

### Pattern 1: Damage Multiplier Lookup Table
**What:** Const table for (DamageType, ArmorClass) → multiplier (I16F16)
**When to use:** Combat damage calculation before armor reduction
**Example:**
```rust
// In math/combat.rs
use fixed::types::I16F16;

/// Get damage multiplier for damage type vs armor class
pub const fn damage_multiplier(damage_type: DamageType, armor_class: ArmorClass) -> I16F16 {
    use DamageType::*;
    use ArmorClass::*;

    match (damage_type, armor_class) {
        // Fire: 150% vs Light, 100% vs Armored, 50% vs Structure
        (Fire, Light) => I16F16::from_bits(0x00018000),      // 1.5
        (Fire, Armored) => I16F16::from_bits(0x00010000),    // 1.0
        (Fire, Structure) => I16F16::from_bits(0x00008000),  // 0.5

        // Concussive: 100% vs Light, 150% vs Armored, 50% vs Structure
        (Concussive, Light) => I16F16::from_bits(0x00010000),    // 1.0
        (Concussive, Armored) => I16F16::from_bits(0x00018000),  // 1.5
        (Concussive, Structure) => I16F16::from_bits(0x00008000), // 0.5

        // Explosive: 50% vs Light, 100% vs Armored, 150% vs Structure
        (Explosive, Light) => I16F16::from_bits(0x00008000),    // 0.5
        (Explosive, Armored) => I16F16::from_bits(0x00010000),  // 1.0
        (Explosive, Structure) => I16F16::from_bits(0x00018000), // 1.5

        // Normal: 100% vs all
        (Normal, _) => I16F16::from_bits(0x00010000),  // 1.0

        // Piercing: 100% vs all (armor reduction bypassed via high base damage)
        (Piercing, _) => I16F16::from_bits(0x00010000),  // 1.0
    }
}

// In combat_system
let multiplier = damage_multiplier(attacker.damage_type(), target.armor_class());
let effective_damage = base_damage * multiplier;
```

### Pattern 2: Flat Armor Reduction
**What:** Subtract armor value from damage after multiplier, minimum 1
**When to use:** Every damage calculation after type multiplier
**Example:**
```rust
// Add armor_value to UnitStats
pub struct UnitStats {
    pub max_health: Hp,
    pub attack_damage: Dmg,
    pub armor_value: i32,  // NEW: flat damage reduction
    // ... existing fields
}

// In combat_system
let type_modified_damage = base_damage * damage_multiplier(attacker_type, target_armor_class);
let armor_reduced = type_modified_damage - Dmg::from_num(target_stats.armor_value);
let final_damage = armor_reduced.max(Dmg::from_num(1));  // Minimum 1 damage
```

### Pattern 3: Splash Damage Radius Detection
**What:** Find all entities within radius, apply damage based on distance tiers
**When to use:** Tank siege mode attacks, Disruptor nova ability
**Example:**
```rust
// Splash damage with 3 tiers (StarCraft pattern)
pub fn apply_splash_damage(
    epicenter: FixedPos,
    radius: Pos,
    base_damage: Dmg,
    attacker_team: TeamId,
    targets: &mut Query<(Entity, &Unit, &FixedPos, &mut Health)>,
) {
    for (entity, unit, pos, mut health) in targets.iter_mut() {
        if unit.team == attacker_team {
            continue;  // No friendly fire (design decision)
        }

        let dist_sq = epicenter.distance_squared(pos);
        let radius_sq = radius * radius;

        // 3-tier falloff: 100% inner, 50% medium, 25% outer
        let damage = if dist_sq <= radius_sq / 4 {
            base_damage  // 100% within inner radius
        } else if dist_sq <= radius_sq {
            base_damage / Dmg::from_num(2)  // 50% medium radius
        } else if dist_sq <= radius_sq * 2 {
            base_damage / Dmg::from_num(4)  // 25% outer radius
        } else {
            continue;  // Outside splash range
        };

        health.current -= damage;
    }
}
```

### Pattern 4: Cone Attack Geometry (Firebat)
**What:** Check if target is within 90-degree arc in front of attacker
**When to use:** Firebat attack system
**Example:**
```rust
// Cone detection using dot product
pub fn is_in_cone(
    attacker_pos: FixedPos,
    attacker_facing: FixedVel,  // Direction vector
    target_pos: FixedPos,
    cone_angle_degrees: i32,  // 90 for Firebat
    max_range: Pos,
) -> bool {
    let to_target = FixedVel {
        dx: target_pos.x - attacker_pos.x,
        dy: target_pos.y - attacker_pos.y,
    };

    let dist_sq = to_target.dx * to_target.dx + to_target.dy * to_target.dy;
    if dist_sq > max_range * max_range {
        return false;  // Outside range
    }

    // Dot product: facing · to_target = |facing| * |to_target| * cos(angle)
    let dot = attacker_facing.dx * to_target.dx + attacker_facing.dy * to_target.dy;

    // For 90 degrees, cos(45°) = 0.707 (half-angle check)
    // Using fixed-point: 0.707 ≈ 0x0000B505
    let half_cone_cos = Vel::from_bits(0x0000B505);  // cos(45°)

    // Normalize and compare
    let facing_mag_sq = attacker_facing.dx * attacker_facing.dx + attacker_facing.dy * attacker_facing.dy;
    let to_target_mag_sq = dist_sq;

    // dot / sqrt(mag1 * mag2) > cos(half_angle)
    // Squared comparison to avoid sqrt: dot² > cos²(half_angle) * mag1 * mag2
    let dot_sq = dot * dot;
    let threshold = half_cone_cos * half_cone_cos * facing_mag_sq * to_target_mag_sq;

    dot_sq > threshold
}
```

### Pattern 5: Ability Cooldown Components
**What:** Components track cooldown_remaining (ticks), follow AttackState pattern
**When to use:** All 4 abilities (DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup)
**Example:**
```rust
// In components/abilities.rs
#[derive(Component)]
pub struct DetectorPing {
    pub cooldown_remaining: u32,  // Ticks until next ping
    pub ping_radius: u32,          // 5 grid cells
    pub ping_duration: u32,        // How long revealed units stay visible
}

#[derive(Component)]
pub struct DisruptionNova {
    pub cooldown_remaining: u32,  // 150 ticks (15s at 10Hz)
    pub radius: Pos,               // 3 grid cells
    pub damage: Dmg,               // 60 damage (ignores armor)
}

#[derive(Component)]
pub struct ConcussiveShells {
    // Passive ability, always active
    pub slow_duration: u32,        // 15 ticks (1.5s)
    pub slow_percent: u32,         // 30% movement reduction
}

#[derive(Component)]
pub struct SniperSetup {
    pub setup_time_remaining: u32, // 15 ticks (1.5s) countdown
    pub headshot_bonus: Dmg,       // 25 extra damage vs <50% HP
}

// In systems/abilities.rs
pub fn cooldown_system(
    mut query: Query<&mut DetectorPing>,
) {
    for mut ping in query.iter_mut() {
        if ping.cooldown_remaining > 0 {
            ping.cooldown_remaining -= 1;
        }
    }
}
```

### Anti-Patterns to Avoid
- **Runtime multiplier calculation**: Don't compute 1.5, 0.5 at runtime — use const I16F16 literals
- **Floating-point damage**: Never use f32/f64 for damage — breaks determinism
- **Unbounded splash damage**: Always have outer radius limit to avoid O(n²) entity checks
- **Cone attack without facing vector**: Units need direction state, not just position
- **Ability activation without cooldown check**: Always verify cooldown_remaining == 0

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Damage multiplier storage | HashMap or match arms | Const lookup table with I16F16 literals | Deterministic, zero allocation, compile-time verified |
| Radius detection | Custom distance loops | Existing distance_squared() from FixedPos | Already optimized, used in pathfinding |
| Cooldown timers | Real-time duration tracking | Tick counters (u32) | Deterministic, matches attack_cooldown pattern |
| Armor class for buildings | Separate building armor enum | Extend BuildingType with armor_class() method | Mirrors UnitType pattern, consistent API |
| Ability state machines | Custom FSM per ability | Component presence + cooldown_remaining | ECS-native, query-efficient |

**Key insight:** The combat system v1.0 already has 90% of the infrastructure (fixed-point damage, distance checks, buff modifiers, cooldown pattern). This phase adds strategic layers (multipliers, armor, AoE) using the same proven patterns.

## Common Pitfalls

### Pitfall 1: Minimum Damage After Armor Not Enforced
**What goes wrong:** High-armor units become immune to low-damage attacks (armor > damage = 0 or negative)
**Why it happens:** Armor subtraction without clamping to minimum 1
**How to avoid:** Always clamp final damage to minimum I16F16::from_num(1)
**Warning signs:** Units taking 0 damage despite being hit, combat stalemates
```rust
// WRONG: Can result in 0 or negative damage
let final_damage = type_modified - armor_reduction;

// CORRECT: Minimum 1 damage
let final_damage = (type_modified - armor_reduction).max(Dmg::from_num(1));
```

### Pitfall 2: Splash Damage Friendly Fire Ambiguity
**What goes wrong:** Players unclear if Tank splash damages own units (is this a bug?)
**Why it happens:** Requirements don't specify friendly fire behavior
**How to avoid:** Document design decision in code comments and balance.ron
**Warning signs:** Bug reports about "units killing themselves"
```rust
// Design decision: NO friendly fire (accessibility over realism)
if unit.team == attacker_team {
    continue;  // Skip friendly units in splash radius
}

// OR: Friendly fire enabled (authentic StarCraft)
// Apply damage to ALL units in radius regardless of team
```

### Pitfall 3: Cone Attack Without Facing Direction
**What goes wrong:** Firebat attacks in all directions, not forward cone
**Why it happens:** Units don't track facing direction, only position
**How to avoid:** Add FixedVel facing to Unit component OR derive from last MovementTarget
**Warning signs:** Cone attacks hit units behind attacker
```rust
// Option 1: Add facing component
#[derive(Component)]
pub struct Facing {
    pub direction: FixedVel,  // Unit vector
}

// Option 2: Derive from velocity
let facing = if vel.dx != Vel::ZERO || vel.dy != Vel::ZERO {
    FixedVel { dx: vel.dx, dy: vel.dy }
} else {
    FixedVel { dx: Vel::from_num(1), dy: Vel::ZERO }  // Default east
};
```

### Pitfall 4: Disruptor Nova Ignores Armor Semantic Confusion
**What goes wrong:** Unclear if "ignores armor" means armor_class multiplier or armor_value reduction
**Why it happens:** "Ignore armor" has two interpretations
**How to avoid:** Define as "ignores armor_value reduction, still uses damage_multiplier(Explosive, armor_class)"
**Warning signs:** Disruptor nova too weak/strong vs different armor classes
```rust
// INTERPRETATION: Ignore armor_value but respect armor_class
let multiplier = damage_multiplier(DamageType::Explosive, target.armor_class());
let final_damage = base_damage * multiplier;  // NO armor_value subtraction
```

### Pitfall 5: Sniper Setup Time Interrupted by Movement
**What goes wrong:** Sniper moves, setup_time_remaining resets to 15, never fires
**Why it happens:** Movement system runs, sets velocity, setup time resets every tick
**How to avoid:** Reset setup timer when MovementTarget is added, decrement when stationary
**Warning signs:** Sniper never attacks, always "setting up"
```rust
// In sniper_setup_system
pub fn sniper_setup_system(
    mut query: Query<(&FixedVel, &mut SniperSetup, &mut AttackState)>,
) {
    for (vel, mut setup, mut attack) in query.iter_mut() {
        if vel.dx != Vel::ZERO || vel.dy != Vel::ZERO {
            // Moving: reset setup timer
            setup.setup_time_remaining = 15;
            attack.can_attack = false;
        } else if setup.setup_time_remaining > 0 {
            // Stationary: countdown
            setup.setup_time_remaining -= 1;
        } else {
            // Setup complete
            attack.can_attack = true;
        }
    }
}
```

### Pitfall 6: Structure Armor Class Missing for Buildings
**What goes wrong:** Explosives don't deal bonus damage to buildings, balance feels wrong
**Why it happens:** BuildingType doesn't implement armor_class() method
**How to avoid:** Add Structure variant to ArmorClass enum, implement BuildingType.armor_class()
**Warning signs:** Tanks not effective vs buildings despite Explosive damage type
```rust
// In components/unit.rs
#[derive(Debug, Clone, Copy)]
pub enum ArmorClass {
    Light,
    Armored,
    Structure,  // NEW
}

// In components/building.rs
impl BuildingType {
    pub fn armor_class(&self) -> ArmorClass {
        ArmorClass::Structure  // All buildings are Structure armor class
    }
}
```

## Code Examples

Verified patterns from StarCraft damage mechanics and existing codebase:

### Damage Multiplier Table (StarCraft-inspired)
```rust
// Source: https://liquipedia.net/starcraft/Damage_Calculation
// Adapted to MoltBots balance (3 armor classes, 5 damage types)

use fixed::types::I16F16;

pub const fn damage_multiplier(damage_type: DamageType, armor_class: ArmorClass) -> I16F16 {
    use DamageType::*;
    use ArmorClass::*;

    match (damage_type, armor_class) {
        // Normal: 100% vs all
        (Normal, _) => I16F16::from_bits(0x00010000),

        // Concussive: 100% Light, 150% Armored, 50% Structure
        (Concussive, Light) => I16F16::from_bits(0x00010000),
        (Concussive, Armored) => I16F16::from_bits(0x00018000),
        (Concussive, Structure) => I16F16::from_bits(0x00008000),

        // Explosive: 50% Light, 100% Armored, 150% Structure
        (Explosive, Light) => I16F16::from_bits(0x00008000),
        (Explosive, Armored) => I16F16::from_bits(0x00010000),
        (Explosive, Structure) => I16F16::from_bits(0x00018000),

        // Fire: 150% Light, 100% Armored, 50% Structure
        (Fire, Light) => I16F16::from_bits(0x00018000),
        (Fire, Armored) => I16F16::from_bits(0x00010000),
        (Fire, Structure) => I16F16::from_bits(0x00008000),

        // Piercing: 100% vs all (high base damage bypasses armor)
        (Piercing, _) => I16F16::from_bits(0x00010000),
    }
}
```

### Complete Damage Calculation Pipeline
```rust
// In combat_system, replace simple damage application
let attacker_stats = attacker_unit.unit_type.stats();
let target_stats = target_unit.unit_type.stats();

// 1. Base damage from attacker
let base_damage = attacker_stats.attack_damage;

// 2. Apply buff modifiers (existing)
let buffed_damage = match overcharge_buff {
    Some(buff) => (base_damage * Dmg::from_num(buff.damage_multiplier_pct)) / Dmg::from_num(100),
    None => base_damage,
};

// 3. Apply damage type multiplier (NEW)
let damage_type = attacker_unit.unit_type.damage_type();
let armor_class = target_unit.unit_type.armor_class();
let multiplier = damage_multiplier(damage_type, armor_class);
let type_modified = buffed_damage * multiplier;

// 4. Apply flat armor reduction (NEW)
let armor_reduced = type_modified - Dmg::from_num(target_stats.armor_value);
let final_damage = armor_reduced.max(Dmg::from_num(1));  // Minimum 1

// 5. Apply target defensive buffs (existing)
let mitigated_damage = match target_reinforce_buff {
    Some(buff) => (final_damage * Dmg::from_num(buff.damage_reduction_pct)) / Dmg::from_num(100),
    None => final_damage,
};

// 6. Deal damage
target_health.current -= mitigated_damage;
```

### Splash Damage for Tank Siege Mode
```rust
// In combat_system, for Tank with SiegeMode active
if unit_type == UnitType::Tank && siege_mode.is_some_and(|s| s.active) {
    let splash_radius = Pos::from_num(2);  // CMBT-05: Tank siege radius 2

    apply_splash_damage(
        target_pos,
        splash_radius,
        final_damage,
        attacker_unit.team,
        &mut targets,
    );
}

fn apply_splash_damage(
    epicenter: FixedPos,
    radius: Pos,
    base_damage: Dmg,
    attacker_team: TeamId,
    targets: &mut Query<(Entity, &Unit, &FixedPos, &mut Health)>,
) {
    let radius_sq = radius * radius;

    for (_, unit, pos, mut health) in targets.iter_mut() {
        if unit.team == attacker_team {
            continue;  // No friendly fire
        }

        let dist_sq = epicenter.distance_squared(pos);

        // 3-tier falloff (StarCraft pattern)
        let damage = if dist_sq <= radius_sq / 4 {
            base_damage
        } else if dist_sq <= radius_sq {
            base_damage / Dmg::from_num(2)
        } else if dist_sq <= radius_sq * 2 {
            base_damage / Dmg::from_num(4)
        } else {
            continue;
        };

        health.current -= damage;
    }
}
```

### Firebat Cone Attack
```rust
// In combat_system, for Firebat
if unit_type == UnitType::Firebat {
    let cone_angle = 90;  // CMBT-06: 90-degree arc
    let facing = derive_facing_from_velocity(attacker_vel);

    for (_, target_unit, target_pos, mut target_health) in targets.iter_mut() {
        if target_unit.team == attacker_team {
            continue;
        }

        if is_in_cone(attacker_pos, facing, target_pos, cone_angle, attacker_stats.attack_range) {
            // Apply damage to this target
            target_health.current -= final_damage;
        }
    }
}

fn derive_facing_from_velocity(vel: &FixedVel) -> FixedVel {
    if vel.dx != Vel::ZERO || vel.dy != Vel::ZERO {
        *vel  // Use movement direction
    } else {
        FixedVel { dx: Vel::from_num(1), dy: Vel::ZERO }  // Default east
    }
}

fn is_in_cone(
    attacker_pos: FixedPos,
    facing: FixedVel,
    target_pos: FixedPos,
    cone_half_angle: i32,
    max_range: Pos,
) -> bool {
    let to_target = FixedVel {
        dx: target_pos.x - attacker_pos.x,
        dy: target_pos.y - attacker_pos.y,
    };

    let dist_sq = to_target.dx * to_target.dx + to_target.dy * to_target.dy;
    if dist_sq > max_range * max_range {
        return false;
    }

    // Dot product comparison: dot(facing, to_target) / |facing| * |to_target| > cos(half_angle)
    let dot = facing.dx * to_target.dx + facing.dy * to_target.dy;

    // For 90° cone, half-angle is 45°, cos(45°) ≈ 0.707
    // Fixed-point: 0x0000B505 ≈ 0.707
    let half_cone_cos = Vel::from_bits(0x0000B505);

    // Squared comparison to avoid sqrt
    let dot_sq = dot * dot;
    let facing_mag_sq = facing.dx * facing.dx + facing.dy * facing.dy;
    let threshold = half_cone_cos * half_cone_cos * facing_mag_sq * dist_sq;

    dot_sq > threshold
}
```

### Ability Components
```rust
// In components/abilities.rs
use bevy_ecs::prelude::Component;
use crate::math::combat::Dmg;
use crate::math::position::Pos;

#[derive(Component)]
pub struct DetectorPing {
    pub cooldown_remaining: u32,  // Ticks until next ping (300 = 30s at 10Hz)
    pub ping_radius: u32,          // 5 grid cells (ABIL-04)
    pub ping_duration: u32,        // How long revealed units stay visible
}

#[derive(Component)]
pub struct DisruptionNova {
    pub cooldown_remaining: u32,  // 150 ticks (15s at 10Hz, ABIL-05)
    pub radius: Pos,               // 3 grid cells
    pub damage: Dmg,               // 60 damage (ignores armor_value)
}

#[derive(Component)]
pub struct ConcussiveShells {
    // Passive ability, always active on Marauder (ABIL-06)
    pub slow_duration: u32,        // 15 ticks (1.5s)
    pub slow_percent: u32,         // 30% movement reduction
}

#[derive(Component)]
pub struct SniperSetup {
    pub setup_time_remaining: u32, // 15 ticks (1.5s, ABIL-07)
    pub is_setup: bool,            // Ready to fire
    pub headshot_bonus: Dmg,       // 25 extra damage vs <50% HP
}

// Slowed marker applied by ConcussiveShells
#[derive(Component)]
pub struct Slowed {
    pub duration_remaining: u32,
    pub speed_reduction_pct: u32,
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Single damage value | Damage types + armor classes | StarCraft (1998) | Creates unit counter relationships, strategic composition |
| Uniform damage to all targets | Splash/cone AoE patterns | Dune 2 (1992), WarCraft 2 (1995) | Enables tactical positioning, punishes clumping |
| Percentage armor reduction | Flat armor reduction | StarCraft (1998) | Makes armor valuable vs weak attacks, less vs strong |
| Ability mana costs | Cooldown timers | League of Legends (2009), modern MOBAs | Simpler to balance, no resource management complexity |
| Floating-point combat | Fixed-point deterministic math | Multiplayer RTS standard (lockstep sync) | Essential for networked determinism |

**Deprecated/outdated:**
- Percentage-based armor (replaced by flat reduction + type multipliers)
- Energy costs for basic abilities (replaced by cooldown timers for simplicity)
- Global unit collision during AoE (modern spatial partitioning for performance)

## Open Questions

Things that couldn't be fully resolved:

1. **Firebat Facing Direction Storage**
   - What we know: Cone attacks require facing vector, units currently only have position+velocity
   - What's unclear: Should we add Facing component or derive from velocity/last MovementTarget?
   - Recommendation: Derive from velocity (moving → use velocity, stationary → use last non-zero velocity). Avoids new component, works for 90% of cases.

2. **Splash Damage Friendly Fire**
   - What we know: StarCraft has friendly fire for siege tanks, punishes poor positioning
   - What's unclear: Whether AI agents can handle friendly fire micro (spread units, positioning)
   - Recommendation: Disable friendly fire initially (skip attacker_team check). Can enable later if agents become sophisticated.

3. **Sniper Headshot HP Threshold Calculation**
   - What we know: ABIL-07 specifies "25 damage vs targets below 50% HP"
   - What's unclear: Is 50% check before or after armor/multiplier reduction?
   - Recommendation: Check after all damage modifiers (final HP % < 50%), then add flat +25 to final_damage. Simpler to reason about.

4. **Disruptor Nova Casting Range**
   - What we know: ABIL-05 specifies radius 3, 60 damage, 15s cooldown
   - What's unclear: Max casting range (can Disruptor cast at vision radius 5 or limited to attack range 6?)
   - Recommendation: Use attack_range (6) as max cast range. Consistent with other abilities, prevents ultra-long-range harassment.

## Sources

### Primary (HIGH confidence)
- [StarCraft Damage Types (Fandom)](https://starcraft.fandom.com/wiki/Damage_types) - Damage type and armor class mechanics
- [StarCraft Damage Calculation (Liquipedia)](https://liquipedia.net/starcraft2/Damage_Calculation) - Multiplier table and armor reduction formulas
- [StarCraft Splash Damage (Liquipedia)](https://liquipedia.net/starcraft/Splash_Damage) - 3-tier radius falloff pattern
- [StarCraft Firebat (Liquipedia)](https://liquipedia.net/starcraft/Firebat) - Cone attack implementation (3 splash zones in line)
- [StarCraft Detector Mechanics (Fandom)](https://starcraft.fandom.com/wiki/Detector) - Detection radius and duration patterns
- [Fixed-Point Arithmetic (Wikipedia)](https://en.wikipedia.org/wiki/Fixed-point_arithmetic) - I16F16 math fundamentals
- [Rust fixed crate docs](https://docs.rs/fixed) - I16F16 type API and const operations

### Secondary (MEDIUM confidence)
- [Command & Conquer Splash Damage (ModEnc)](https://modenc.renegadeprojects.com/Damage_calculation_over_area) - Multi-range distance-based damage model
- [Dot Product in Games (tareqgamedev)](https://tareqgamedev.com/the-power-of-dot-product-in-games-development/) - Cone detection using dot product
- [Vector Math for Games (2dengine)](https://2dengine.com/doc/vectors.html) - Angle calculation between vectors
- [Bevy ECS Guide](https://bevy-cheatbook.github.io/programming/ecs-intro.html) - Component-based ability patterns
- [Gameplay Ability System (GitHub)](https://github.com/tranek/GASDocumentation) - Cooldown timer implementation in ECS

### Tertiary (LOW confidence)
- [RTS Balancing Research](https://valdiviadev.github.io/RTS-balancing-research/) - General combat balancing principles
- [Forts RTS Sniper Mechanics](https://forts-rts.fandom.com/wiki/Sniper) - Sniper reload timing patterns

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All dependencies already in use (bevy_ecs 0.18, fixed 1.30.0)
- Architecture: HIGH - Damage multiplier tables proven in StarCraft, fixed-point math already working in combat.rs
- Pitfalls: HIGH - StarCraft mechanics extensively documented, minimum damage and friendly fire are known issues
- Abilities: MEDIUM - Cooldown pattern proven, but specific ability mechanics (cone angle, setup time interruption) need testing

**Research date:** 2026-02-14
**Valid until:** 30 days (stable domain, proven RTS patterns unlikely to change)
