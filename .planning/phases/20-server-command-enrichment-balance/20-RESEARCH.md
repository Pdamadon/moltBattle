# Phase 20: Server Command Enrichment & Balance - Research

**Researched:** 2026-02-17
**Domain:** Rust server (bevy_ecs), command processing, combat targeting, game balance
**Confidence:** HIGH

## Summary

Phase 20 adds three capabilities to the Rust server: (1) entity targeting with fog-of-war chase/last-known-position behavior, (2) group and type-selector command expansion in the action processing layer, and (3) balance tuning for LLM reaction times via balance.ron config changes.

The codebase is well-structured for these changes. The existing `apply_single_action` function in `orchestrator.rs` already has a TODO for entity targeting ("TODO: Store target_id in a TargetEnemy component when that's added"). The `UnitAction::Attack` variant already accepts `target_id`. Group expansion and type selectors are new features in the command parsing pipeline. Balance changes are pure config edits to `data/balance.ron`.

**Critical finding:** Units currently CANNOT damage buildings. The `combat_system` only queries `Unit` entities via `With<Alive>`. The `AttackBuilding` command only pathfinds the unit to the building position -- no damage is ever dealt. The `building_destruction_system` checks building `Health <= 0` but nothing decreases building HP from units (only turrets attack units, not vice versa). Phase 19's summary explicitly noted this: "buildings currently can't take damage from units." This must be addressed as part of entity targeting for SENR-07 to work against buildings.

**Primary recommendation:** Implement in three layers: (1) new `AttackTarget` ECS component + chase/fog-of-war system, (2) command expansion in `apply_commands` pre-processing, (3) balance.ron tuning with TTK calculations.

## Standard Stack

This phase is entirely within the existing Rust/bevy_ecs stack. No new libraries needed.

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | existing | ECS components, queries, systems | Already used for all game logic |
| fixed (I16F16) | existing | Fixed-point math for positions/damage | Already used for deterministic combat |
| serde/ron | existing | Balance config deserialization | Already used for balance.ron |

### Supporting
No new supporting libraries needed. All changes are within the existing codebase.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| New `AttackTarget` ECS component | Store target in `AttackState` | Separate component is cleaner -- `AttackState` is just cooldown tracking. New component follows bevy_ecs best practice of narrow components |
| Pre-processing expansion in `apply_commands` | Expand in validation layer | Validation should stay read-only; expansion is a transformation step before validation |

## Architecture Patterns

### Key Files and Their Roles

```
src/
├── components/
│   └── unit.rs              # AttackTarget component goes here (alongside MovementTarget, AttackState)
├── server/
│   ├── orchestrator.rs      # apply_commands/apply_single_action — expansion and targeting logic
│   ├── protocol.rs          # UnitAction enum — add group/selector variants OR expand before dispatch
│   └── validation.rs        # Validate expanded individual commands (no changes to validation itself)
├── systems/
│   ├── combat.rs            # combat_system — add building targeting, use AttackTarget for persistent targeting
│   ├── movement.rs          # movement_system — unchanged (AttackTarget manages its own chase movement)
│   └── construction.rs      # building_destruction_system — already handles Health <= 0 despawn
├── resources/
│   └── visibility.rs        # TeamVisibility — is_unit_visible/is_visible for fog checks
├── types/
│   └── event.rs             # GameEvent — add TargetLost event variant
└── data/
    └── balance.ron          # All SBAL balance tuning
```

### Pattern 1: AttackTarget Component (Entity Targeting)

**What:** A new ECS component that persists the target entity/building a unit is chasing. Unlike `MovementTarget` (which is just a path), `AttackTarget` encodes intent: "follow and attack this entity."

**When to use:** When SENR-07 `target_id` is specified in an Attack command.

```rust
// src/components/unit.rs

/// Persistent attack target — unit will chase and attack this entity.
/// When target leaves vision, stores last-known position for move-to-idle behavior.
#[derive(Component, Debug)]
pub enum AttackTarget {
    /// Target is visible — chase and attack
    Unit {
        target_entity: Entity,
        target_unit_id: UnitId,
    },
    /// Target is a building — move to and attack
    Building {
        target_entity: Entity,
        target_building_id: BuildingId,
    },
    /// Target was lost (left vision) — move to last known position, then idle
    LostTarget {
        last_known_pos: (u16, u16),
        original_target_id: UnitId,  // For notification
    },
}
```

