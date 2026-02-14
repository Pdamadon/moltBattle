# Phase 10: Production & Unit Types - Research

**Researched:** 2026-02-14
**Domain:** RTS production systems, supply mechanics, unit diversity, damage/armor systems
**Confidence:** HIGH

## Summary

This phase expands the existing production system (Phase 9) to add supply-gating, 9 distinct unit types with armor/damage mechanics, rally points, and production cancellation. The research focused on understanding proven RTS patterns from StarCraft, examining Bevy ECS patterns for complex state management, and identifying standard approaches for unit diversity and balance.

The existing codebase has strong foundations: ProductionQueue already processes units sequentially, NextUnitId counters exist for dynamic spawning, and TeamResources tracks supply_used/supply_cap arrays. The primary work involves:
1. Expanding UnitType enum from 5 to 9 variants (Marine, Marauder, Tank, Firebat, Scout, Disruptor, Sniper, Worker)
2. Adding armor class and damage type systems for combat differentiation
3. Implementing supply-blocking logic in production_system
4. Adding rally point mechanics (RallyPoint component + auto-move on spawn)
5. Production cancellation with 75% resource refunds (standard RTS pattern)

**Primary recommendation:** Use component-based approach for unit abilities (SiegeMode, CloakState, DisruptorNova components) rather than enum-based ability systems. This follows Bevy's composition-over-inheritance philosophy and enables efficient ECS queries for system processing.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | 0.15 | Entity-Component-System | Already in use, proven for deterministic game logic |
| fixed | (I20F12, I16F16) | Fixed-point math | Already in use for positions/combat, essential for determinism |
| IndexMap/BTreeMap | latest | Ordered collections | Already enforced for deterministic iteration |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| serde | latest | Serialization for balance configs | Already used in balance.ron for unit stats |
| ron | latest | Config file format | Already used for balance.ron, extend for unit-specific data |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Components for abilities | Enum-based ability system | Components enable efficient ECS queries, enums are simpler but less flexible |
| Fixed production times | Dynamic build time formulas | Fixed times from balance.ron simpler and more predictable for balance |
| Per-unit supply costs | Uniform supply costs | Per-unit costs add strategic depth (heavy units cost more supply) |

**Installation:**
All dependencies already in project. No new crates required.

## Architecture Patterns

### Recommended Project Structure
```
src/
├── components/
│   ├── unit.rs              # UnitType enum, ArmorClass, DamageType
│   ├── abilities.rs         # SiegeMode, CloakState, DisruptorNova components
│   └── building.rs          # Add RallyPoint component
├── systems/
│   ├── production.rs        # Extend with supply-blocking, rally points
│   ├── siege_mode.rs        # Toggle system for Tank siege mechanics
│   └── abilities.rs         # Cloak, detector ping, disruption nova
└── resources/
    └── economy.rs           # Supply tracking already exists
```

### Pattern 1: Supply Gating in Production System
**What:** Check supply_used < supply_cap before spawning units, block production if at cap
**When to use:** Every unit production completion (when timer reaches 0)
**Example:**
```rust
// In production_system, before spawning unit
if resources.supply_used[team as usize] + unit_supply_cost > resources.supply_cap[team as usize] {
    // Keep timer at 0, retry next tick
    queue.current_timer = Some(0);
    continue;
}

// After successful spawn, increment supply
resources.supply_used[team as usize] += unit_supply_cost;
```

### Pattern 2: Component-Based Abilities
**What:** Special abilities as separate components, not embedded in Unit
**When to use:** Any unit with toggleable state (siege, cloak) or special attacks
**Example:**
```rust
#[derive(Component)]
pub struct SiegeMode {
    pub active: bool,
    pub transition_timer: Option<u32>,  // Ticks remaining in mode switch
}

#[derive(Component)]
pub struct CloakState {
    pub cloaked: bool,
    pub energy: u32,  // Drains while cloaked
}

// System queries specific ability components
fn siege_mode_system(
    mut query: Query<(&Unit, &mut SiegeMode, &mut AttackState)>,
) {
    // Process only units with SiegeMode component
}
```

### Pattern 3: Rally Point Auto-Move
**What:** Store rally point on production building, apply MovementTarget to spawned units
**When to use:** When spawning units from buildings with rally points set
**Example:**
```rust
#[derive(Component)]
pub struct RallyPoint {
    pub position: (usize, usize),
}

// In production_system, after spawning unit
if let Some(rally_point) = rally_point_opt {
    // Calculate A* path to rally point
    let path = pathfind(spawn_pos, rally_point.position);
    commands.entity(unit_entity).insert(MovementTarget { path, path_index: 0 });
}
```

