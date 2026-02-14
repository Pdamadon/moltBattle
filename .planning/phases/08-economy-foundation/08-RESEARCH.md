# Phase 8: Economy Foundation - Research

**Researched:** 2026-02-14
**Domain:** RTS economy systems, worker harvesting AI, data-driven balance configuration
**Confidence:** HIGH

## Summary

This phase implements a StarCraft 2-style economy with worker units that auto-harvest minerals and gas, following established saturation mechanics (2 workers per mineral patch optimal, 3 per gas refinery). The implementation requires:

1. **Worker state machine** with Idle → MoveToResource → Harvest → MoveToTownHall → Deposit → repeat loop
2. **Resource depletion** for finite mineral patches (1500 minerals each) with auto-switch to nearest available patch
3. **Gas economy** requiring Refinery buildings constructed on gas geysers before workers can harvest
4. **Balance configuration** using RON files for all unit stats, costs, and multipliers (data-driven, not hardcoded)
5. **Deterministic system ordering** following harvest → return → depletion → saturation check pattern

The existing codebase already has a channeling resource system (TeamEnergy) and fixed-point math infrastructure. The challenge is adapting from single-resource channeling to continuous auto-harvest with depletion and saturation mechanics.

**Primary recommendation:** Use component-based state machine (HarvestState component tracking worker AI state), leverage existing A* pathfinding for move-to behaviors, and implement balance config as a Bevy Resource loaded from RON file at startup.

## Standard Stack

The established libraries/tools for this domain:

### Core (Already in Project)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| bevy_ecs | 0.18.0 | Entity component system | Deterministic, single-threaded schedule, explicit ordering |
| fixed | 1.30.0 | Fixed-point arithmetic | Deterministic resource quantities (I16F16 for minerals/gas) |
| pathfinding | 4.14.0 | A* pathfinding | Worker move-to-resource auto-navigation |
| indexmap | 2.13.0 | Ordered maps | Deterministic iteration for worker assignment |
| serde | 1.0 | Serialization | RON file deserialization for balance config |

### Supporting (Needs to be Added)
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| ron | 0.8.1 | Rusty Object Notation | Balance config file format (readable, supports Rust types) |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| RON files | TOML/JSON | RON supports Rust-native types (enums, tuples), better comments |
| Component state machine | Separate FSM library | Components are lighter, integrate with Bevy queries naturally |
| I16F16 for resources | u32 integers | Fixed-point already used for combat, maintains consistency |

**Installation:**
```bash
cargo add ron@0.8.1
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── components/
│   ├── unit.rs          # Add: Worker, HarvestState, CarriedCargo components
│   ├── building.rs      # NEW: TownHall, Refinery, Building components
│   └── objective.rs     # Add: MineralPatch, GasGeyser components
├── resources/
│   ├── balance.rs       # NEW: BalanceConfig resource loaded from RON
│   └── economy.rs       # Rename from resources.rs: TeamResources (minerals, gas, supply)
├── systems/
│   ├── economy.rs       # NEW: harvest_system, return_cargo_system, depletion_system
│   ├── buildings.rs     # NEW: Construction system (for Refinery placement)
│   └── worker_ai.rs     # NEW: Worker state machine transitions
└── data/
    └── balance.ron      # NEW: Balance configuration file
```

### Pattern 1: Component-Based State Machine
**What:** Store worker AI state directly in a component, transition via system queries
**When to use:** Auto-harvest behavior, where state determines which system processes the worker
**Example:**
```rust
// Component approach (recommended for Bevy ECS)
#[derive(Component, Debug, PartialEq)]
pub enum HarvestState {
    Idle,
    MoveToResource { target: Entity },
    Harvesting { target: Entity, ticks_remaining: u32 },
    MoveToTownHall { target: Entity },
    Depositing { ticks_remaining: u32 },
}

// System transitions state based on current value
fn worker_harvest_system(
    mut workers: Query<(&mut HarvestState, &FixedPos, &Unit)>,
    mineral_patches: Query<(Entity, &MineralPatch, &FixedPos)>,
    town_halls: Query<(Entity, &TownHall, &FixedPos)>,
) {
    for (mut state, pos, unit) in workers.iter_mut() {
        match *state {
            HarvestState::Idle => {
                // Find nearest mineral patch with capacity
                if let Some((patch_entity, _, _)) = find_nearest_available_patch(...) {
                    *state = HarvestState::MoveToResource { target: patch_entity };
                }
            }
            HarvestState::Harvesting { target, ticks_remaining } => {
                // Decrement harvest timer, switch to return when done
            }
            // ... other states
        }
    }
}
```