**Key behavior:**
1. Attack command with `target_id` -> insert `AttackTarget::Unit { ... }`
2. New `chase_system` runs BEFORE `combat_system`: if target visible and out of range, update `MovementTarget` to chase. If target in range, remove `MovementTarget` (stop to attack).
3. If target entity is despawned (dead) or leaves vision (visibility check), transition to `AttackTarget::LostTarget` with last-known position.
4. At `LostTarget`, insert `MovementTarget` to last-known position. When arrived, remove `AttackTarget`, emit `TargetLost` event (SENR-09), unit goes idle.

### Pattern 2: Command Expansion Pre-Processing

**What:** Group commands and type selectors are expanded into individual `UnitAction` commands BEFORE validation and application.

**When to use:** When `units` array or `select` field is present in a command.

```rust
// In apply_commands, before validation:
fn expand_commands(raw_actions: &[UnitAction], team: u8, world: &World) -> Vec<UnitAction> {
    let mut expanded = Vec::new();
    for action in raw_actions {
        match action {
            // Group expansion: split into individual commands
            UnitAction::GroupMove { units, target_x, target_y } => {
                for unit_id in units {
                    expanded.push(UnitAction::Move { unit_id: *unit_id, target_x: *target_x, target_y: *target_y });
                }
            }
            // Type selector expansion: look up matching units
            UnitAction::TypeSelectorMove { select, target_x, target_y } => {
                let matching_units = resolve_type_selector(select, team, world);
                for unit_id in matching_units {
                    expanded.push(UnitAction::Move { unit_id, target_x: *target_x, target_y: *target_y });
                }
            }
            // Pass through individual commands unchanged
            other => expanded.push(other.clone()),
        }
    }
    expanded
}
```

**Design decision: Expand INSIDE the server, not in the protocol.**

Two approaches were considered:
1. **New UnitAction variants** for group/selector commands (changes protocol.rs, requires new serde tags)
2. **Pre-parse and expand raw JSON** before deserializing into UnitAction

Approach 1 is cleaner: add new variants like `GroupMove`, `GroupAttack`, `TypeSelectorMove`, etc. to `UnitAction`. The expansion function transforms them into existing individual variants before validation. This keeps the protocol self-documenting and testable.

### Pattern 3: Balance Tuning via Config (No Code Changes)

**What:** SBAL-01/02/03 are purely `data/balance.ron` changes. No Rust code changes needed for balance tuning.

**When to use:** For TTK, movement speed, and building HP adjustments.

### Anti-Patterns to Avoid

- **Don't modify `combat_system` to do its own entity tracking.** The combat system should remain a "find nearest enemy in range and shoot" system. Chasing/following behavior belongs in a separate `chase_system` that manages `MovementTarget` based on `AttackTarget`.

- **Don't expand commands inside the validation layer.** Validation should be read-only. Expansion is a transformation step that happens before validation.

- **Don't add new message types for target-lost notifications.** Use the existing `EventSnapshot` observation pipeline (LOD1 event, same as `UnitUnderAttack`). The LLM sees events in its observation, not via separate messages.

- **Don't break determinism.** Group/selector expansion must iterate in deterministic order (use `UnitId` ordering, not HashMap iteration). The existing codebase uses `IndexMap` for this reason.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Fog-of-war visibility check | Custom distance check | `TeamVisibility::is_unit_visible(pos)` / `is_visible(x, y)` | Already computed per-tick by `fog_system`, handles smoke clouds, etc. |
| Path to target position | Manual coordinate math | `GameMap::find_path(start, goal)` with A* | Already used by Move/AttackBuilding commands |
| Unit lookup by type/team | Manual world query | Existing `world.query::<(&Unit, ...)>()` patterns | Consistent with all existing command handlers |
| Building lookup by ID | Custom indexing | `world.query::<(&Building, ...)>().iter()` with `.find()` | Consistent with existing validation patterns |
| Damage to buildings | New damage system | Add building querying to existing `combat_system` | Buildings already have `Health` component; just need to query them as targets |

**Key insight:** The `combat_system` currently only queries `Unit` targets. To make units attack buildings, the system needs a parallel query for `Building` targets with `Health`. The `ArmorClass::Structure` multiplier table already exists in `math/combat.rs`.

## Common Pitfalls

