# Phase 14: Agent API & Win Conditions - Research

**Researched:** 2026-02-15
**Domain:** RTS Game Server API & Win Condition Systems
**Confidence:** HIGH

## Summary

Phase 14 extends the agent API with missing RTS commands (gather, attack_building, surrender) and implements comprehensive win conditions (elimination, VP threshold, time limit, surrender). The research reveals that **most "new" commands already exist** in the codebase from Phases 9-12 (Build, Produce, Research, SetRallyPoint, UseAbility). The protocol uses a WebSocket-based JSON API with server-side validation, and the simulation already has VP victory and time limit infrastructure.

**Key findings:**
- 7 of 10 "new commands" already exist as UnitAction variants (Build, Produce, Research, SetRallyPoint, UseAbility, CancelBuild, CancelProduction)
- Missing: `Gather` command, `AttackBuilding` command, `Surrender` command
- Observations already include VP and energy, but missing: minerals/gas, supply, buildings list, upgrades, production queues
- VP victory (1000 threshold) exists, time limit exists (currently 7200 ticks = 12 min), forfeit exists
- Missing: elimination win condition, surrender command, time limit adjustment to 20 min (12000 ticks)
- Tiebreaker logic exists (VP count) but doesn't include resource value calculation

**Primary recommendation:** Focus on the 3 missing commands (Gather, AttackBuilding, Surrender) and enhanced observations (RTS data). Win conditions require minor additions (elimination check, surrender command, time limit adjustment, tiebreaker enhancement).

## Standard Stack

The established architecture for Phase 14:

### Core Components Already Present
| Component | Version | Purpose | Status |
|-----------|---------|---------|--------|
| bevy_ecs | 0.14 | ECS simulation core | ✅ Implemented |
| tokio | 1.x | Async runtime for WebSocket | ✅ Implemented |
| axum | 0.7 | HTTP/WebSocket server | ✅ Implemented |
| serde | 1.x | JSON serialization | ✅ Implemented |
| serde_json | 1.x | JSON values | ✅ Implemented |

### Existing Protocol
| Component | Location | Purpose |
|-----------|----------|---------|
| `protocol.rs` | `src/server/protocol.rs` | Message types (ClientMessage, ServerMessage, UnitAction) |
| `validation.rs` | `src/server/validation.rs` | Server-side action validation |
| `observation.rs` | `src/server/observation.rs` | Fog-of-war filtered observations |
| `orchestrator.rs` | `src/server/orchestrator.rs` | Match lifecycle, action handling |
| `game_state.rs` | `src/resources/game_state.rs` | Win conditions, match state |

### No New Dependencies Required
Phase 14 uses existing infrastructure. No new crates needed.

## Architecture Patterns

### Recommended Implementation Structure

```
src/
├── server/
│   ├── protocol.rs         # Add Gather, AttackBuilding, Surrender variants
│   ├── validation.rs       # Add validation for new commands
│   ├── observation.rs      # Enhance Observe message with RTS data
│   └── orchestrator.rs     # Add surrender handling, elimination check
├── resources/
│   └── game_state.rs       # Add Elimination WinReason, tiebreaker logic
└── systems/
    └── (existing systems)  # Reuse economy, building systems
```

### Pattern 1: Command Extensions (UnitAction enum)

**What:** Add new action variants to existing enum
**When to use:** When agent needs to issue new command types
**Example:**
```rust
// src/server/protocol.rs
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnitAction {
    // ... existing variants (Move, Attack, Build, Produce, etc.)

    /// Worker harvests specific resource (mineral or gas)
    Gather {
        unit_id: UnitId,
        resource_type: String,  // "minerals" or "gas"
        target_x: u16,
        target_y: u16,
    },

    /// Unit attacks enemy building
    AttackBuilding {
        unit_id: UnitId,
        building_id: u16,
    },
}

// Surrender is a ClientMessage variant, not UnitAction
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    // ... existing variants

    /// Agent surrenders the match
    Surrender {},
}
```

### Pattern 2: Enhanced Observations

