# Phase 19: Server Observation Enrichment - Research

**Researched:** 2026-02-17
**Domain:** Rust/bevy_ecs server — observation pipeline enrichment
**Confidence:** HIGH

## Summary

Phase 19 enriches the Rust server's `Observe` message with six new capabilities that directly support the LLM Agent Design (v3.0) vision. The changes are entirely within existing Rust code — no new crates, no new framework concepts. All six requirements map to modifications of existing structs, the observation builder function, and two new event types.

The codebase is well-structured with clear separation: protocol types live in `src/server/protocol.rs`, the observation builder in `src/server/observation.rs`, events in `src/types/event.rs`, ECS components in `src/components/`, and systems in `src/systems/`. Every change stays within this existing architecture.

**Primary recommendation:** Implement all six SENR requirements as incremental modifications to existing files. No new files, no new crates, no architectural changes. The hardest requirement (SENR-01/02: unit activity) requires deriving activity from existing ECS components since there is no explicit "activity" state on units today.

## Standard Stack

### Core (already in project, no additions needed)

| Library | Purpose | Already Used |
|---------|---------|--------------|
| `bevy_ecs` | ECS framework — components, queries, resources, systems | Yes |
| `serde` / `serde_json` | Serialization for WebSocket JSON protocol | Yes |
| `indexmap` | Deterministic iteration for balance config | Yes |

### No New Dependencies

Phase 19 requires zero new crate dependencies. All work is additive modifications to existing code using existing patterns.

## Architecture Patterns

### Existing Project Structure (relevant subset)

```
src/
├── components/
│   ├── unit.rs           # Unit, Health, AttackState, MovementTarget, Alive, Dead
│   ├── building.rs       # Building, ProductionQueue, ConstructionState
│   ├── economy.rs        # Worker, HarvestState, MineralPatch, GasGeyser
│   ├── abilities.rs      # StimPack, SiegeMode, Cloak, SniperSetup, etc.
│   └── fog.rs            # VisionRadius, SmokeCloud
├── server/
│   ├── protocol.rs       # UnitSnapshot, BuildingSnapshot, ServerMessage, etc.
│   ├── observation.rs    # build_observation() — THE main function to modify
│   ├── orchestrator.rs   # MatchOrchestrator — calls build_observation()
│   └── validation.rs     # Action validation
├── systems/
│   ├── combat.rs         # combat_system (auto-targeting, damage)
│   ├── movement.rs       # movement_system (path following)
│   ├── production.rs     # production_system (queue + timers)
│   ├── worker_ai.rs      # worker_ai_system (harvest state machine)
│   └── construction.rs   # construction_system, turret_attack_system
├── resources/
│   ├── events.rs         # EventLog resource
│   ├── balance.rs        # BalanceConfig (costs, build times)
│   ├── economy.rs        # TeamResources (minerals, gas, supply)
│   └── upgrades.rs       # TeamUpgrades, UpgradeState
├── types/
│   └── event.rs          # GameEvent enum, LodLevel, TimestampedEvent
└── simulation/
    └── tick.rs           # Simulation struct, system schedule ordering
```

### Pattern 1: Observation Builder (the core pattern for this phase)

**What:** `build_observation()` in `src/server/observation.rs` takes `&mut World`, a team id, and a tick, then queries all relevant ECS data and constructs a `ServerMessage::Observe`.

**How it works:**
1. Clone visibility grid to avoid borrow conflicts
2. Query entities with `world.query::<(components...)>()`
3. Iterate results, filter by fog-of-war visibility
4. Build snapshot structs and collect into Vecs
5. Return `ServerMessage::Observe { ... }`

**Key constraint:** Uses `&mut World` (not system parameters), so ECS queries are done via `world.query::<...>()` pattern, not the `Query<>` system parameter pattern.

```rust
// Existing pattern from observation.rs:
let mut query = world.query::<(&Unit, &FixedPos, &Health, Option<&Alive>)>();
for (unit, pos, health, alive) in query.iter(world) {
    // filter + build snapshot
    units.push(UnitSnapshot { ... });
}
```