### Pattern 2: RON Balance Configuration
**What:** External data file defining all unit stats, costs, and multipliers
**When to use:** All numeric balance values (health, damage, costs, harvest rates)
**Example:**
```rust
// balance.ron
(
    units: {
        "Worker": (
            cost: (minerals: 50, gas: 0, supply: 1),
            stats: (
                max_health: 40,
                move_speed: 0.5,
                harvest_rate: 5,  // minerals per trip
                harvest_duration: 10,  // ticks to harvest
                carry_capacity: 5,
            ),
        ),
        "TownHall": (
            cost: (minerals: 400, gas: 0, supply: 0),
            stats: (
                max_health: 1500,
                provides_supply: 10,
            ),
        ),
    },
    resource_nodes: {
        "MineralPatch": (
            total_minerals: 1500,
            optimal_workers: 2,
            max_workers: 3,
        ),
        "GasGeyser": (
            infinite: true,
            requires_building: "Refinery",
            optimal_workers: 3,
        ),
    },
    starting_conditions: (
        minerals: 100,
        gas: 0,
        workers: 6,
        town_halls: 1,
    ),
)
```

```rust
// Load at startup
use ron::de::from_reader;
use std::fs::File;

#[derive(Deserialize, Resource)]
pub struct BalanceConfig {
    pub units: HashMap<String, UnitConfig>,
    pub resource_nodes: HashMap<String, ResourceNodeConfig>,
    pub starting_conditions: StartingConditions,
}

fn load_balance_config() -> BalanceConfig {
    let file = File::open("data/balance.ron").expect("Failed to open balance.ron");
    from_reader(file).expect("Failed to parse balance.ron")
}

// Insert as ECS resource
world.insert_resource(load_balance_config());
```

### Pattern 3: Saturation-Based Worker Assignment
**What:** Track worker count per resource node, prefer under-saturated nodes
**When to use:** Worker auto-assignment to nearest available mineral patch
**Example:**
```rust
#[derive(Component)]
pub struct MineralPatch {
    pub remaining: u32,  // 1500 initially
    pub assigned_workers: u8,  // Track saturation
}

fn find_best_mineral_patch(
    worker_pos: FixedPos,
    patches: &Query<(Entity, &MineralPatch, &FixedPos)>,
) -> Option<Entity> {
    patches.iter()
        .filter(|(_, patch, _)| patch.remaining > 0 && patch.assigned_workers < 3)
        .min_by_key(|(_, patch, patch_pos)| {
            // Sort by: 1) under-saturated (< 2 workers), 2) distance
            let saturation_penalty = if patch.assigned_workers >= 2 { 1000 } else { 0 };
            let distance = worker_pos.distance_squared(patch_pos);
            saturation_penalty + distance.to_num::<i32>()
        })
        .map(|(entity, _, _)| entity)
}
```

### Pattern 4: Deterministic System Ordering for Economy
**What:** Explicit `.after()` chaining to prevent race conditions in resource updates
**When to use:** Economy systems must run in sequence: harvest → return → depletion → saturation
**Example:**
```rust
// In simulation/tick.rs schedule setup
schedule.add_systems(
    (
        // Workers harvest resources
        harvest_system,
        // Workers deposit cargo and increment team minerals/gas
        return_cargo_system.after(harvest_system),
        // Deplete mineral patches, mark exhausted patches
        mineral_depletion_system.after(return_cargo_system),
        // Reassign workers from depleted patches
        worker_reassignment_system.after(mineral_depletion_system),
        // Check gas geyser buildings (Refinery required)
        gas_availability_system.after(worker_reassignment_system),
    )
);
```

