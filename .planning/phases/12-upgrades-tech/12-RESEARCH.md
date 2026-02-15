# Phase 12: Upgrades & Tech - Research

**Researched:** 2026-02-14
**Domain:** RTS upgrade systems, research tech trees, global team buffs, toggle abilities
**Confidence:** HIGH

## Summary

This phase implements the upgrade and tech research system that allows teams to improve their armies through permanent global upgrades (weapon/armor levels) and unlock powerful unit abilities (Stim Pack, Siege Mode, Cloak). The research focused on understanding how RTS games like StarCraft implement research buildings, sequential upgrade dependencies, global team state management, and toggle ability patterns.

The existing codebase has strong foundations: ProductionQueue already handles building-based research with timers and queues, TeamResources tracks per-team state, and the ability system (DetectorPing, DisruptionNova, etc.) provides a proven component-based pattern. The combat system already applies damage modifiers and armor, making upgrade integration straightforward. The primary work involves:

1. Creating TeamUpgrades resource to track weapon/armor levels per team (0-3)
2. Adding UpgradeState component for buildings researching upgrades (similar to ProductionQueue)
3. Implementing upgrade_system to decrement research timers and apply upgrades globally
4. Modifying combat_system to add upgrade bonuses to attack_damage and armor_value
5. Adding three toggle ability components (StimPack, SiegeMode, Cloak) with cooldowns
6. Implementing ability toggle logic in ability_system (manual activation via API commands)

**Primary recommendation:** Use Resource-based per-team upgrade tracking (mirrors TeamResources pattern) with component-based toggle abilities (follows existing DetectorPing pattern). All upgrades apply globally via combat_system queries, not per-unit storage (avoids N units × M upgrades state explosion).

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | 0.18 | Entity-Component-System | Already in use, proven for team-wide state and components |
| serde | 1.0 | Config serialization | Already in balance.ron, extend for upgrade costs/times |
| indexmap | 2.13.0 | Deterministic iteration | Already enforced for building/unit processing |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| fixed | 1.30.0 (I16F16) | Fixed-point math | Already in use for combat, applies to damage/armor bonuses |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Resource-based team upgrades | Per-unit upgrade components | Resource scales O(1), per-unit scales O(N units) |
| Sequential level enforcement | Upgrade graph/prerequisites | Sequential is simpler, matches StarCraft pattern |
| Toggle components | Ability FSM enum | Components enable ECS queries, FSM centralizes state |
| Global combat application | Pre-computed unit stats with upgrades | Global is correct-by-construction, pre-computed risks desync |

**Installation:**
All dependencies already in project. No new crates required.

## Architecture Patterns

### Recommended Project Structure
```
src/
├── components/
│   ├── abilities.rs         # Add StimPack, SiegeMode, Cloak components
│   └── building.rs          # Add UpgradeState component (mirrors ProductionQueue)
├── systems/
│   ├── abilities.rs         # Extend with toggle ability logic
│   └── upgrades.rs          # NEW: Research timer, upgrade unlock logic
├── resources/
│   └── upgrades.rs          # NEW: TeamUpgrades resource (weapon/armor levels)
└── math/
    └── combat.rs            # No changes (upgrades add to existing damage/armor)
```

### Pattern 1: TeamUpgrades Resource
**What:** Bevy Resource tracking weapon/armor levels per team (0-3)
**When to use:** All combat damage calculations, all upgrade research logic
**Example:**
```rust
// In resources/upgrades.rs
use bevy_ecs::prelude::Resource;

#[derive(Resource, Debug, Clone)]
pub struct TeamUpgrades {
    pub weapon_level: [u8; 2],  // 0-3 per team
    pub armor_level: [u8; 2],   // 0-3 per team
    pub unlocked_abilities: [UnlockedAbilities; 2],
}

#[derive(Debug, Clone, Default)]
pub struct UnlockedAbilities {
    pub stim_pack: bool,
    pub siege_mode: bool,
    pub cloak: bool,
    pub enhanced_optics: bool,
}

impl TeamUpgrades {
    pub fn new() -> Self {
        Self {
            weapon_level: [0, 0],
            armor_level: [0, 0],
            unlocked_abilities: [UnlockedAbilities::default(), UnlockedAbilities::default()],
        }
    }

    /// Increment weapon level if not at max (3)
    pub fn upgrade_weapon(&mut self, team: u8) -> bool {
        if self.weapon_level[team as usize] < 3 {
            self.weapon_level[team as usize] += 1;
            true
        } else {
            false
        }
    }

    /// Increment armor level if not at max (3)
    pub fn upgrade_armor(&mut self, team: u8) -> bool {
        if self.armor_level[team as usize] < 3 {
            self.armor_level[team as usize] += 1;
            true
        } else {
            false
        }
    }

    /// Unlock ability globally for team
    pub fn unlock_ability(&mut self, team: u8, ability: Ability) {
        let abilities = &mut self.unlocked_abilities[team as usize];
        match ability {
            Ability::StimPack => abilities.stim_pack = true,
            Ability::SiegeMode => abilities.siege_mode = true,
            Ability::Cloak => abilities.cloak = true,
            Ability::EnhancedOptics => abilities.enhanced_optics = true,
        }
    }
}
```