### Pattern 4: Production Cancellation with Refunds
**What:** Remove item from queue, refund 75% of minerals/gas (rounded down), free supply
**When to use:** Agent CancelProduction action
**Example:**
```rust
// Cancel first item in queue (index 0)
let unit_type = queue.queue.remove(0);
let cost = balance.units[unit_type].cost;

// Refund 75% (rounded down)
resources.add_minerals(team, (cost.minerals * 3) / 4);
resources.add_gas(team, (cost.gas * 3) / 4);

// Reset timer if this was current production
if queue.current_timer.is_some() {
    queue.current_timer = None;
}
```

### Pattern 5: Armor Class and Damage Type Interactions
**What:** Each unit has ArmorClass (Light/Armored), damage types deal different % based on target armor
**When to use:** Combat damage calculation
**Example:**
```rust
#[derive(Clone, Copy)]
pub enum ArmorClass { Light, Armored }

#[derive(Clone, Copy)]
pub enum DamageType {
    Normal,      // 100% to all
    Concussive,  // 100% to Light, 50% to Armored (+ slow effect)
    Explosive,   // 50% to Light, 100% to Armored (+ splash)
    Fire,        // 100% to Light, 50% to Armored (+ AoE cone)
    Piercing,    // 100% to all (sniper ignore-armor semantics via high base damage)
}

// In combat system
let damage_multiplier = match (attacker.damage_type, target.armor_class) {
    (DamageType::Concussive, ArmorClass::Armored) => 0.5,
    (DamageType::Explosive, ArmorClass::Light) => 0.5,
    (DamageType::Fire, ArmorClass::Armored) => 0.5,
    _ => 1.0,  // Normal or matching type
};
let final_damage = base_damage * damage_multiplier;
```

### Anti-Patterns to Avoid
- **Embedding all abilities in UnitType enum**: Makes unit.rs bloated and prevents efficient ECS queries (would need to match on every unit type)
- **Supply increment before spawn**: If spawn fails (no walkable cell), supply would be incorrectly incremented
- **Hardcoded building-to-unit mappings**: Use balance.ron to map unit types to required buildings for flexibility
- **Respawn logic for dead units**: Phase requirements explicitly state "dead units permanently removed" (UNIT-03)

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Supply cap tracking | Custom per-unit supply arrays | TeamResources.supply_used/supply_cap arrays | Already exists, deterministic u32 arrays |
| Unit death removal | Complex corpse/respawn systems | Remove entity completely on death | Requirements state no free respawns |
| Rally point pathfinding | Custom waypoint logic | Existing A* + MovementTarget component | Reuse proven pathfinding from Phase 2 |
| Building-to-unit validation | Hardcoded match statements | Balance config lookups + prerequisite checks | Already implemented in Phase 9 for buildings |
| Damage calculations | Ad-hoc multiplier logic | Table-based armor/damage lookups | Proven pattern from StarCraft, easy to balance |

**Key insight:** The codebase already has most infrastructure (NextUnitId counters, ProductionQueue, A* pathfinding, TeamResources). This phase is about expanding existing systems with more data (9 unit types, armor/damage tables) rather than inventing new architectures.

## Common Pitfalls

### Pitfall 1: Supply Deadlock on Building Destruction
**What goes wrong:** Supply Depot destroyed, supply_cap drops below supply_used, production blocked forever
**Why it happens:** supply_cap can decrease (building destroyed) but supply_used only decreases on unit death
**How to avoid:** Clamp supply_used to supply_cap when supply_cap decreases
**Warning signs:** Production blocked despite resources, supply_used > supply_cap in TeamResources
```rust
// When building with provides_supply is destroyed
resources.supply_cap[team] -= provides_supply;
resources.supply_used[team] = resources.supply_used[team].min(resources.supply_cap[team]);
```

### Pitfall 2: Rally Point Pathfinding Failures
**What goes wrong:** Rally point set to unwalkable cell (building, obstacle), units stuck at spawn
**Why it happens:** No validation when setting rally point
**How to avoid:** Validate rally point is walkable when set, clear rally point if target becomes unwalkable
**Warning signs:** Units spawn but don't move, MovementTarget path is empty
```rust
// Validate rally point on SetRallyPoint action
if !map.is_walkable(rally_x, rally_y) {
    return Err("Rally point not walkable");
}
```

### Pitfall 3: Siege Mode Friendly Fire
**What goes wrong:** Siege Tanks damage own units with splash, players confused why units die
**Why it happens:** Splash damage affects all entities in radius without team filtering
**How to avoid:** Document friendly fire in Tank description, OR filter friendly units from splash (design decision)
**Warning signs:** Siege Tanks killing own units, unclear if bug or intended
```rust
// Design choice: Include friendly fire (authentic to StarCraft)
// OR filter it out for accessibility
for target in entities_in_radius {
    if splash_affects_allies || target.team != attacker.team {
        apply_damage(target, splash_damage);
    }
}
```