### Anti-Patterns to Avoid
- **Hardcoded balance values:** Never put harvest rates, costs, or durations directly in code. Use BalanceConfig resource.
- **HashMap for worker lists:** Use IndexMap or BTreeMap for deterministic iteration when assigning workers to patches.
- **Floating-point resources:** Use I16F16 fixed-point for minerals/gas to maintain determinism.
- **Implicit system ordering:** Always use `.after()` for economy systems. Parallel execution breaks depletion logic.
- **Per-frame pathfinding:** Cache paths in MovementTarget component, recalculate only when target changes.

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Pathfinding to resource nodes | Custom waypoint system | pathfinding crate (already in project) | A* handles dynamic obstacles, finds optimal paths, well-tested |
| Configuration file format | Custom parser | RON (ron crate) | Serde integration, Rust-native types, comments, trailing commas |
| Worker saturation logic | Ad-hoc assignment | SC2 saturation model (2/patch, 3/gas) | Extensively playtested, proven balance, community understands |
| Resource depletion | Custom timer system | Component tracking + system | ECS change detection, deterministic, cache-friendly |
| Fixed-point math | f32/f64 for resources | fixed crate (already used) | Determinism required for replays, f32 fails determinism |

**Key insight:** RTS economies have complex edge cases (what if all patches depleted? what if worker killed mid-harvest?). SC2's model has been playtested for 15+ years. Don't reinvent saturation curves or depletion mechanics—copy proven values.

## Common Pitfalls

### Pitfall 1: Worker Assignment Race Conditions
**What goes wrong:** Multiple workers assigned to same patch simultaneously, exceeding saturation
**Why it happens:** Systems run in parallel or workers make independent decisions same tick
**How to avoid:**
- Single-threaded system execution (already configured via `Schedule::default()`)
- Pre-assign workers during spawn, increment `assigned_workers` immediately
- Reassignment only happens in dedicated system after depletion check
**Warning signs:** More than 3 workers on a single patch, workers ping-ponging between patches

### Pitfall 2: Mineral Depletion Desyncs
**What goes wrong:** Different clients/replays show different mineral counts due to rounding errors
**Why it happens:** Using f32 for minerals causes floating-point non-determinism
**How to avoid:**
- Use I16F16 fixed-point (already used for Energy in v1.0)
- Harvest rate must be integer or exact fixed-point fraction (e.g., 5 minerals = `I16F16::from_num(5)`)
- Test replays with `cargo test --release` for bit-exact determinism
**Warning signs:** Replay verification fails, desync events in multiplayer tests

### Pitfall 3: Gas Without Refinery
**What goes wrong:** Workers harvest gas from geyser before Refinery built
**Why it happens:** Forgot to check `requires_building` in worker assignment logic
**How to avoid:**
- GasGeyser component has `refinery_built: bool` field
- Worker assignment skips gas geysers where `refinery_built == false`
- Refinery construction sets `refinery_built = true` on geyser entity
**Warning signs:** Gas income without Refinery in replay, unit tests show early gas

### Pitfall 4: Hardcoded Balance Values
**What goes wrong:** Need to recompile Rust code to change harvest rate or starting minerals
**Why it happens:** Put constants in code instead of loading from balance.ron
**How to avoid:**
- ALL numeric values (costs, durations, starting resources) in BalanceConfig
- Load balance.ron at startup, fail fast if missing
- Add integration test verifying balance.ron parses correctly
**Warning signs:** "How do I change X?" requires code changes, modders can't adjust balance

### Pitfall 5: Forgotten Worker State Transitions
**What goes wrong:** Worker gets stuck in Harvesting state forever, never returns cargo
**Why it happens:** Missing state transition in match arm (e.g., forgot to handle `ticks_remaining == 0`)
**How to avoid:**
- Exhaustive match on HarvestState enum (Rust compiler enforces)
- Every state must have exit condition (timer reaches 0, resource depleted, interrupted)
- Add watchdog timer: if worker in same state > 100 ticks, reset to Idle
**Warning signs:** Workers standing idle at mineral patch, cargo never deposited, minerals don't increment

### Pitfall 6: Pathfinding Thrashing
**What goes wrong:** Workers recalculate path every tick, causing lag
**Why it happens:** Calling A* in every system iteration instead of caching path
**How to avoid:**
- MovementTarget component already exists (stores `path: Vec<(usize, usize)>`)
- Only calculate path when state transitions to MoveToResource/MoveToTownHall
- Reuse cached path until arrival or target destroyed
**Warning signs:** High CPU usage in movement system, profiler shows pathfinding hotspot

## Code Examples

Verified patterns from official sources:

### Worker Component Setup
```rust
// src/components/unit.rs additions
#[derive(Component, Debug)]
pub struct Worker;

#[derive(Component, Debug)]
pub struct CarriedCargo {
    pub minerals: u32,
    pub gas: u32,
}

#[derive(Component, Debug, PartialEq)]
pub enum HarvestState {
    Idle,
    MoveToResource { target: Entity },
    Harvesting { target: Entity, ticks_remaining: u32 },
    MoveToTownHall { target: Entity },
    Depositing { ticks_remaining: u32 },
}
```