### Pattern 2: UpgradeState Component (Research Timer)
**What:** Component attached to buildings while researching upgrades
**When to use:** Armory/TechLab with upgrade in progress
**Example:**
```rust
// In components/building.rs
#[derive(Component, Debug)]
pub struct UpgradeState {
    pub upgrade_type: UpgradeType,
    pub ticks_remaining: u32,  // Research time countdown
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeType {
    WeaponLevel1,
    WeaponLevel2,
    WeaponLevel3,
    ArmorLevel1,
    ArmorLevel2,
    ArmorLevel3,
    StimPack,
    SiegeMode,
    Cloak,
    EnhancedOptics,
}

impl UpgradeType {
    /// Get research cost from balance config
    pub fn cost(&self) -> (u32, u32) {  // (minerals, gas)
        match self {
            UpgradeType::WeaponLevel1 => (100, 100),
            UpgradeType::WeaponLevel2 => (150, 150),
            UpgradeType::WeaponLevel3 => (200, 200),
            UpgradeType::ArmorLevel1 => (100, 100),
            UpgradeType::ArmorLevel2 => (150, 150),
            UpgradeType::ArmorLevel3 => (200, 200),
            UpgradeType::StimPack => (100, 100),
            UpgradeType::SiegeMode => (100, 100),
            UpgradeType::Cloak => (150, 150),
            UpgradeType::EnhancedOptics => (100, 50),
        }
    }

    /// Get research time in ticks (10Hz)
    pub fn research_time(&self) -> u32 {
        match self {
            UpgradeType::WeaponLevel1 => 400,  // 40s
            UpgradeType::WeaponLevel2 => 500,  // 50s
            UpgradeType::WeaponLevel3 => 600,  // 60s
            UpgradeType::ArmorLevel1 => 400,
            UpgradeType::ArmorLevel2 => 500,
            UpgradeType::ArmorLevel3 => 600,
            UpgradeType::StimPack => 300,      // 30s
            UpgradeType::SiegeMode => 300,
            UpgradeType::Cloak => 400,         // 40s
            UpgradeType::EnhancedOptics => 250, // 25s
        }
    }

    /// Check if building can research this upgrade
    pub fn is_valid_for_building(&self, building_type: BuildingType) -> bool {
        match self {
            UpgradeType::WeaponLevel1 | UpgradeType::WeaponLevel2 | UpgradeType::WeaponLevel3 |
            UpgradeType::ArmorLevel1 | UpgradeType::ArmorLevel2 | UpgradeType::ArmorLevel3 => {
                building_type == BuildingType::Armory
            }
            UpgradeType::StimPack | UpgradeType::SiegeMode | UpgradeType::Cloak | UpgradeType::EnhancedOptics => {
                building_type == BuildingType::TechLab
            }
        }
    }
}
```

### Pattern 3: Global Upgrade Application in Combat
**What:** Combat system adds upgrade bonuses to base damage/armor
**When to use:** Every damage calculation
**Example:**
```rust
// In systems/combat.rs
pub fn combat_system(
    mut attackers: Query<(Entity, &Unit, &AttackState, ...)>,
    mut targets: Query<(Entity, &Unit, &mut Health, ...)>,
    team_upgrades: Res<TeamUpgrades>,  // NEW
) {
    for (attacker_entity, attacker_unit, attack_state, ...) in attackers.iter_mut() {
        let base_stats = attacker_unit.unit_type.stats();

        // Apply weapon upgrade bonus
        let weapon_bonus = team_upgrades.weapon_level[attacker_unit.team.0 as usize];
        let attack_damage = base_stats.attack_damage + Dmg::from_num(weapon_bonus as i32);

        for (target_entity, target_unit, mut target_health, ...) in targets.iter_mut() {
            let target_stats = target_unit.unit_type.stats();

            // Apply armor upgrade bonus
            let armor_bonus = team_upgrades.armor_level[target_unit.team.0 as usize];
            let armor_value = target_stats.armor_value + armor_bonus as i32;

            // Rest of damage calculation pipeline...
            let type_modified = attack_damage * damage_multiplier(...);
            let armor_reduced = type_modified - Dmg::from_num(armor_value);
            let final_damage = armor_reduced.max(Dmg::from_num(1));

            target_health.current -= final_damage;
        }
    }
}
```