**What:** Add RTS data fields to ServerMessage::Observe
**When to use:** When agent needs strategic information for decision-making
**Example:**
```rust
// src/server/protocol.rs
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Observe {
        tick: u64,
        units: Vec<UnitSnapshot>,
        control_points: Vec<ControlPointSnapshot>,
        resource_nodes: Vec<ResourceNodeSnapshot>,
        vp: [u32; 2],
        energy: u32,
        events: Vec<EventSnapshot>,

        // NEW: RTS data for agent decision-making
        minerals: i32,           // Current team minerals
        gas: i32,                // Current team gas
        supply_used: u32,        // Current supply used
        supply_cap: u32,         // Current supply capacity
        buildings: Vec<BuildingSnapshot>,  // Own buildings + visible enemy
        upgrades: Vec<String>,   // Researched upgrades (e.g., "WeaponLv1")
        production_queues: Vec<ProductionQueueSnapshot>,  // Per-building queue
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildingSnapshot {
    pub building_id: u16,
    pub building_type: String,
    pub x: u16,
    pub y: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub team: u8,               // Own or enemy (if visible)
    pub is_constructing: bool,  // True if under construction
    pub construction_progress: u8,  // 0-100 if constructing
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionQueueSnapshot {
    pub building_id: u16,
    pub queue: Vec<String>,     // Unit type names in queue
    pub current_progress: u8,   // 0-100 for currently producing unit
}
```

### Pattern 3: Win Condition Checks

**What:** Centralized win condition evaluation in tick loop
**When to use:** After each simulation tick to detect match end
**Example:**
```rust
// src/simulation/tick.rs - win_check_system
pub fn win_check_system(
    mut match_state: ResMut<MatchState>,
    tick: Res<TickCounter>,
    config: Res<MatchConfig>,
    mut events: ResMut<EventLog>,
    units: Query<&Unit>,
    buildings: Query<&Building>,
) {
    if match_state.is_ended() {
        return;
    }

    // Check elimination (all units + all buildings destroyed)
    let team0_alive = units.iter().any(|u| u.team.0 == 0) || buildings.iter().any(|b| b.team.0 == 0);
    let team1_alive = units.iter().any(|u| u.team.0 == 1) || buildings.iter().any(|b| b.team.0 == 1);

    if !team0_alive {
        match_state.end_match(1, WinReason::Elimination);
        events.emit(GameEvent::MatchEnded { winner: Some(1), final_vp: match_state.vp, reason: 3 });
        return;
    }
    if !team1_alive {
        match_state.end_match(0, WinReason::Elimination);
        events.emit(GameEvent::MatchEnded { winner: Some(0), final_vp: match_state.vp, reason: 3 });
        return;
    }

    // Check time limit (already exists)
    if match_state.check_time_limit(tick.current, config.max_ticks) {
        // ... emit event
    }

    // Note: VP threshold check happens in vp_generation_system via MatchState::add_vp()
}
```

### Pattern 4: Surrender Handling

**What:** Agent sends Surrender message, server ends match immediately
**When to use:** When agent decides to concede
**Example:**
```rust
// src/server/orchestrator.rs - apply_commands
fn handle_surrender(&mut self, team: u8) {
    let world = self.sim.world_mut();
    let mut match_state = world.get_resource_mut::<MatchState>().unwrap();
    match_state.forfeit(team);  // Already implemented!

    // Send MatchEnd to both agents
    self.send_match_end().await;
}
```

### Anti-Patterns to Avoid

- **Duplicate validation logic:** Use existing `validate_action` patterns, don't create separate validation paths
- **Hardcoded resource IDs:** Use `MineralPatch` and `GasGeyser` queries, not position-based lookups
- **Breaking fog-of-war:** Observations must respect `TeamVisibility` grid (already handled by `build_observation`)
- **Multiple win checks per tick:** Keep win_check_system as the single source of truth

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Action validation | Custom validator per action | Extend `validation.rs` patterns | Consistent error messages, testing |
| Resource queries | Position-based lookups | ECS queries (`MineralPatch`, `GasGeyser`) | Handles depletion, respawn |
| Fog filtering | Manual visibility checks | `TeamVisibility` grid in `build_observation` | Already tested, edge cases handled |
| JSON serialization | Custom serialization | `#[serde(tag = "type")]` enum | Type-safe, tested, standard |
| Match end broadcasting | Manual message sending | `send_match_end()` in orchestrator | Handles both agents, recording |
| Tiebreaker logic | Manual resource counting | Query `TeamResources`, units, buildings | Accurate, accounts for all assets |

**Key insight:** Phase 14 is primarily about **composition, not creation**. The infrastructure exists; we're adding variants and queries.

## Common Pitfalls

### Pitfall 1: Forgetting Fog-of-War for Buildings

**What goes wrong:** Agent observes enemy buildings outside vision range
**Why it happens:** `build_observation` currently shows all control points/resource nodes without fog checks
**How to avoid:** Add fog filtering for enemy buildings (own buildings always visible)
**Warning signs:** Agent can see enemy building locations without scouting