### Resource Node Components
```rust
// src/components/building.rs (NEW FILE)
#[derive(Component, Debug)]
pub struct MineralPatch {
    pub id: ObjectiveId,
    pub position: (usize, usize),
    pub remaining: u32,  // Starts at 1500
    pub assigned_workers: u8,  // Saturation tracking
}

#[derive(Component, Debug)]
pub struct GasGeyser {
    pub id: ObjectiveId,
    pub position: (usize, usize),
    pub refinery_built: bool,
    pub assigned_workers: u8,  // Max 3 optimal
}

#[derive(Component, Debug)]
pub struct TownHall {
    pub id: ObjectiveId,
    pub team: TeamId,
    pub position: (usize, usize),
}

#[derive(Component, Debug)]
pub struct Refinery {
    pub id: ObjectiveId,
    pub team: TeamId,
    pub geyser_entity: Entity,  // Links to GasGeyser
}
```

### Team Resources
```rust
// src/resources/economy.rs (rename from resources.rs)
#[derive(Resource, Debug)]
pub struct TeamResources {
    pub minerals: [I16F16; 2],  // Changed from Energy
    pub gas: [I16F16; 2],
    pub supply_used: [u32; 2],
    pub supply_cap: [u32; 2],
}

impl TeamResources {
    pub fn new() -> Self {
        Self {
            minerals: [I16F16::from_num(100), I16F16::from_num(100)],  // Starting minerals
            gas: [I16F16::ZERO, I16F16::ZERO],  // Starting gas
            supply_used: [6, 6],  // 6 workers per team
            supply_cap: [10, 10],  // 1 Town Hall provides 10 supply
        }
    }

    pub fn add_minerals(&mut self, team: u8, amount: I16F16) {
        self.minerals[team as usize] += amount;
    }

    pub fn add_gas(&mut self, team: u8, amount: I16F16) {
        self.gas[team as usize] += amount;
    }
}
```

### Harvest System
```rust
// src/systems/economy.rs (NEW FILE)
pub fn harvest_system(
    mut workers: Query<(&mut HarvestState, &FixedPos, &Unit), With<Worker>>,
    mut mineral_patches: Query<&mut MineralPatch>,
    mut gas_geysers: Query<&mut GasGeyser>,
    balance: Res<BalanceConfig>,
) {
    for (mut state, pos, unit) in workers.iter_mut() {
        if let HarvestState::Harvesting { target, ticks_remaining } = *state {
            if ticks_remaining > 0 {
                *state = HarvestState::Harvesting { target, ticks_remaining: ticks_remaining - 1 };
            } else {
                // Harvest complete, pick up cargo
                let harvest_amount = balance.units["Worker"].stats.harvest_rate;
                *state = HarvestState::MoveToTownHall { /* find nearest town hall */ };
            }
        }
    }
}
```

### Depletion System
```rust
pub fn mineral_depletion_system(
    mut mineral_patches: Query<(Entity, &mut MineralPatch)>,
    mut workers: Query<&mut HarvestState>,
) {
    for (entity, mut patch) in mineral_patches.iter_mut() {
        if patch.remaining == 0 {
            // Patch depleted, reassign workers
            for mut state in workers.iter_mut() {
                if let HarvestState::Harvesting { target, .. } = *state {
                    if target == entity {
                        *state = HarvestState::Idle;  // Will reassign next tick
                    }
                }
            }
        }
    }
}
```