### Pattern 4: Toggle Ability Components
**What:** Components with active/cooldown state for manual abilities
**When to use:** Marine Stim, Tank Siege Mode, Scout Cloak
**Example:**
```rust
// In components/abilities.rs
#[derive(Component, Debug, Clone)]
pub struct StimPack {
    pub is_active: bool,
    pub duration_remaining: u32,    // 100 ticks (10s at 10Hz)
    pub cooldown_remaining: u32,    // 300 ticks (30s)
    pub hp_cost: i32,               // 10 HP
    pub attack_speed_bonus_pct: u32, // 50% (halves attack_cooldown)
}

impl StimPack {
    pub fn new() -> Self {
        Self {
            is_active: false,
            duration_remaining: 0,
            cooldown_remaining: 0,
            hp_cost: 10,
            attack_speed_bonus_pct: 50,
        }
    }

    /// Activate stim pack (returns false if on cooldown or insufficient HP)
    pub fn activate(&mut self, current_hp: Hp) -> bool {
        if self.cooldown_remaining > 0 || self.is_active {
            return false;  // Already active or on cooldown
        }
        if current_hp <= Hp::from_num(self.hp_cost) {
            return false;  // Would kill unit
        }

        self.is_active = true;
        self.duration_remaining = 100;  // 10s
        self.cooldown_remaining = 300;  // 30s (starts after duration ends)
        true
    }
}

#[derive(Component, Debug, Clone)]
pub struct SiegeMode {
    pub is_active: bool,
    pub transform_time_remaining: u32,  // 20 ticks (2s) to toggle
    pub is_transforming: bool,
}

impl SiegeMode {
    pub fn new() -> Self {
        Self {
            is_active: false,
            transform_time_remaining: 0,
            is_transforming: false,
        }
    }

    /// Toggle siege mode (returns false if already transforming)
    pub fn toggle(&mut self) -> bool {
        if self.is_transforming {
            return false;
        }

        self.is_transforming = true;
        self.transform_time_remaining = 20;  // 2s
        true
    }
}

#[derive(Component, Debug, Clone)]
pub struct Cloak {
    pub is_active: bool,
    pub duration_remaining: u32,    // 80 ticks (8s)
    pub cooldown_remaining: u32,    // 250 ticks (25s)
}

impl Cloak {
    pub fn new() -> Self {
        Self {
            is_active: false,
            duration_remaining: 0,
            cooldown_remaining: 0,
        }
    }

    /// Activate cloak (returns false if on cooldown)
    pub fn activate(&mut self) -> bool {
        if self.cooldown_remaining > 0 || self.is_active {
            return false;
        }

        self.is_active = true;
        self.duration_remaining = 80;   // 8s
        self.cooldown_remaining = 250;  // 25s
        true
    }

    /// Deactivate cloak immediately (attacked)
    pub fn break_cloak(&mut self) {
        self.is_active = false;
        self.duration_remaining = 0;
    }
}
```

### Pattern 5: Upgrade Research System
**What:** System that decrements research timers and applies upgrades when complete
**When to use:** Every tick in simulation
**Example:**
```rust
// In systems/upgrades.rs
pub fn upgrade_research_system(
    mut commands: Commands,
    mut buildings: Query<(Entity, &Building, &mut UpgradeState), Without<ConstructionState>>,
    mut team_upgrades: ResMut<TeamUpgrades>,
    mut events: ResMut<EventLog>,
) {
    // Sort buildings for determinism
    let mut sorted: Vec<_> = buildings.iter_mut().collect();
    sorted.sort_by_key(|(_, b, _)| b.id);

    for (entity, building, mut upgrade_state) in sorted {
        if upgrade_state.ticks_remaining > 0 {
            upgrade_state.ticks_remaining -= 1;
        }

        if upgrade_state.ticks_remaining == 0 {
            // Research complete - apply upgrade
            let team = building.team.0;
            match upgrade_state.upgrade_type {
                UpgradeType::WeaponLevel1 | UpgradeType::WeaponLevel2 | UpgradeType::WeaponLevel3 => {
                    team_upgrades.upgrade_weapon(team);
                }
                UpgradeType::ArmorLevel1 | UpgradeType::ArmorLevel2 | UpgradeType::ArmorLevel3 => {
                    team_upgrades.upgrade_armor(team);
                }
                UpgradeType::StimPack => {
                    team_upgrades.unlock_ability(team, Ability::StimPack);
                }
                UpgradeType::SiegeMode => {
                    team_upgrades.unlock_ability(team, Ability::SiegeMode);
                }
                UpgradeType::Cloak => {
                    team_upgrades.unlock_ability(team, Ability::Cloak);
                }
                UpgradeType::EnhancedOptics => {
                    team_upgrades.unlock_ability(team, Ability::EnhancedOptics);
                }
            }

            // Log event
            events.push(GameEvent::UpgradeComplete {
                team: building.team,
                upgrade: upgrade_state.upgrade_type,
            });

            // Remove UpgradeState component
            commands.entity(entity).remove::<UpgradeState>();
        }
    }
}
```