**For SENR-01/02:** Add more components to the query tuple:
```rust
let mut query = world.query::<(
    &Unit, &FixedPos, &Health, Option<&Alive>,
    Option<&MovementTarget>, Option<&AttackState>,
    Option<&HarvestState>, Option<&Dead>,
)>();
```

### Pattern 2: Protocol Snapshot Structs

**What:** Data transfer objects in `protocol.rs` that serialize to JSON via serde. These are the "wire format."

**Existing pattern:**
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitSnapshot {
    pub unit_id: UnitId,
    pub unit_type: String,
    pub x: u16,
    pub y: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub alive: bool,
}
```

**For SENR-01/02:** Add new fields to `UnitSnapshot`:
```rust
pub struct UnitSnapshot {
    // ... existing fields ...
    pub activity: String,           // SENR-01
    pub activity_target: Option<serde_json::Value>,  // SENR-02
}
```

### Pattern 3: Event System with LOD Levels

**What:** `GameEvent` enum in `types/event.rs` with LOD classification. Events are emitted via `EventLog::emit()` and filtered by LOD level.

**Existing pattern:**
```rust
// Define event variant
GameEvent::UnitDied { unit_id: UnitId, killer_id: Option<UnitId> },

// Classify LOD level
GameEvent::UnitDied { .. } => LodLevel::Lod1,

// Emit in a system
events.emit(GameEvent::UnitDied { unit_id, killer_id });
```

**For SENR-03/04:** Add `UnitUnderAttack` and `BuildingUnderAttack` as LOD1 events.

### Pattern 4: Debouncing with ECS Components

**What:** Debouncing (SENR-03/04 requires 2s per-entity debounce) is best done with an ECS component tracking last-emitted tick. At 10Hz, 2 seconds = 20 ticks.

**Recommended approach:**
```rust
// New component in components/unit.rs or components/building.rs
#[derive(Component, Debug)]
pub struct LastAttackAlert {
    pub tick: u64,
}
```

Check in combat_system: if `current_tick - last_alert_tick >= 20`, emit event and update the component.

### Anti-Patterns to Avoid

- **Don't create a separate "activity tracking" system.** Derive activity from existing components at observation time. This avoids synchronization bugs and keeps the source of truth in existing systems.
- **Don't add activity as a new ECS Component on units.** Activity is a derived/computed property, not authoritative state. Computing it during observation from existing components (MovementTarget, AttackState, HarvestState, ConstructionState) is simpler and always correct.
- **Don't break existing JSON serialization.** New fields on snapshots must use `Option<>` or have defaults to maintain backward compatibility with existing agents that don't parse them. Use `#[serde(default)]` or `Option<>`.
- **Don't make debounce state part of the simulation's deterministic schedule unless necessary.** The debounce component approach IS deterministic since it uses tick counts, not wall-clock time.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Activity derivation | A new system that tracks activity transitions | Derive from existing components at observation time | Activity is always derivable from (MovementTarget, AttackState, HarvestState, ConstructionState, Dead, Alive). No new state needed. |
| `can_afford` calculation | Custom affordability logic | Query `BalanceConfig` + `TeamResources` at observation time | All cost data is already in `balance.ron`. Just compare minerals/gas/supply. |
| `ticks_remaining` for production | A separate tracking mechanism | Read `ProductionQueue.current_timer` directly | The timer already exists as `Option<u32>` on the component. Just expose it in the snapshot. |
| Event debouncing | Timer-based deduplication in EventLog | Per-entity `LastAttackAlert` component | Component-based debounce is deterministic and integrated with ECS lifecycle (auto-cleaned on entity despawn). |

**Key insight:** Every piece of data this phase needs already exists somewhere in the ECS world. The work is purely about surfacing existing data through the observation pipeline.

## Common Pitfalls

### Pitfall 1: Bevy ECS Query Tuple Limits