### Pitfall 1: Entity Targeting Creates Borrow Conflicts in ECS
**What goes wrong:** Querying both attacker (Unit with AttackTarget) and target (Unit with Health) in the same system hits bevy_ecs borrow checker issues.
**Why it happens:** bevy_ecs `Query` borrows are compile-time checked; overlapping mutable queries on the same component set cause conflicts.
**How to avoid:** Use the same deferred-mutation pattern already used in `combat_system`: collect target info immutably first, then apply mutations. The existing `deferred_splash`, `deferred_slows`, and `deferred_attack_alerts` vectors show this pattern.
**Warning signs:** Compile errors about conflicting `Query` borrows.

### Pitfall 2: Non-Deterministic Group Expansion
**What goes wrong:** If type selector expansion iterates over units in non-deterministic order (e.g., using HashMap), different runs produce different command orderings.
**Why it happens:** HashMap iteration order is randomized in Rust.
**How to avoid:** Always collect and sort unit IDs before expansion. Use `IndexMap` (already in the project) or sort by `UnitId` after collection. The existing codebase uses `IndexMap` for exactly this reason.
**Warning signs:** Replay determinism tests fail intermittently.

### Pitfall 3: Chase System Creates Pathfinding Storm
**What goes wrong:** If the chase system recalculates A* paths every tick for every chasing unit, it creates massive CPU overhead.
**Why it happens:** Target moves, so path needs updating. Naive implementation recomputes every tick.
**How to avoid:** Only recalculate path when target has moved significantly (e.g., >2 tiles from last path destination). Or use simple direct-move-toward for units within vision (A* only for initial approach). The movement system already moves toward waypoints; updating just the final waypoint is cheaper than full repathing.
**Warning signs:** Server tick time exceeds 100ms during large battles.

### Pitfall 4: Building Damage Creates Race Condition with Destruction
**What goes wrong:** Unit damages building to 0 HP in combat_system, but building_destruction_system runs later in the schedule. If another system references the building between these two, it sees a ghost entity.
**Why it happens:** System ordering matters. Combat runs before construction in the schedule.
**How to avoid:** This is already handled correctly. The schedule order is: `combat_system` -> `death_system` -> ... -> `construction_system` -> `building_destruction_system`. The building destruction system already handles HP <= 0 despawning. Just ensure the combat system deals damage to building `Health` component and the existing destruction system will clean up.
**Warning signs:** None expected -- existing pattern is sound.

### Pitfall 5: AttackTarget Component Not Cleaned Up on Unit Death
**What goes wrong:** If a targeting unit dies while chasing, the `AttackTarget` component remains on the despawned entity. If a target unit dies, attackers still hold stale `AttackTarget::Unit` references.
**Why it happens:** ECS components persist until explicitly removed or entity despawned.
**How to avoid:** When target entity is despawned (checked via `world.get::<T>(entity)` returning None), transition to idle and remove `AttackTarget`. The chase system should handle this each tick. When the attacker dies, `death_system` already despawns the entity, which removes all components including `AttackTarget`.
**Warning signs:** Units pathfinding to (0,0) or panicking on invalid entity references.

## Code Examples

### Example 1: AttackTarget Component Definition
```rust
// src/components/unit.rs
use crate::types::ids::{BuildingId, UnitId};
use bevy_ecs::prelude::{Component, Entity};

/// Persistent attack target for entity-targeted attack commands (SENR-07/08/09).
/// Inserted by apply_single_action when Attack has target_id.
/// Managed by chase_target_system each tick.
#[derive(Component, Debug)]
pub enum AttackTarget {
    /// Actively chasing a visible enemy unit
    Unit {
        target_entity: Entity,
        target_unit_id: UnitId,
    },
    /// Actively chasing a visible enemy building
    Building {
        target_entity: Entity,
        target_building_id: BuildingId,
    },
    /// Target lost (left vision or died) — moving to last known position
    LostTarget {
        last_known_pos: (u16, u16),
        original_target_id: UnitId,
    },
}
```