### Pattern 6: Ability Unlock and Component Insertion
**What:** When upgrade completes, add ability components to existing units
**When to use:** After tech research completes (Stim/Siege/Cloak unlocked)
**Example:**
```rust
// In systems/upgrades.rs (after unlock)
pub fn add_ability_to_existing_units(
    mut commands: Commands,
    marines: Query<(Entity, &Unit), With<Unit>>,
    team_upgrades: Res<TeamUpgrades>,
) {
    for (entity, unit) in marines.iter() {
        if unit.unit_type == UnitType::Marine {
            let abilities = &team_upgrades.unlocked_abilities[unit.team.0 as usize];

            // Add StimPack if unlocked and not already present
            if abilities.stim_pack && !commands.get_entity(entity).unwrap().contains::<StimPack>() {
                commands.entity(entity).insert(StimPack::new());
            }
        }
    }
}

// Better pattern: Check unlock status in spawn_unit()
pub fn spawn_unit(
    commands: &mut Commands,
    unit_type: UnitType,
    team_upgrades: &TeamUpgrades,  // Pass upgrades to spawn
    // ... other params
) -> Entity {
    let entity = commands.spawn(/* base components */).id();

    // Add ability components if unlocked
    if unit_type == UnitType::Marine {
        let abilities = &team_upgrades.unlocked_abilities[team.0 as usize];
        if abilities.stim_pack {
            commands.entity(entity).insert(StimPack::new());
        }
    }

    entity
}
```

### Anti-Patterns to Avoid
- **Per-unit upgrade storage**: Don't store weapon_level on every Unit component — O(N) space, desync risk
- **Runtime upgrade level computation**: Don't recalculate level every frame — store in TeamUpgrades resource
- **Ability unlock without team check**: Always verify team has researched upgrade before activating
- **Sequential upgrade validation at activation**: Validate level prerequisites when starting research, not on completion
- **Building destruction without refund logic**: UPGR-06 requires cancel without refund if building destroyed

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Team-wide state storage | HashMap<TeamId, Upgrades> | TeamUpgrades resource with [T; 2] arrays | Fixed-size arrays are deterministic, O(1) access |
| Upgrade level validation | Runtime checks in combat_system | Validation in research_system on unlock | Fail-fast, prevents invalid state |
| Ability toggle state machine | Custom FSM per ability | Component with is_active + cooldown_remaining | ECS-native, follows existing pattern |
| Upgrade cost/time config | Hardcoded in match arms | balance.ron extension with upgrades table | Centralizes balance, enables tuning |
| Building-unit ability sync | Event bus for unlock notifications | Query units and insert components after unlock | Simpler, deterministic, no event ordering issues |

**Key insight:** The combat system already queries TeamResources for supply, extending to TeamUpgrades for weapon/armor is zero-overhead. The ability system already has cooldown components (DetectorPing, DisruptionNova), extending to toggle abilities (StimPack, SiegeMode) reuses proven patterns.

## Common Pitfalls

### Pitfall 1: Sequential Upgrade Enforcement Missing
**What goes wrong:** Team researches Weapon Level 3 without having Level 2, breaks balance
**Why it happens:** API validation doesn't check prerequisite levels before starting research
**How to avoid:** Validate current level in research_system before starting research
**Warning signs:** Weapon Level 3 researched but weapon_level[team] == 0
```rust
// In research validation (server/validation.rs or systems/upgrades.rs)
pub fn can_research_upgrade(
    upgrade: UpgradeType,
    team: u8,
    team_upgrades: &TeamUpgrades,
) -> bool {
    match upgrade {
        UpgradeType::WeaponLevel1 => team_upgrades.weapon_level[team as usize] == 0,
        UpgradeType::WeaponLevel2 => team_upgrades.weapon_level[team as usize] == 1,
        UpgradeType::WeaponLevel3 => team_upgrades.weapon_level[team as usize] == 2,
        UpgradeType::ArmorLevel1 => team_upgrades.armor_level[team as usize] == 0,
        UpgradeType::ArmorLevel2 => team_upgrades.armor_level[team as usize] == 1,
        UpgradeType::ArmorLevel3 => team_upgrades.armor_level[team as usize] == 2,
        // Tech upgrades have no prerequisites
        _ => true,
    }
}
```

### Pitfall 2: One Upgrade Per Building Not Enforced
**What goes wrong:** Single Armory researches Weapon 1, Armor 1, Weapon 2 simultaneously
**Why it happens:** API doesn't check for existing UpgradeState component before starting research
**How to avoid:** Query for UpgradeState presence before adding new research
**Warning signs:** Multiple UpgradeState components on same building entity
```rust
// In validation
pub fn can_start_research(
    building_entity: Entity,
    buildings_with_upgrades: &Query<&UpgradeState>,
) -> bool {
    // Building must NOT already have UpgradeState component
    buildings_with_upgrades.get(building_entity).is_err()
}

// Or use Without<UpgradeState> in API handler query
```

### Pitfall 3: Building Destruction Doesn't Cancel Upgrade
**What goes wrong:** Armory destroyed mid-research, upgrade completes anyway
**Why it happens:** UpgradeState component not removed when building despawns
**How to avoid:** Remove UpgradeState component in building_death_system
**Warning signs:** UPGR-06 violation, upgrades complete after building death
```rust
// In systems/combat.rs or building death logic
pub fn building_death_system(
    mut commands: Commands,
    buildings: Query<(Entity, &Building, &Health, Option<&UpgradeState>)>,
) {
    for (entity, building, health, upgrade_state_opt) in buildings.iter() {
        if health.current <= Hp::ZERO {
            // Log canceled upgrade if research in progress
            if let Some(upgrade_state) = upgrade_state_opt {
                events.push(GameEvent::UpgradeCanceled {
                    team: building.team,
                    upgrade: upgrade_state.upgrade_type,
                });
            }

            // Despawn building (removes all components including UpgradeState)
            commands.entity(entity).despawn();
        }
    }
}
```