**What goes wrong:** Bevy queries have a tuple limit (typically 15 elements). Adding too many `Option<&Component>` to a single query can exceed this limit.
**Why it happens:** SENR-01/02 requires querying many components to derive activity (Unit, FixedPos, Health, Alive, MovementTarget, AttackState, Worker, HarvestState, Dead).
**How to avoid:** The current unit query has 4 components. Adding 4-5 more puts us at 8-9, well within limits. If needed, split into two passes: one for core snapshot data, one for activity derivation.
**Warning signs:** Compilation error about tuple length.

### Pitfall 2: World Borrow Conflicts in build_observation()

**What goes wrong:** `build_observation()` takes `&mut World` and uses `world.query()` — two queries on the same world can't be active simultaneously if they overlap.
**Why it happens:** The function already handles this by cloning data or dropping queries before starting new ones.
**How to avoid:** Follow existing pattern: collect data from one query into a Vec before starting the next query. Clone visibility grid pattern already shows this.
**Warning signs:** Borrow checker errors about `world` being borrowed mutably and immutably.

### Pitfall 3: Breaking Backward Compatibility

**What goes wrong:** Adding required fields to `UnitSnapshot` or `ServerMessage::Observe` breaks existing agents that parse the old format.
**Why it happens:** serde requires all fields unless they have defaults.
**How to avoid:** New fields on `UnitSnapshot` should have `#[serde(default)]` attribute. `activity` could default to `"idle"`. `activity_target` is already `Option<>` so it's fine. For `can_afford` on Observe, it's a new Vec field — empty vec is safe default.
**Warning signs:** Agent connection failures after deploy.

### Pitfall 4: Debounce Component Lifecycle

**What goes wrong:** `LastAttackAlert` component persists on dead/despawned entities, or isn't cleaned up properly.
**Why it happens:** Not considering entity lifecycle in the debounce design.
**How to avoid:** Dead units are either removed from the world (via `death_system`) or have `Alive` removed. Dead units don't get attacked, so the component is inert. Buildings destroyed via `building_destruction_system` are despawned — component goes with them.
**Warning signs:** Memory leaks or stale data in long matches.

### Pitfall 5: Determinism with Attack Event Emission

**What goes wrong:** `UnitUnderAttack` / `BuildingUnderAttack` events emitted non-deterministically (different order per run).
**Why it happens:** combat_system iterates units and the emission order might vary.
**How to avoid:** The combat system already sorts attackers by `UnitId` for determinism. Events emitted within the combat loop will be in deterministic order. Verify this holds for the new attack alert events.
**Warning signs:** Replay divergence or different event sequences between runs with same seed.

### Pitfall 6: can_afford Calculation Correctness

**What goes wrong:** `can_afford` list includes items the team can't actually build (missing prerequisites, queue full, building locked).
**Why it happens:** Only checking resource costs but not tech tree requirements.
**How to avoid:** For Phase 19, keep `can_afford` simple: just check minerals + gas + supply against BalanceConfig costs. Tech tree filtering is a v3.0 client-side concern. Document this limitation.
**Warning signs:** LLM tries to build things it can't actually build.

## Code Examples

### SENR-01/02: Activity Derivation (in build_observation)

The key insight: activity is derived from existing ECS components at observation time. No new component needed.

```rust
// In build_observation(), change the unit query to include activity-relevant components:
let mut query = world.query::<(
    &Unit, &FixedPos, &Health, Option<&Alive>,
    Option<&MovementTarget>, Option<&AttackState>,
)>();

// After building core snapshot fields, derive activity:
// Workers need separate handling because they have HarvestState

// For combat units (non-workers):
let activity = if !is_alive {
    "dead"
} else if let Some(attack_state) = attack_state_opt {
    if attack_state.cooldown_remaining > 0 {
        "attacking"  // Recently attacked (cooldown active)
    } else if movement_target.is_some() {
        "moving"
    } else {
        "idle"
    }
} else if movement_target.is_some() {
    "moving"
} else {
    "idle"
};

// For workers, query HarvestState separately or include in the query:
// HarvestState::Idle -> "idle"
// HarvestState::MoveToResource { .. } -> "moving" (or "harvesting")
// HarvestState::Harvesting { .. } -> "harvesting"
// HarvestState::MoveToTownHall { .. } -> "moving"
// HarvestState::Depositing { .. } -> "harvesting"
// HarvestState::Building { .. } -> "constructing"
```