### Pitfall 4: Supply Cost on Death Not Freed
**What goes wrong:** Units die, supply_used never decreases, eventually can't produce units
**Why it happens:** Death system doesn't decrement supply_used
**How to avoid:** Add death_system that decrements supply when removing Dead entities
**Warning signs:** supply_used continuously increases, never resets
```rust
// In death_system, when removing entity
let unit_supply_cost = balance.units[unit_type].cost.supply;
resources.supply_used[team] -= unit_supply_cost;
commands.entity(entity).despawn();
```

### Pitfall 5: Production Cancel During Spawn Tick
**What goes wrong:** Cancel action arrives on tick when timer=0, unit spawns then refund given (resource dupe)
**Why it happens:** Production system runs before action processing, timing race
**How to avoid:** Check if current_timer.is_some() before refunding (None means already spawned)
**Warning signs:** Resources increase unexpectedly, duplicate units
```rust
// In cancel handler
if queue.current_timer.is_none() && queue.queue.is_empty() {
    return Err("Nothing to cancel"); // Unit already spawned
}
```

## Code Examples

Verified patterns from existing codebase and StarCraft design:

### Supply Cap Management
```rust
// In TeamResources
pub fn can_afford_unit(&self, team: u8, unit_type: &UnitType, balance: &BalanceConfig) -> bool {
    let cost = balance.units[unit_type].cost;
    self.get_minerals(team) >= cost.minerals as i32 &&
    self.get_gas(team) >= cost.gas as i32 &&
    self.supply_used[team as usize] + cost.supply <= self.supply_cap[team as usize]
}

pub fn free_supply(&mut self, team: u8, amount: u32) {
    self.supply_used[team as usize] = self.supply_used[team as usize].saturating_sub(amount);
}
```

### Unit Type Expansion
```rust
// In components/unit.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnitType {
    Worker,
    Marine,
    Marauder,
    Tank,
    Firebat,
    Scout,
    Disruptor,
    Sniper,
}

#[derive(Debug, Clone, Copy)]
pub enum ArmorClass { Light, Armored }

#[derive(Debug, Clone, Copy)]
pub enum DamageType { Normal, Concussive, Explosive, Fire, Piercing }

impl UnitType {
    pub fn armor_class(&self) -> ArmorClass {
        match self {
            UnitType::Worker | UnitType::Marine | UnitType::Firebat | UnitType::Scout => ArmorClass::Light,
            UnitType::Marauder | UnitType::Tank | UnitType::Disruptor | UnitType::Sniper => ArmorClass::Armored,
        }
    }

    pub fn damage_type(&self) -> DamageType {
        match self {
            UnitType::Marine => DamageType::Normal,
            UnitType::Marauder => DamageType::Concussive,
            UnitType::Tank => DamageType::Explosive,
            UnitType::Firebat => DamageType::Fire,
            UnitType::Sniper => DamageType::Piercing,
            _ => DamageType::Normal,
        }
    }
}
```

### Building-to-Unit Production Mapping
```rust
// In balance.ron (extend building stats)
buildings: {
    "TownHall": (
        // ... existing stats
        produces: ["Worker"],
    ),
    "Barracks": (
        // ... existing stats
        produces: ["Marine", "Marauder", "Scout"],
    ),
    "Armory": (
        // ... existing stats
        produces: ["Tank", "Firebat"],
    ),
    "TechLab": (
        // ... existing stats
        produces: ["Disruptor", "Sniper"],
    ),
}

// Validation in action handler
fn validate_produce(building_type: BuildingType, unit_type: &str, balance: &BalanceConfig) -> bool {
    balance.buildings[building_type.balance_key()]
        .produces
        .contains(&unit_type.to_string())
}
```