```rust
// WRONG: Show all buildings
for (building, pos) in building_query.iter(world) {
    buildings.push(BuildingSnapshot { ... });
}

// RIGHT: Filter enemy buildings by fog
for (building, pos) in building_query.iter(world) {
    if building.team.0 == team || team_grid.is_visible(pos.x, pos.y) {
        buildings.push(BuildingSnapshot { ... });
    }
}
```

### Pitfall 2: Time Limit Off-By-One

**What goes wrong:** Time limit triggers at wrong tick count
**Why it happens:** Confusion between real time and tick count (10 Hz = 10 ticks/second)
**How to avoid:** 20 minutes = 20 * 60 * 10 = 12000 ticks (not 7200)
**Warning signs:** Match ends at 12 minutes instead of 20

```rust
// WRONG: 7200 ticks = 12 minutes
impl Default for MatchConfig {
    fn default() -> Self {
        Self::new(7200, 10)
    }
}

// RIGHT: 12000 ticks = 20 minutes
impl Default for MatchConfig {
    fn default() -> Self {
        Self::new(12000, 10)
    }
}
```

### Pitfall 3: Surrender vs Forfeit Confusion

**What goes wrong:** Using `forfeit()` for both surrender and timeout
**Why it happens:** Both end the match with the other team winning
**How to avoid:** Keep `WinReason::Forfeit` for timeouts, use `WinReason::Surrender` for agent-initiated surrender
**Warning signs:** Cannot distinguish surrender from timeout in match results

```rust
// WRONG: Reuse forfeit for surrender
ClientMessage::Surrender {} => {
    match_state.forfeit(team);  // Uses WinReason::Forfeit
}

// RIGHT: Add separate surrender method
ClientMessage::Surrender {} => {
    match_state.surrender(team);  // Uses WinReason::Surrender
}
```

### Pitfall 4: AttackBuilding vs Attack Confusion

**What goes wrong:** Agent issues `Attack { target_id: building_id }` instead of `AttackBuilding`
**Why it happens:** Buildings don't have UnitId, only BuildingId (u16)
**How to avoid:** Validate that `Attack` target is a unit, `AttackBuilding` target is a building
**Warning signs:** Validation errors for attacking buildings with Attack command

### Pitfall 5: Gather Command Redundancy

**What goes wrong:** Creating separate commands for `GatherMinerals` and `GatherGas`
**Why it happens:** Thinking about harvest types separately
**How to avoid:** Single `Gather` command with `resource_type` field, validation checks resource exists at position
**Warning signs:** Duplicate validation logic for minerals vs gas

### Pitfall 6: Incomplete Elimination Check

**What goes wrong:** Checking only units or only buildings, not both
**Why it happens:** Assuming one check is sufficient
**How to avoid:** Team is eliminated only when BOTH all units AND all buildings are destroyed
**Warning signs:** Match ends when team still has buildings but no units

```rust
// WRONG: Check only units
if !units.iter().any(|u| u.team.0 == 0) {
    match_state.end_match(1, WinReason::Elimination);
}

// RIGHT: Check both units AND buildings
let team0_alive = units.iter().any(|u| u.team.0 == 0) || buildings.iter().any(|b| b.team.0 == 0);
if !team0_alive {
    match_state.end_match(1, WinReason::Elimination);
}
```

## Code Examples

Verified patterns from codebase analysis:

### Existing Action Validation Pattern

```rust
// Source: src/server/validation.rs
pub fn validate_action(
    action: &UnitAction,
    team: u8,
    _current_tick: u64,
    world: &mut World,
) -> Result<(), ValidationError> {
    // 1. Extract unit_id or building_id
    // 2. Query entity existence
    // 3. Check ownership (unit.team.0 == team)
    // 4. Check alive status
    // 5. Action-specific validation

    match action {
        UnitAction::Move { unit_id, target_x, target_y } => {
            // Validate bounds
            let map = world.resource::<GameMap>();
            if *target_x >= map.width as u16 || *target_y >= map.height as u16 {
                return Err(ValidationError::TargetOutOfBounds { ... });
            }
        }
        // ... other variants
    }
    Ok(())
}
```

### Existing Win Check Pattern

```rust
// Source: src/resources/game_state.rs
impl MatchState {
    pub fn check_time_limit(&mut self, current_tick: u64, max_ticks: u64) -> bool {
        if self.phase != MatchPhase::Running {
            return false;
        }

        if current_tick >= max_ticks {
            // Determine winner by VP count
            let winner = if self.vp[0] > self.vp[1] {
                0
            } else if self.vp[1] > self.vp[0] {
                1
            } else {
                // Tie: team 0 wins (deterministic tiebreaker)
                0
            };

            self.end_match(winner, WinReason::TimeLimit);
            true
        } else {
            false
        }
    }
}
```