Activity target derivation:
```rust
// activity_target provides context for the activity:
let activity_target = match activity {
    "moving" => {
        // Get destination from MovementTarget
        if let Some(mt) = movement_target {
            if let Some(dest) = mt.path.last() {
                Some(serde_json::json!({"x": dest.0, "y": dest.1}))
            } else { None }
        } else { None }
    },
    "attacking" => None, // Combat system auto-targets; no persistent target tracked
    "harvesting" => {
        // Get resource node position from HarvestState
        // Requires additional query for entity positions
        None // Simplified; can enhance later
    },
    _ => None,
};
```

### SENR-03/04: Under-Attack Events with Debounce

```rust
// In types/event.rs, add to GameEvent enum:
UnitUnderAttack {
    unit_id: UnitId,
    attacker_id: UnitId,
    pos: (u16, u16),
},
BuildingUnderAttack {
    building_id: u16,
    attacker_id: UnitId,
    pos: (u16, u16),
},

// LOD classification (LOD1 = sent to agents):
GameEvent::UnitUnderAttack { .. } => LodLevel::Lod1,
GameEvent::BuildingUnderAttack { .. } => LodLevel::Lod1,

// Debounce component (in components/unit.rs or new):
#[derive(Component, Debug)]
pub struct LastAttackAlert {
    pub tick: u64,
}

// In combat_system (systems/combat.rs), after dealing damage:
// Check debounce before emitting
let should_alert = match world.get::<LastAttackAlert>(target_entity) {
    Some(last) => current_tick - last.tick >= 20, // 2s at 10Hz
    None => true, // Never alerted before
};
if should_alert {
    events.emit(GameEvent::UnitUnderAttack {
        unit_id: target_unit.id,
        attacker_id: attacker_unit.id,
        pos: (target_x, target_y),
    });
    // Update or insert LastAttackAlert
    commands.entity(target_entity).insert(LastAttackAlert { tick: current_tick });
}
```

**Note:** The combat_system uses `Query` parameters (not `&mut World`), so `commands.entity().insert()` is the correct pattern. However, the current combat_system signature would need a `Res<TickCounter>` parameter added to access current_tick.

### SENR-05: can_afford in Observe Message

```rust
// In protocol.rs, add to ServerMessage::Observe:
can_afford: Vec<String>,

// In build_observation(), compute affordability:
let can_afford = if full_view {
    vec![]
} else {
    let balance = world.get_resource::<BalanceConfig>().unwrap();
    let minerals = team_resources.get_minerals(team);
    let gas = team_resources.get_gas(team);
    let supply_remaining = team_resources.supply_cap[team_idx]
        .saturating_sub(team_resources.supply_used[team_idx]);

    let mut affordable = Vec::new();

    // Check worker
    if minerals >= balance.worker.cost.minerals as i32
        && gas >= balance.worker.cost.gas as i32
        && supply_remaining >= balance.worker.cost.supply
    {
        affordable.push("Worker".to_string());
    }

    // Check each unit type
    for (name, config) in &balance.units {
        if minerals >= config.cost.minerals as i32
            && gas >= config.cost.gas as i32
            && supply_remaining >= config.cost.supply
        {
            affordable.push(name.clone());
        }
    }

    // Check each building type
    for (name, config) in &balance.buildings {
        if minerals >= config.cost.minerals as i32
            && gas >= config.cost.gas as i32
        {
            affordable.push(name.clone());
        }
    }

    affordable
};
```

### SENR-06: ticks_remaining in ProductionQueueSnapshot