### Example 2: Chase Target System (Sketch)
```rust
// src/systems/combat.rs (or new file src/systems/chase.rs)
pub fn chase_target_system(
    mut commands: Commands,
    mut chasers: Query<(Entity, &Unit, &FixedPos, &AttackTarget, Option<&MovementTarget>), With<Alive>>,
    targets: Query<(Entity, &Unit, &FixedPos), With<Alive>>,
    building_targets: Query<(Entity, &Building, &FixedPos)>,
    visibility: Res<TeamVisibility>,
    map: Res<GameMap>,
    mut events: ResMut<EventLog>,
) {
    for (chaser_entity, chaser_unit, chaser_pos, attack_target, movement) in chasers.iter_mut() {
        match attack_target {
            AttackTarget::Unit { target_entity, target_unit_id } => {
                // Check if target still exists
                if let Ok((_, target_unit, target_pos)) = targets.get(*target_entity) {
                    // Check visibility
                    let team_grid = &visibility.grids[chaser_unit.team.0 as usize];
                    if team_grid.is_unit_visible(target_pos) {
                        // Target visible: check if in attack range
                        let range = chaser_unit.unit_type.stats().attack_range;
                        let dist_sq = chaser_pos.distance_squared(target_pos);
                        if dist_sq <= range * range {
                            // In range: stop moving, combat_system will handle damage
                            commands.entity(chaser_entity).remove::<MovementTarget>();
                        } else {
                            // Out of range: pathfind toward target
                            // (only recompute if target moved significantly)
                            let tx = target_pos.x.to_num::<usize>();
                            let ty = target_pos.y.to_num::<usize>();
                            assign_movement_if_needed(&mut commands, chaser_entity, chaser_pos, (tx, ty), &map);
                        }
                    } else {
                        // Target left vision: transition to LostTarget
                        let last_x = target_pos.x.to_num::<u16>();
                        let last_y = target_pos.y.to_num::<u16>();
                        commands.entity(chaser_entity).insert(AttackTarget::LostTarget {
                            last_known_pos: (last_x, last_y),
                            original_target_id: *target_unit_id,
                        });
                    }
                } else {
                    // Target entity doesn't exist (dead): go idle
                    commands.entity(chaser_entity).remove::<AttackTarget>();
                    commands.entity(chaser_entity).remove::<MovementTarget>();
                }
            }
            AttackTarget::LostTarget { last_known_pos, original_target_id } => {
                // Move to last known position
                // Check if arrived
                let cx = chaser_pos.x.to_num::<u16>();
                let cy = chaser_pos.y.to_num::<u16>();
                if cx == last_known_pos.0 && cy == last_known_pos.1 {
                    // Arrived: go idle, emit TargetLost event (SENR-09)
                    events.emit(GameEvent::TargetLost {
                        unit_id: chaser_unit.id,
                        target_id: *original_target_id,
                        pos: *last_known_pos,
                    });
                    commands.entity(chaser_entity).remove::<AttackTarget>();
                    commands.entity(chaser_entity).remove::<MovementTarget>();
                }
                // Otherwise, movement_system handles path following
            }
            _ => {}
        }
    }
}
```

### Example 3: Command Expansion (Group Commands)
```rust
// In orchestrator.rs, called from apply_commands before validation
fn expand_group_commands(actions: &[UnitAction], team: u8, world: &World) -> Vec<UnitAction> {
    let mut expanded = Vec::new();
    for action in actions {
        match action {
            UnitAction::GroupMove { units, target_x, target_y } => {
                for uid in units {
                    expanded.push(UnitAction::Move {
                        unit_id: *uid,
                        target_x: *target_x,
                        target_y: *target_y,
                    });
                }
            }
            UnitAction::GroupAttack { units, target_id } => {
                for uid in units {
                    expanded.push(UnitAction::Attack {
                        unit_id: *uid,
                        target_id: *target_id,
                    });
                }
            }
            UnitAction::TypeSelectorMove { select, target_x, target_y } => {
                let unit_ids = resolve_selector(select, team, world);
                for uid in unit_ids {
                    expanded.push(UnitAction::Move {
                        unit_id: uid,
                        target_x: *target_x,
                        target_y: *target_y,
                    });
                }
            }
            other => expanded.push(other.clone()),
        }
    }
    expanded
}

fn resolve_selector(selector: &str, team: u8, world: &World) -> Vec<UnitId> {
    let mut query = world.query::<(&Unit, Option<&Alive>, Option<&MovementTarget>, Option<&AttackTarget>)>();
    let mut result: Vec<UnitId> = query.iter(world)
        .filter(|(unit, alive, movement, attack_target)| {
            if unit.team.0 != team || alive.is_none() {
                return false;
            }
            match selector {
                "all_marines" => unit.unit_type == UnitType::Marine,
                "all_workers" => unit.unit_type == UnitType::Worker,
                "all_tanks" => unit.unit_type == UnitType::Tank,
                "idle_workers" => unit.unit_type == UnitType::Worker && movement.is_none(),
                "idle_army" => unit.unit_type != UnitType::Worker && movement.is_none() && attack_target.is_none(),
                _ => false,
            }
        })
        .map(|(unit, _, _, _)| unit.id)
        .collect();
    // CRITICAL: sort for determinism
    result.sort();
    result
}
```