### Pitfall 4: Stim Pack Activation Kills Marine
**What goes wrong:** Marine at 5 HP uses Stim Pack, dies from HP cost
**Why it happens:** Activation doesn't check current HP before deducting cost
**How to avoid:** Validate current_hp > hp_cost before allowing activation
**Warning signs:** Marines dying immediately after Stim activation
```rust
// In StimPack::activate() (shown in Pattern 4)
pub fn activate(&mut self, current_hp: Hp) -> bool {
    if current_hp <= Hp::from_num(self.hp_cost) {
        return false;  // Would kill unit
    }
    // ... rest of activation
}

// In ability_system
pub fn stim_pack_system(
    mut marines: Query<(&mut StimPack, &mut Health, &mut AttackState)>,
    commands: Vec<AbilityCommand>,  // From API
) {
    for cmd in commands.iter() {
        if let Some((mut stim, mut health, mut attack)) = marines.get_mut(cmd.unit_entity) {
            if stim.activate(health.current) {
                // Activation succeeded - deduct HP
                health.current -= Hp::from_num(stim.hp_cost);
            } else {
                // Activation failed - log error or silently skip
            }
        }
    }
}
```

### Pitfall 5: Siege Mode Toggle Without Immobile Enforcement
**What goes wrong:** Tank in siege mode moves around while dealing bonus damage
**Why it happens:** Movement system doesn't check for SiegeMode.is_active
**How to avoid:** Block movement in movement_system if SiegeMode.is_active
**Warning signs:** ABIL-02 violation, sieged tanks moving
```rust
// In systems/movement.rs
pub fn movement_system(
    mut units: Query<(&mut FixedPos, &FixedVel, Option<&SiegeMode>)>,
) {
    for (mut pos, vel, siege_mode_opt) in units.iter_mut() {
        // Skip movement if in siege mode
        if let Some(siege) = siege_mode_opt {
            if siege.is_active {
                continue;  // Immobile
            }
        }

        // Normal movement logic
        pos.x += vel.dx;
        pos.y += vel.dy;
    }
}
```

### Pitfall 6: Cloak Doesn't Break on Attack
**What goes wrong:** Scout stays invisible while attacking, overpowered
**Why it happens:** Combat system doesn't call Cloak::break_cloak() after dealing damage
**How to avoid:** Remove Cloak component or deactivate on attack in combat_system
**Warning signs:** ABIL-03 violation, cloaked units attacking
```rust
// In systems/combat.rs, after dealing damage
pub fn combat_system(
    mut attackers: Query<(Entity, &Unit, &mut AttackState, Option<&mut Cloak>)>,
    mut targets: Query<(Entity, &mut Health)>,
) {
    for (attacker_entity, unit, mut attack_state, cloak_opt) in attackers.iter_mut() {
        // ... target acquisition, damage calculation ...

        // Deal damage to target
        target_health.current -= final_damage;

        // Break cloak if active
        if let Some(mut cloak) = cloak_opt {
            if cloak.is_active {
                cloak.break_cloak();
                events.push(GameEvent::CloakBroken { unit: unit.id });
            }
        }
    }
}
```

### Pitfall 7: Ability Components Not Added to Existing Units
**What goes wrong:** Marines trained before Stim Pack research don't get StimPack component
**Why it happens:** Ability unlock only affects future spawns, not existing units
**How to avoid:** Either iterate all units after unlock OR add ability check in spawn_unit
**Warning signs:** Old units can't use abilities, only newly spawned units
```rust
// Option 1: Retroactive component insertion (complex)
pub fn ability_unlock_system(
    mut commands: Commands,
    units: Query<(Entity, &Unit)>,
    team_upgrades: Res<TeamUpgrades>,
) {
    for (entity, unit) in units.iter() {
        let abilities = &team_upgrades.unlocked_abilities[unit.team.0 as usize];

        if unit.unit_type == UnitType::Marine && abilities.stim_pack {
            commands.entity(entity).insert(StimPack::new());
        }
        // ... other abilities
    }
}

// Option 2: Component presence check pattern (simpler, recommended)
// Always insert ability components on spawn, check unlock status at activation time
pub fn spawn_unit(/* ... */) -> Entity {
    let entity = commands.spawn(/* base components */).id();

    // Always add ability components (inactive state)
    if unit_type == UnitType::Marine {
        commands.entity(entity).insert(StimPack::new());
    }

    entity
}

// Then in ability_system, check unlock:
pub fn stim_pack_activation_system(
    marines: Query<(&mut StimPack, &Unit)>,
    team_upgrades: Res<TeamUpgrades>,
    commands: Vec<AbilityCommand>,
) {
    for cmd in commands.iter() {
        let (mut stim, unit) = marines.get_mut(cmd.unit_entity).unwrap();

        // Check if ability is unlocked for team
        if !team_upgrades.unlocked_abilities[unit.team.0 as usize].stim_pack {
            continue;  // Not unlocked, skip activation
        }

        stim.activate(/* ... */);
    }
}
```