### Observation Building Pattern

```rust
// Source: src/server/observation.rs
pub fn build_observation(world: &mut World, team: u8, tick: u64) -> ServerMessage {
    // 1. Clone visibility grid to avoid borrow conflicts
    let team_grid = {
        let visibility = world.get_resource::<TeamVisibility>().unwrap();
        visibility.grids[team_idx].clone()
    };

    // 2. Query entities with fog filtering
    for (unit, pos, health, alive) in query.iter(world) {
        if unit.team.0 == team || team_grid.is_unit_visible(pos) {
            units.push(UnitSnapshot { ... });
        }
    }

    // 3. Build message
    ServerMessage::Observe {
        tick,
        units,
        control_points,
        resource_nodes,
        vp: match_state.vp,
        energy: team_energy.energy[team_idx],
        events,
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Fixed 12-minute time limit | Configurable MatchConfig | Phase 1 | Can adjust to 20 minutes via config |
| No VP victory | 1000 VP threshold | Phase 13 | Already implemented |
| Forfeit only on timeout | Forfeit + Surrender | Phase 14 (NEW) | Need to add Surrender |
| No elimination check | Check units + buildings | Phase 14 (NEW) | Need to implement |
| Basic observations | Enhanced RTS data | Phase 14 (NEW) | Need to add fields |
| Simple tiebreaker (VP) | Resource value tiebreaker | Phase 14 (NEW) | Need to enhance |

**Deprecated/outdated:**
- **Old tiebreaker:** Team 0 wins on VP tie → **New:** Calculate resource value of remaining army + buildings
- **Old time limit:** 7200 ticks (12 min) → **New:** 12000 ticks (20 min)

## Open Questions

Things that couldn't be fully resolved:

1. **Tiebreaker Resource Value Calculation**
   - What we know: Need to calculate "total resource value of army + buildings"
   - What's unclear: Exact formula (unit cost + building cost? Current HP percentage?)
   - Recommendation: Sum mineral + gas cost of all alive units and buildings (ignore HP %)

2. **Gather Command Target Resolution**
   - What we know: Agent specifies `resource_type` ("minerals" or "gas") and position
   - What's unclear: How to resolve nearest patch/geyser if position is approximate?
   - Recommendation: Exact position matching only (agent must target specific patch/geyser)

3. **AttackBuilding vs Auto-Targeting**
   - What we know: Combat system has auto-targeting for units
   - What's unclear: Should AttackBuilding bypass auto-targeting or just prefer buildings?
   - Recommendation: Explicit command to attack specific building, bypasses unit targeting

4. **Production Queue Visibility**
   - What we know: Observations should include production queues for own buildings
   - What's unclear: Should agent see enemy production queues for visible enemy buildings?
   - Recommendation: Own buildings only (hide enemy queues for strategic fog)

## Sources

### Primary (HIGH confidence)
- **Codebase analysis** - Direct inspection of:
  - `src/server/protocol.rs` - Existing UnitAction enum, message types
  - `src/server/validation.rs` - Validation patterns, error messages
  - `src/server/observation.rs` - Observation building, fog filtering
  - `src/server/orchestrator.rs` - Match lifecycle, action handling
  - `src/resources/game_state.rs` - Win conditions, MatchState API
  - `src/simulation/tick.rs` - win_check_system, time limit (7200 ticks)

### Secondary (MEDIUM confidence)
- **Phase requirements** - User-provided phase description and requirements list

### Tertiary (LOW confidence)
- None used - all findings from direct codebase inspection

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All dependencies already present in Cargo.toml
- Architecture: HIGH - Patterns extracted from existing implemented phases
- Pitfalls: HIGH - Based on typical RTS API mistakes and existing validation patterns

**Research date:** 2026-02-15
**Valid until:** 2026-03-15 (30 days for stable infrastructure)

**Critical findings:**
1. Most "new" commands already exist (Build, Produce, Research, SetRallyPoint, UseAbility)
2. Missing commands: Gather, AttackBuilding, Surrender (3 total)
3. Observations need enhancement: minerals, gas, supply, buildings, upgrades, production queues
4. Win conditions partially exist: VP victory ✅, time limit ✅ (wrong duration), forfeit ✅
5. Missing: elimination check, surrender command, enhanced tiebreaker
6. Time limit must change from 7200 ticks (12 min) to 12000 ticks (20 min)