### Example 4: Balance Tuning (SBAL-01/02/03)
```ron
// data/balance.ron — Current vs Proposed values

// SBAL-01: Increase TTK to 5-10s range
// Current Marine: 60 HP, 8 dmg, 7cd → 1v1 TTK = 5.6s (OK)
// But 3v1 = 1.9s (too fast). Increase HP to push group TTK up.
// Proposed: increase HP across the board by ~40-60%

// SBAL-02: Movement speed
// Current: Marine 0.5 cells/tick = 5 cells/sec
// Map is 96x96, so crossing takes ~19s
// 2s reaction gap = 10 cells lost ground
// This seems reasonable for LLM. May reduce by ~20% if needed.

// SBAL-03: Building HP
// Current TownHall: 1500 HP. 3 Marines doing 8dmg/0.7s = 34 dps → 44s to kill.
// Current Barracks: 1000 HP → 29s to kill with 3 Marines.
// These are already quite high. May need minor bumps.
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Attack command is no-op | Need persistent AttackTarget component | This phase | Units will actually chase and attack targets |
| AttackBuilding only pathfinds | Need unit-vs-building damage dealing | This phase | Buildings can finally take damage from units |
| All commands are individual | Need group/selector expansion | This phase | LLM can issue efficient batch commands |
| Combat tuned for RTS humans | Need LLM-speed tuning (5-10s TTK) | This phase | Balance numbers in balance.ron change |

## Current TTK Analysis (10Hz tick rate)

### 1v1 Unit TTK (current values)

| Attacker | Target | Damage/Hit | Cooldown (ticks) | Hits to Kill | TTK (seconds) |
|----------|--------|------------|------------------|--------------|---------------|
| Marine (8dmg, 7cd) | Marine (60hp) | 8 | 7 | 8 | 5.6s |
| Marine | Worker (40hp) | 8 | 7 | 5 | 3.5s |
| Marine | Marauder (125hp) | 8 | 7 | 16 | 11.2s |
| Marauder (20dmg, 10cd) | Marine (60hp) | 20 | 10 | 3 | 3.0s |
| Marauder | Tank (200hp, 1armor) | 30* | 10 | 7 | 7.0s |
| Tank (25dmg, 10cd) | Marine (60hp) | 12.5** | 10 | 5 | 5.0s |
| Sniper (50dmg, 20cd) | Marine (60hp) | 50 | 20 | 2 | 4.0s |
| Scout (6dmg, 5cd) | Worker (40hp) | 6 | 5 | 7 | 3.5s |

*Concussive vs Armored = 1.5x, then -1 armor
**Explosive vs Light = 0.5x

### 3v1 Group TTK (current values, most concerning)

| 3x Attacker | Target | Combined DPS | TTK |
|-------------|--------|-------------|-----|
| 3 Marines | Marine (60hp) | 11.4/s | 5.3s |
| 3 Marines | Worker (40hp) | 11.4/s | 3.5s |
| 3 Marines | Marauder (125hp) | 11.4/s | 11.0s |
| 3 Marauders | Marine (60hp) | 20/s | 3.0s |

Note: TTK doesn't scale perfectly linearly with attackers because of cooldown alignment, but this gives the right order of magnitude.

### SBAL Target Ranges

Per the design doc (LLM_AGENT_DESIGN.md Section 9):
- **SBAL-01 (TTK):** 5-10 seconds per 1v1 engagement
- **SBAL-02 (Movement):** 2s reaction gap punishing but not fatal
- **SBAL-03 (Building HP):** Prevent instant-kill rushes

**Assessment:** Current 1v1 TTK values are mostly in the 3-7s range, which is close but on the low end. The main concern is group engagements where 3 units kill in 1-3s. Increasing base HP by ~40% would push 1v1 into 5-10s range and group fights into 3-5s range.

### Proposed Balance Changes (SBAL)

```
SBAL-01 (TTK): Increase unit HP across the board
  Marine:   60 → 85 HP  (+42%)
  Worker:   40 → 60 HP  (+50%)
  Marauder: 125 → 175 HP (+40%)
  Tank:     200 → 280 HP (+40%)
  Firebat:  100 → 140 HP (+40%)
  Scout:    50 → 70 HP   (+40%)
  Disruptor:100 → 140 HP (+40%)
  Sniper:   60 → 85 HP   (+42%)