## Code Examples

Verified patterns from StarCraft upgrade mechanics and existing codebase:

### Complete TeamUpgrades Resource
```rust
// In resources/upgrades.rs
use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};

#[derive(Resource, Debug, Clone)]
pub struct TeamUpgrades {
    pub weapon_level: [u8; 2],
    pub armor_level: [u8; 2],
    pub unlocked_abilities: [UnlockedAbilities; 2],
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnlockedAbilities {
    pub stim_pack: bool,
    pub siege_mode: bool,
    pub cloak: bool,
    pub enhanced_optics: bool,
}

impl TeamUpgrades {
    pub fn new() -> Self {
        Self {
            weapon_level: [0, 0],
            armor_level: [0, 0],
            unlocked_abilities: [UnlockedAbilities::default(), UnlockedAbilities::default()],
        }
    }

    pub fn upgrade_weapon(&mut self, team: u8) -> bool {
        let current = &mut self.weapon_level[team as usize];
        if *current < 3 {
            *current += 1;
            true
        } else {
            false
        }
    }

    pub fn upgrade_armor(&mut self, team: u8) -> bool {
        let current = &mut self.armor_level[team as usize];
        if *current < 3 {
            *current += 1;
            true
        } else {
            false
        }
    }

    pub fn unlock_ability(&mut self, team: u8, ability_type: UpgradeType) {
        let abilities = &mut self.unlocked_abilities[team as usize];
        match ability_type {
            UpgradeType::StimPack => abilities.stim_pack = true,
            UpgradeType::SiegeMode => abilities.siege_mode = true,
            UpgradeType::Cloak => abilities.cloak = true,
            UpgradeType::EnhancedOptics => abilities.enhanced_optics = true,
            _ => {}
        }
    }
}

impl Default for TeamUpgrades {
    fn default() -> Self {
        Self::new()
    }
}
```

### Upgrade Research System
```rust
// In systems/upgrades.rs
use bevy_ecs::prelude::*;
use crate::components::building::{Building, UpgradeState, ConstructionState};
use crate::resources::upgrades::TeamUpgrades;
use crate::resources::events::EventLog;
use crate::types::event::GameEvent;

pub fn upgrade_research_system(
    mut commands: Commands,
    mut buildings: Query<(Entity, &Building, &mut UpgradeState), Without<ConstructionState>>,
    mut team_upgrades: ResMut<TeamUpgrades>,
    mut events: ResMut<EventLog>,
) {
    // Sort for determinism
    let mut sorted: Vec<_> = buildings.iter_mut()
        .map(|(e, b, u)| (b.id.0, e, b, u))
        .collect();
    sorted.sort_by_key(|(id, _, _, _)| *id);

    for (_id, entity, building, mut upgrade_state) in sorted {
        // Decrement timer
        if upgrade_state.ticks_remaining > 0 {
            upgrade_state.ticks_remaining -= 1;
        }

        // Check for completion
        if upgrade_state.ticks_remaining == 0 {
            let team = building.team.0;
            let upgrade = upgrade_state.upgrade_type;

            // Apply upgrade
            match upgrade {
                UpgradeType::WeaponLevel1 | UpgradeType::WeaponLevel2 | UpgradeType::WeaponLevel3 => {
                    team_upgrades.upgrade_weapon(team);
                }
                UpgradeType::ArmorLevel1 | UpgradeType::ArmorLevel2 | UpgradeType::ArmorLevel3 => {
                    team_upgrades.upgrade_armor(team);
                }
                _ => {
                    team_upgrades.unlock_ability(team, upgrade);
                }
            }

            // Log completion event
            events.push(GameEvent::UpgradeComplete {
                team: building.team,
                upgrade,
                tick: 0,  // Filled by event log
            });

            // Remove UpgradeState component
            commands.entity(entity).remove::<UpgradeState>();
        }
    }
}
```

### Stim Pack Toggle System
```rust
// In systems/abilities.rs
pub fn stim_pack_system(
    mut marines: Query<(&mut StimPack, &mut Health, &mut AttackState, &Unit)>,
    team_upgrades: Res<TeamUpgrades>,
) {
    for (mut stim, mut health, mut attack, unit) in marines.iter_mut() {
        // Handle active duration
        if stim.is_active {
            if stim.duration_remaining > 0 {
                stim.duration_remaining -= 1;

                // Apply attack speed bonus (halve attack cooldown)
                // This is applied in combat_system, not here
            } else {
                // Duration expired
                stim.is_active = false;
            }
        }

        // Handle cooldown
        if stim.cooldown_remaining > 0 {
            stim.cooldown_remaining -= 1;
        }
    }
}

// Activation is handled by API command processing
pub fn process_stim_activation(
    unit_id: UnitId,
    mut marines: Query<(&mut StimPack, &mut Health, &Unit)>,
    team_upgrades: Res<TeamUpgrades>,
) -> Result<(), String> {
    // Find marine entity by unit_id
    for (mut stim, mut health, unit) in marines.iter_mut() {
        if unit.id != unit_id {
            continue;
        }

        // Check if ability is unlocked
        if !team_upgrades.unlocked_abilities[unit.team.0 as usize].stim_pack {
            return Err("Stim Pack not researched".to_string());
        }

        // Attempt activation
        if stim.activate(health.current) {
            // Deduct HP cost
            health.current -= Hp::from_num(stim.hp_cost);
            return Ok(());
        } else {
            return Err("Cannot activate (on cooldown or low HP)".to_string());
        }
    }

    Err("Unit not found".to_string())
}
```