### Siege Mode Toggle Component
```rust
// In components/abilities.rs
#[derive(Component)]
pub struct SiegeMode {
    pub active: bool,
    pub transition_timer: Option<u32>,  // Some(ticks) during mode switch, None when stable
}

// In systems/siege_mode.rs
pub fn siege_mode_system(
    mut query: Query<(&mut SiegeMode, &mut AttackState, &MovementTarget), With<Alive>>,
) {
    for (mut siege, mut attack, movement) in query.iter_mut() {
        // Handle transition timer
        if let Some(timer) = siege.transition_timer {
            if timer > 0 {
                siege.transition_timer = Some(timer - 1);
                continue; // Can't attack or move during transition
            } else {
                // Transition complete
                siege.active = !siege.active;
                siege.transition_timer = None;
            }
        }

        // Update attack stats based on mode
        if siege.active {
            attack.damage *= 2.0;  // Double damage in siege mode
            attack.range *= 2.0;   // Extended range
            // Block movement (check in movement_system)
        }
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Free unit respawns | Permanent unit death | v2.0 design | Forces resource management, every battle matters |
| Uniform damage to all armor | Armor class + damage type | StarCraft (1998) | Creates unit counter relationships, strategic composition |
| Unlimited supply | Supply cap system | Dune 2 (1992) | Controls match pacing, prevents early snowball |
| Manual unit rallying | Rally point auto-move | WarCraft 2 (1995) | Reduces micro-management, improves UX |
| Single production queue | Multi-building queues | Command & Conquer (1995) | Enables production scaling with economy |

**Deprecated/outdated:**
- Global unit cap (replaced by supply system with building-based scaling)
- Unit experience/leveling in RTS (Relic games tried this, added complexity without strategic depth)
- Free worker respawns (v1.0 had auto-respawn, v2.0 requires production)

## Open Questions

Things that couldn't be fully resolved:

1. **Siege Mode Friendly Fire**
   - What we know: StarCraft has friendly fire for splash damage (authentic, punishes stacking)
   - What's unclear: Whether this is too punishing for AI agents (no human micro to spread units)
   - Recommendation: Implement friendly fire initially, can disable if agents struggle excessively

2. **Supply Cap Maximum (100)**
   - What we know: Requirements specify max cap 100, starting 10, +10 per building
   - What's unclear: Rationale for 100 cap (10 supply buildings max?)
   - Recommendation: Implement as specified, can adjust during balance testing

3. **Scout Detector Ping Mechanics**
   - What we know: Scout can "Detector Ping" to reveal cloaked units (UNIT-09)
   - What's unclear: Ping radius, duration, cooldown, energy cost
   - Recommendation: Research StarCraft observer/scan mechanics, define in balance.ron

4. **Disruptor Nova Ignore-Armor Semantics**
   - What we know: "AoE burst ignoring armor" (UNIT-10)
   - What's unclear: Does it bypass armor value reduction or armor class modifiers?
   - Recommendation: Implement as "ignores armor class" (full damage to Light/Armored), still affected by armor stat reduction

## Sources

### Primary (HIGH confidence)
- [Bevy ECS Official Documentation](https://docs.rs/bevy_ecs/latest/bevy_ecs/) - Component and system patterns
- [Bevy ECS Guide](https://bevy.org/learn/quick-start/getting-started/ecs/) - State management with Resources
- [StarCraft Damage Types (Fandom Wiki)](https://starcraft.fandom.com/wiki/Damage_types) - Armor class and damage type mechanics
- [StarCraft Brood War Damage Types (Liquipedia)](https://liquipedia.net/starcraft/Damage_Type) - Concussive/Explosive formulas
- [StarCraft Unit Production (Liquipedia)](https://liquipedia.net/starcraft/Technology_tree/Terran_unit_production_locations) - Building-to-unit mappings
- [StarCraft Siege Tank Modes (Liquipedia)](https://liquipedia.net/starcraft2/Siege_Tank_Modes) - Toggle mechanics and splash damage
- [StarCraft Cancellation Mechanics](http://satirist.org/ai/starcraft/blog/archives/822-cancellation-and-destruction.html) - 75% refund confirmation

### Secondary (MEDIUM confidence)
- [Spring RTS Armor Classes Discussion](https://springrts.com/phpbb/viewtopic.php?t=34382) - Armor system design patterns
- [RTS Unit Balance on GameDev.net](https://www.gamedev.net/forums/topic/653437-rts-unit-balance-armour-types/) - Rock-paper-scissors design
- [RTS Supply Cap Discussion on NeoGAF](https://www.neogaf.com/threads/purpose-of-supply-buildings-in-rtses.1220248/page-2) - Supply blocking rationale
- [Group Pathfinding in RTS (GameDeveloper)](https://www.gamedeveloper.com/programming/group-pathfinding-movement-in-rts-style-games) - Rally point auto-move patterns
- [Fog of War RTS Design](https://www.designthegame.com/learning/tutorial/the-art-science-fog-war-systems-video-games) - Scout vision and detector mechanics

### Tertiary (LOW confidence)
- [RTS Unit Roster Design](http://www.oxeyegames.com/rts-game-play-part-5-introduction-to-unit-balancing/) - General balancing principles
- [Relic RTS Designs (GameDeveloper)](https://www.gamedeveloper.com/design/inspired-designs-in-relic-s-rts-games) - Unit preservation vs disposability

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All dependencies already in use, no new libraries needed
- Architecture: HIGH - Bevy ECS patterns well-documented, production system already functional
- Pitfalls: HIGH - StarCraft mechanics extensively documented, common supply/production bugs known

**Research date:** 2026-02-14
**Valid until:** 30 days (stable domain, proven patterns unlikely to change)