SBAL-02 (Movement): Reduce move speeds by ~20%
  Marine:   0.500 → 0.400 (was 5.0 cells/s, now 4.0)
  Worker:   0.500 → 0.400
  Marauder: 0.400 → 0.320
  Tank:     0.300 → 0.250
  Firebat:  0.450 → 0.360
  Scout:    0.900 → 0.750 (keep scout fastest)
  Disruptor:0.350 → 0.280
  Sniper:   0.350 → 0.280

SBAL-03 (Building HP): Increase building HP by ~50%
  TownHall:    1500 → 2000 HP
  Barracks:    1000 → 1500 HP
  Armory:      1000 → 1500 HP
  TechLab:      800 → 1200 HP
  Refinery:     500 → 750 HP
  Turret:       400 → 600 HP
  SupplyDepot:  500 → 750 HP
  Watchtower:   300 → 450 HP
```

These are initial proposals. The planner should create a task to calculate exact values and verify with tests.

## Critical Implementation Details

### 1. Units Must Be Able to Damage Buildings (Prerequisite)

The `combat_system` currently only queries `Query<..., With<Alive>>` on `Unit` entities. Buildings have `Health` component but are NOT `Unit` entities. To implement entity targeting against buildings:

**Option A (Recommended):** Add a separate query in `combat_system` for building targets:
```rust
// In combat_system signature, add:
building_targets: Query<(Entity, &Building, &FixedPos, &mut Health), Without<ConstructionState>>,
```
Then after the unit-vs-unit targeting loop, add a unit-vs-building targeting loop for units with `AttackTarget::Building { ... }`.

**Option B:** Create a new `unit_vs_building_combat_system` that runs after `combat_system`. This avoids modifying the already-complex combat system.

Option B is recommended because `combat_system` is already >500 lines and very complex. A separate system for unit-vs-building combat keeps things manageable.

### 2. Chase System Schedule Position

The `chase_target_system` must run AFTER `fog_system` (so visibility is current) and BEFORE `combat_system` (so units are in position to attack). Current schedule:

```
fog_system → movement_system → combat_system → death_system → ...
```

Insert chase between fog and movement:
```
fog_system → chase_target_system → movement_system → combat_system → death_system → ...
```

The chase system updates `MovementTarget` components. The movement system then moves units along paths. Combat system then checks range and deals damage.

### 3. Group Command Expansion Pipeline

Current flow:
```
Agent sends Action{tick, actions} → apply_commands → validate_action_batch → apply_single_action
```

New flow:
```
Agent sends Action{tick, actions} → expand_group_commands → validate_action_batch → apply_single_action
```

The expansion step happens in `apply_commands` before validation. This means validation sees individual commands and doesn't need to know about groups/selectors.

### 4. Protocol Changes for Group/Selector Commands

Two approaches for the `UnitAction` enum:

**Approach A: New variants (Recommended)**
Add new variants to `UnitAction` in protocol.rs:
```rust
GroupMove { units: Vec<UnitId>, target_x: u16, target_y: u16 },
GroupAttack { units: Vec<UnitId>, target_id: UnitId },
GroupAttackBuilding { units: Vec<UnitId>, building_id: u16 },
TypeSelectorMove { select: String, target_x: u16, target_y: u16 },
TypeSelectorAttack { select: String, target_id: UnitId },
```

**Approach B: Overloaded fields on existing variants**
Add optional `units` and `select` fields. Downside: serde doesn't handle tagged enums with optional discriminants cleanly.

Approach A is cleaner and more explicit.

### 5. Type Selector Vocabulary

Per LLM_AGENT_DESIGN.md:
- `all_marines` — all alive Marines on the team
- `idle_workers` — all alive Workers without active MovementTarget/HarvestState
- `all_workers` — all alive Workers
- Additional selectors for each unit type: `all_marauders`, `all_tanks`, `all_firebats`, `all_scouts`, `all_disruptors`, `all_snipers`
- `idle_army` — all alive non-Worker units without MovementTarget or AttackTarget
- `all_army` — all alive non-Worker units

### 6. TargetLost Event (SENR-09)

New `GameEvent` variant:
```rust
GameEvent::TargetLost {
    unit_id: UnitId,      // The unit that lost its target
    target_id: UnitId,    // The target that was lost
    pos: (u16, u16),      // Current position of the now-idle unit
}
```

This should be LOD1 (medium detail) and wired into the observation pipeline the same way `UnitUnderAttack` is.

### 7. Attack Command Enhancement for Position-Based Attack

Currently `UnitAction::Attack` only has `target_id`. Per the design doc, position-based attack (`target_x/y`) should also be supported. Consider:
```rust
UnitAction::AttackMove {
    unit_id: UnitId,
    target_x: u16,
    target_y: u16,
}
```
This moves a unit to a position, attacking anything in range along the way. This is distinct from entity targeting. Consider whether this is in scope for Phase 20 or deferred.

## Open Questions

1. **AttackMove command scope:** The design doc mentions position-based attack (`target_x/y`). Should `AttackMove` (move + attack anything in range) be part of Phase 20 or deferred? The current `Attack` variant only has `target_id`. Recommendation: Defer AttackMove to a later phase. Phase 20 focuses on entity targeting per the requirements.

2. **Fog-of-war check frequency:** Should the chase system check visibility every tick or less frequently? Every tick is correct since `fog_system` recomputes visibility every tick. The cost is one `is_unit_visible()` call per chasing unit per tick, which is O(1) grid lookup.

3. **MAX_ACTIONS_PER_TICK limit:** Currently 5. With group expansion, a single group command could expand to 20+ individual commands. The limit should apply to pre-expansion commands OR be increased. Recommendation: Apply limit to pre-expansion commands (count group as 1 action). The existing limit of 5 stays.

4. **Unit-vs-building damage type multipliers:** The `ArmorClass::Structure` multipliers already exist (Explosive 1.5x, Concussive 0.5x, Fire 0.5x, Normal 1.0x, Piercing 1.0x). Should buildings have armor value? Currently buildings have no `Unit` component so no armor_value. Recommendation: Buildings should have 0 armor (damage reduced only by type multiplier). Turrets could optionally have 1-2 armor as a special case.

5. **Exact balance numbers:** The proposed SBAL values are estimates. Should there be a balance test suite that verifies TTK ranges? Recommendation: Yes -- add integration tests that compute TTK for key matchups and assert they fall within the 5-10s range.

## Sources

### Primary (HIGH confidence)
- `src/systems/combat.rs` — Full combat system with targeting, damage pipeline, splash, debounce
- `src/server/orchestrator.rs` — `apply_single_action` with TODO for entity targeting, `apply_commands` flow
- `src/server/protocol.rs` — `UnitAction` enum, `UnitSnapshot`, `ServerMessage`
- `src/components/unit.rs` — `AttackState`, `MovementTarget`, `Unit`, `UnitType::stats()`
- `src/components/building.rs` — `Building`, `BuildingType::armor_class()`
- `data/balance.ron` — All current unit/building stats
- `src/resources/balance.rs` — `BalanceConfig` struct definition
- `src/math/combat.rs` — `damage_multiplier()`, `apply_armor_reduction()`, `ArmorClass::Structure` multipliers
- `src/resources/visibility.rs` — `TeamVisibility`, `is_unit_visible()`, `is_visible()`
- `src/simulation/tick.rs` — System schedule ordering
- `src/systems/movement.rs` — `movement_system`, `assign_movement_target()`
- `src/systems/construction.rs` — `turret_attack_system`, `building_destruction_system`
- `docs/LLM_AGENT_DESIGN.md` — Architecture spec, balance targets, input language spec

### Secondary (MEDIUM confidence)
- Phase 19 summaries — Confirmed buildings can't take damage, combat_system has deferred pattern

### Tertiary (LOW confidence)
- None

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All changes are within existing Rust/bevy_ecs codebase, no new dependencies
- Architecture: HIGH - All patterns derived from reading actual codebase, follows existing conventions
- Pitfalls: HIGH - Identified from actual code structure (borrow checker, determinism, system ordering)
- Balance values: MEDIUM - TTK calculations are correct but exact tuning numbers need playtesting

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (stable domain, no external dependencies changing)