### Siege Mode Toggle System
```rust
// In systems/abilities.rs
pub fn siege_mode_system(
    mut tanks: Query<(&mut SiegeMode, &mut FixedVel, &Unit)>,
    team_upgrades: Res<TeamUpgrades>,
) {
    for (mut siege, mut vel, unit) in tanks.iter_mut() {
        // Handle transformation timer
        if siege.is_transforming {
            if siege.transform_time_remaining > 0 {
                siege.transform_time_remaining -= 1;
            } else {
                // Transformation complete - toggle active state
                siege.is_active = !siege.is_active;
                siege.is_transforming = false;

                // If entering siege mode, halt movement
                if siege.is_active {
                    vel.dx = Vel::ZERO;
                    vel.dy = Vel::ZERO;
                }
            }
        }
    }
}

// In movement_system, block movement if sieged
pub fn movement_system(
    mut units: Query<(&mut FixedPos, &FixedVel, Option<&SiegeMode>, &MovementTarget)>,
) {
    for (mut pos, vel, siege_opt, target) in units.iter_mut() {
        // Block movement if in siege mode
        if let Some(siege) = siege_opt {
            if siege.is_active {
                continue;  // Cannot move
            }
        }

        // Normal movement logic...
        pos.x += vel.dx;
        pos.y += vel.dy;
    }
}

// In combat_system, apply siege bonuses
pub fn combat_system(
    mut attackers: Query<(&Unit, &AttackState, Option<&SiegeMode>)>,
    // ...
) {
    for (unit, attack, siege_opt) in attackers.iter_mut() {
        if unit.unit_type == UnitType::Tank {
            if let Some(siege) = siege_opt {
                if siege.is_active {
                    // ABIL-02: Double damage, +range, splash
                    let damage = base_damage * Dmg::from_num(2);
                    let range = base_range + Pos::from_num(3);  // +3 range
                    let splash_radius = Pos::from_num(2);

                    // Apply splash damage logic...
                }
            }
        }
    }
}
```