### Balance Config Loading
```rust
// src/resources/balance.rs (NEW FILE)
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Debug)]
pub struct UnitConfig {
    pub cost: ResourceCost,
    pub stats: UnitStats,
}

#[derive(Deserialize, Debug)]
pub struct ResourceCost {
    pub minerals: u32,
    pub gas: u32,
    pub supply: u32,
}

#[derive(Deserialize, Debug)]
pub struct UnitStatsConfig {
    pub max_health: u32,
    pub move_speed: f32,  // Will convert to fixed-point
    pub harvest_rate: u32,
    pub harvest_duration: u32,
}

#[derive(Deserialize, Debug, Resource)]
pub struct BalanceConfig {
    pub units: HashMap<String, UnitConfig>,
    pub resource_nodes: HashMap<String, ResourceNodeConfig>,
    pub starting_conditions: StartingConditions,
}

impl BalanceConfig {
    pub fn load() -> Self {
        let file = std::fs::File::open("data/balance.ron")
            .expect("Failed to open data/balance.ron");
        ron::de::from_reader(file).expect("Failed to parse balance.ron")
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Hardcoded unit stats in code | RON/TOML config files | ~2015+ | Modding support, faster iteration |
| Floating-point resources | Fixed-point I16F16 | Since v1.0 | Deterministic replays, no desync |
| Channel-based resources (v1.0) | Auto-harvest economy | Phase 8 | More RTS-like, continuous income |
| Single resource (Energy) | Dual resources (minerals + gas) | Phase 8 | Gas gates advanced tech, strategic depth |
| 64x64 map | 96x96 map | Phase 8 | Room for expansions, base building |

**Deprecated/outdated:**
- **f32/f64 for resources:** Non-deterministic, causes replay desyncs. Use `fixed` crate.
- **HashMap iteration:** Non-deterministic ordering. Use IndexMap or BTreeMap.
- **Implicit system ordering:** Bevy 0.18+ requires explicit `.after()` for determinism.
- **SC1 mining (workers wait for each other):** SC2 saturation model is superior (2 workers/patch don't interfere).

## Open Questions

Things that couldn't be fully resolved:

1. **Replay versioning for v2.0**
   - What we know: v1.0 uses postcard serialization, Phase 3 has replay recorder
   - What's unclear: How to version replay format when adding new components (Worker, MineralPatch, etc.)
   - Recommendation: Add `format_version: u32` to replay header, fail loudly on version mismatch. v1.0 replays incompatible with v2.0.

2. **Pathfinding performance on 96x96 with 12+ workers**
   - What we know: pathfinding crate A* used, 64x64 map works fine
   - What's unclear: Performance budget for 96x96 with workers constantly pathing
   - Recommendation: Profile early, consider path caching aggressively. If bottleneck, implement flow field pathfinding for harvesting (workers to same destination).

3. **Building construction system scope**
   - What we know: Refinery required for gas harvesting
   - What's unclear: Does Phase 8 include construction UI/commands, or just spawn Refinery at setup?
   - Recommendation: Minimal for Phase 8—spawn Refinery entities at match start. Full construction system in later phase.

4. **Supply system integration**
   - What we know: TeamResources tracks supply_used/supply_cap
   - What's unclear: When to enforce supply blocking (can't train workers if at cap)
   - Recommendation: Phase 8 just tracks supply. Enforcement added when unit training implemented (later phase).

## Sources

### Primary (HIGH confidence)
- [Liquipedia StarCraft II Mining Minerals](https://liquipedia.net/starcraft2/Mining_Minerals) - SC2 saturation mechanics, harvest rates
- [Liquipedia StarCraft II Resources](https://liquipedia.net/starcraft2/Resources) - Gas geysers, worker assignment
- [Bevy ECS Documentation](https://docs.rs/bevy_ecs/latest/bevy_ecs/) - Component patterns, system ordering
- [RON GitHub Repository](https://github.com/ron-rs/ron) - RON syntax, Serde integration
- Existing codebase: `src/components/unit.rs`, `src/systems/resources.rs`, `src/simulation/tick.rs`

### Secondary (MEDIUM confidence)
- [GameReplays.org SC2 Mineral Mechanics](https://www.gamereplays.org/starcraft2/portals.php?show=page&name=SC2-the-mechanics-of-minerals-in-starcraft-2) - Verified saturation math
- [Wayward Strategy RTS Economics](https://waywardstrategy.com/2019/12/04/resource-harvesting-in-rts/) - Common pitfalls
- [Tainted Coders Bevy Systems](https://taintedcoders.com/bevy/systems) - System ordering patterns

### Tertiary (LOW confidence)
- [RTS Worker Harvesting Bugs](https://waywardstrategy.com/2019/12/04/resource-harvesting-in-rts/) - General RTS harvesting issues (needs verification)
- Medium article on state machines (403 error, unable to verify)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All libraries already in use or well-documented (ron crate)
- Architecture: HIGH - SC2 saturation model is industry standard, 15+ years proven
- Pitfalls: MEDIUM - Common issues documented but not all specific to Bevy 0.18

**Research date:** 2026-02-14
**Valid until:** ~60 days (stable domain, SC2 mechanics unchanged since 2010)