```rust
// In protocol.rs, add to ProductionQueueSnapshot:
pub struct ProductionQueueSnapshot {
    pub building_id: u16,
    pub queue: Vec<String>,
    pub current_progress: u8,
    pub ticks_remaining: Option<u32>,  // NEW: raw ticks remaining for current production
}

// In build_observation(), the ticks_remaining is already available:
// queue.current_timer is Option<u32> — it IS ticks_remaining
queues.push(ProductionQueueSnapshot {
    building_id,
    queue,
    current_progress,
    ticks_remaining: current_timer,  // Already computed, just pass through
});
```

## Requirement-to-Code Mapping

| Requirement | Files to Modify | What Changes |
|------------|----------------|--------------|
| SENR-01: `activity` field | `protocol.rs` (UnitSnapshot), `observation.rs` (build_observation) | Add `activity: String` to UnitSnapshot; derive from components in query |
| SENR-02: `activity_target` field | `protocol.rs` (UnitSnapshot), `observation.rs` (build_observation) | Add `activity_target: Option<serde_json::Value>` to UnitSnapshot; derive from MovementTarget path |
| SENR-03: UnitUnderAttack event | `event.rs` (GameEvent), `combat.rs` (combat_system) | Add event variant + LOD1 classification; emit in combat with debounce |
| SENR-04: BuildingUnderAttack event | `event.rs` (GameEvent), `combat.rs` (combat_system) or `construction.rs` (turret not relevant — buildings attacked via combat) | Add event variant + LOD1 classification; emit when building takes damage |
| SENR-05: `can_afford` list | `protocol.rs` (ServerMessage::Observe), `observation.rs` (build_observation) | Add `can_afford: Vec<String>` to Observe; compute from BalanceConfig + TeamResources |
| SENR-06: `ticks_remaining` | `protocol.rs` (ProductionQueueSnapshot), `observation.rs` (build_observation) | Add `ticks_remaining: Option<u32>`; pass through `current_timer` value |

## Files Requiring Modification

| File | Changes | Scope |
|------|---------|-------|
| `src/server/protocol.rs` | Add fields to `UnitSnapshot`, `ProductionQueueSnapshot`, `ServerMessage::Observe` | Small — 3 struct modifications |
| `src/server/observation.rs` | Expand unit query, derive activity, compute can_afford, pass ticks_remaining | Medium — main implementation work |
| `src/types/event.rs` | Add `UnitUnderAttack` and `BuildingUnderAttack` variants, LOD classification | Small — 2 new enum variants |
| `src/systems/combat.rs` | Emit under-attack events with debounce check | Medium — add to damage logic |
| `src/components/unit.rs` or new component | Add `LastAttackAlert` debounce component | Small — 1 new component |
| `src/simulation/tick.rs` | No changes needed if debounce uses TickCounter accessed via `Res<TickCounter>` in combat_system | None likely |
| `src/server/orchestrator.rs` | Add new event types to the event visibility filter in observation.rs | Small — update event match arms |

## Complexity Assessment

| Requirement | Complexity | Reasoning |
|-------------|-----------|-----------|
| SENR-01 (activity) | Medium | Deriving activity from multiple component states requires careful logic. Workers vs combat units have different state machines. |
| SENR-02 (activity_target) | Medium | Extracting target from MovementTarget path is straightforward. Attack targets are harder since combat_system doesn't persist target choice. |
| SENR-03 (UnitUnderAttack) | Medium | New event type is easy. Debounce requires a new component and integration into combat_system which has complex query parameters. |
| SENR-04 (BuildingUnderAttack) | Medium | Same pattern as SENR-03 but for buildings. Need to find where building damage occurs (combat_system for units attacking buildings, turret_attack_system for turret combat). |
| SENR-05 (can_afford) | Low | Pure computation: iterate balance config, check against team resources. No ECS changes needed. |
| SENR-06 (ticks_remaining) | Low | `current_timer` already exists on `ProductionQueue`. Just pass it through to the snapshot. |

## State of the Art