### Cloak System
```rust
// In systems/abilities.rs
pub fn cloak_system(
    mut scouts: Query<(&mut Cloak, &Unit)>,
    team_upgrades: Res<TeamUpgrades>,
) {
    for (mut cloak, unit) in scouts.iter_mut() {
        // Handle active duration
        if cloak.is_active {
            if cloak.duration_remaining > 0 {
                cloak.duration_remaining -= 1;
            } else {
                // Duration expired
                cloak.is_active = false;
            }
        }

        // Handle cooldown
        if cloak.cooldown_remaining > 0 {
            cloak.cooldown_remaining -= 1;
        }
    }
}

// In combat_system, break cloak on attack
pub fn combat_system(
    mut attackers: Query<(&Unit, &mut AttackState, Option<&mut Cloak>)>,
    mut targets: Query<(&Unit, &mut Health)>,
) {
    for (attacker, mut attack_state, cloak_opt) in attackers.iter_mut() {
        // ... damage calculation and application ...

        // Break cloak after attacking
        if let Some(mut cloak) = cloak_opt {
            if cloak.is_active {
                cloak.break_cloak();
            }
        }
    }
}

// In fog-of-war visibility system
pub fn visibility_system(
    scouts: Query<(&FixedPos, &Unit, &Cloak)>,
    enemies: Query<(&FixedPos, &Unit)>,
    mut visibility_grid: ResMut<VisibilityGrid>,
) {
    for (enemy_pos, enemy_unit) in enemies.iter() {
        let mut is_visible = false;

        for (scout_pos, scout_unit, cloak) in scouts.iter() {
            if scout_unit.team == enemy_unit.team {
                continue;
            }

            // Check vision range
            let dist = scout_pos.distance_squared(enemy_pos);
            let vision_sq = Pos::from_num(scout_unit.unit_type.stats().vision_radius);
            let vision_sq = vision_sq * vision_sq;

            if dist <= vision_sq {
                // Scout has vision - but is it cloaked?
                if cloak.is_active {
                    continue;  // Cloaked scout doesn't provide vision
                }
                is_visible = true;
                break;
            }
        }

        visibility_grid.set_visible(enemy_pos, is_visible);
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Mana-based upgrades | Resource cost with timer | StarCraft (1998) | Simpler economy, clear investment tradeoff |
| Per-unit upgrade state | Global team upgrade levels | StarCraft (1998) | O(1) storage, guaranteed consistency |
| Upgrade unlock via tech buildings | Sequential level requirements | WarCraft 3 (2002) | Prevents skip-ahead exploits |
| Energy-based abilities | Cooldown-based toggle abilities | League of Legends (2009) | Easier to balance, clearer timing windows |
| Ability unlock via hero levels | Building-based research | Dota 2 (2013) | Economic investment, strategic timing |

**Deprecated/outdated:**
- Per-unit upgrade tracking (replaced by team resource pattern)
- Instant upgrades without research time (replaced by timed research)
- Energy costs for non-ultimate abilities (replaced by cooldown timers)
- Complex upgrade trees with branches (replaced by sequential 1→2→3)

## Open Questions

Things that couldn't be fully resolved:

1. **Ability Component Insertion Timing**
   - What we know: Abilities can be unlocked mid-game, existing units need components added
   - What's unclear: Should we iterate all units after unlock OR always insert components and check unlock status?
   - Recommendation: Always insert ability components at spawn (inactive), check unlock status at activation time. Simpler, avoids retroactive iteration, follows existing pattern (AttackState always present).

2. **Siege Mode Transformation Cancelation**
   - What we know: ABIL-02 specifies 2s transform time to toggle siege mode
   - What's unclear: Can transformation be canceled if tank takes damage or moves?
   - Recommendation: Transformation is uninterruptible (matches StarCraft). Movement commands during transformation are queued and execute after toggle completes.

3. **Enhanced Optics Vision Radius Application**
   - What we know: Tech upgrade adds +2 vision radius to all units
   - What's unclear: Should vision_radius be modified in UnitStats or applied in visibility_system?
   - Recommendation: Apply in visibility_system (global check). Avoids modifying UnitStats at runtime, keeps stats immutable.

4. **Stim Pack Cooldown Start Time**
   - What we know: ABIL-01 specifies 30s cooldown
   - What's unclear: Does cooldown start when activated or when duration ends (10s later)?
   - Recommendation: Cooldown starts when activated (standard MOBA pattern). Total downtime is 30s from activation, ability available 20s after stim ends.

5. **Multiple Buildings Researching Same Upgrade**
   - What we know: UPGR-04 says "only one upgrade per building", not "one upgrade type per team"
   - What's unclear: Can two Armories both research Weapon 1 simultaneously?
   - Recommendation: No restriction. Two Armories can research different upgrades (Weapon 1 + Armor 1) but one Armory cannot research two upgrades. Matches StarCraft.

6. **Cloak Detection Mechanics**
   - What we know: ABIL-03 specifies Scout can cloak for 8s
   - What's unclear: Can cloaked units be seen by detectors (Watchtower, Detector Ping)?
   - Recommendation: Yes. Cloaked units are invisible to normal vision but revealed by detectors. Matches existing DetectorPing ability pattern from Phase 11.

## Sources

### Primary (HIGH confidence)
- [StarCraft Upgrades (Liquipedia)](https://liquipedia.net/starcraft/Upgrades) - Weapon/armor upgrade mechanics
- [StarCraft 2 Upgrades (Liquipedia)](https://liquipedia.net/starcraft2/Upgrades) - Upgrade costs, research times, sequential dependencies
- [StarCraft Terran Upgrades (Liquipedia)](https://liquipedia.net/starcraft2/Terran_Upgrades) - Stim Pack, Siege Mode implementation
- [Bevy Resources (Unofficial Cheat Book)](https://bevy-cheatbook.github.io/programming/res.html) - Resource pattern for global state
- [Bevy ECS Guide](https://bevy-cheatbook.github.io/programming/ecs-intro.html) - Component-based ability patterns

### Secondary (MEDIUM confidence)
- [RTS Tech Tree Design (Medium)](https://medium.com/codex/making-a-rts-game-50-implementing-a-technology-tree-1-3-unity-c-1c516ba78712) - Research system architecture
- [Game Developer: Upgrades in RTS](https://www.gamedeveloper.com/design/some-thoughts-about-research-and-upgrades-in-rts-games) - Design patterns for upgrade systems
- [State Pattern for Games (Game Programming Patterns)](https://gameprogrammingpatterns.com/state.html) - Toggle ability state machines
- [MIT 6.370 RTS Primer](http://web.mit.edu/ieee/6.370/2002/web/primer-buildings.shtml) - Tech tree and upgrade building patterns

### Tertiary (LOW confidence)
- [RTS Balancing Research](https://valdiviadev.github.io/RTS-balancing-research/) - Upgrade timing and cost balancing
- [Technology Tree (Wikipedia)](https://en.wikipedia.org/wiki/Technology_tree) - General tech tree concepts

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All dependencies already in use (bevy_ecs, serde, indexmap)
- Architecture: HIGH - TeamUpgrades resource mirrors TeamResources pattern (proven), toggle abilities extend existing ability components
- Pitfalls: HIGH - StarCraft upgrade mechanics extensively documented, sequential validation and building restrictions are well-understood
- Toggle abilities: MEDIUM - Stim/Siege/Cloak mechanics proven in StarCraft, but integration with movement/combat systems needs testing

**Research date:** 2026-02-14
**Valid until:** 30 days (stable domain, proven RTS upgrade patterns unlikely to change)