| Current Approach | What Phase 19 Adds | Impact |
|--|----|--------|
| UnitSnapshot has position, health, alive only | Activity + activity_target fields | LLM can see what each unit is doing without guessing from position changes |
| No attack alert events | UnitUnderAttack / BuildingUnderAttack events | LLM client can implement interrupt-and-reorient pattern from design doc |
| No affordability information in observations | `can_afford` list in every Observe | LLM can make informed build decisions without tracking costs client-side |
| Production progress as percentage (0-100) | Raw `ticks_remaining` added alongside percentage | LLM can estimate when units will finish; client can compute time remaining |

## Open Questions

1. **Activity for units currently attacking:**
   - The combat system uses auto-targeting with no persistent "attack target" component. A unit's `AttackState.cooldown_remaining > 0` indicates it recently fired, but there's no record of WHO it attacked.
   - **Recommendation:** For SENR-01, use `cooldown_remaining > 0` to detect "attacking" state. For SENR-02 `activity_target`, leave as `null` for attacking units initially. A future phase could add an `AttackTarget` component to track persistent targets, but that's beyond Phase 19's scope.
   - Confidence: HIGH — this is a design tradeoff, not a technical blocker.

2. **Building damage source tracking for SENR-04:**
   - Buildings can take damage from: (a) units attacking via `AttackBuilding` action (processed in orchestrator.rs which applies damage directly), and (b) turret_attack_system doesn't attack buildings — it attacks enemy units.
   - Need to verify the exact code path for building damage. The orchestrator directly applies damage when processing `AttackBuilding` actions. The debounce component + event emission would need to happen there.
   - **Recommendation:** Search for where building `Health.current` is decremented. Add event emission at each damage point.
   - Confidence: MEDIUM — need to trace building damage paths precisely during implementation.

3. **Backward compatibility with existing Python agent:**
   - The Python agent (`llm_agent.py`) parses `UnitSnapshot` and `ProductionQueueSnapshot`. New fields need serde defaults.
   - **Recommendation:** Use `#[serde(default)]` on new fields. Python's json parsing ignores unknown keys by default, so the Python agent won't break even without updates.
   - Confidence: HIGH.

4. **Event visibility filtering for new attack events:**
   - `build_observation()` has a match on event types for fog-of-war filtering (lines 153-178 in observation.rs). The new `UnitUnderAttack` and `BuildingUnderAttack` events need to be added to this match.
   - **Recommendation:** Include these events if the unit/building belongs to the observing team (own team always sees alerts about their own units/buildings being attacked).
   - Confidence: HIGH.

## Sources

### Primary (HIGH confidence)
- Codebase analysis: `src/server/observation.rs` — observation builder pattern, 324 lines
- Codebase analysis: `src/server/protocol.rs` — snapshot structs + serialization, 531 lines
- Codebase analysis: `src/types/event.rs` — event system + LOD levels, 278 lines
- Codebase analysis: `src/systems/combat.rs` — combat system targeting + damage, 800+ lines
- Codebase analysis: `src/systems/production.rs` — production queue + timer logic, 753 lines
- Codebase analysis: `src/components/building.rs` — ProductionQueue component with current_timer
- Codebase analysis: `src/resources/balance.rs` — BalanceConfig with all costs
- Codebase analysis: `src/resources/economy.rs` — TeamResources (minerals, gas, supply)
- Codebase analysis: `src/components/economy.rs` — HarvestState (worker activity states)
- Codebase analysis: `src/components/unit.rs` — Unit components (MovementTarget, AttackState, Alive)
- Codebase analysis: `src/simulation/tick.rs` — System schedule ordering

### Secondary (MEDIUM confidence)
- Design document: `docs/LLM_AGENT_DESIGN.md` — v3.0 vision including screen format and Phase 1 priorities

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — no new dependencies, all existing patterns
- Architecture: HIGH — direct codebase analysis, clear modification points identified
- Pitfalls: HIGH — identified from actual code constraints (borrow checker, query limits, determinism)
- Code examples: HIGH — derived from existing codebase patterns, not hypothetical

**Research date:** 2026-02-17
**Valid until:** Indefinite (codebase-specific research, not library-version-dependent)
