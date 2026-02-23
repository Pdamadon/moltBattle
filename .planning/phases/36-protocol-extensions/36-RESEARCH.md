# Phase 36: Protocol Extensions - Research

**Researched:** 2026-02-22
**Domain:** Rust serde JSON protocol extension, ECS component-to-wire serialization
**Confidence:** HIGH

## Summary

Phase 36 adds two data fields to the existing WebSocket observation protocol: per-unit velocity (vx, vy) and a team visibility grid (96x96 flat array). Both are additive changes to existing serde-serialized structs, making this a relatively low-risk protocol extension.

The velocity data already exists in the ECS as the `FixedVel` component (set by `movement_system` every tick). The visibility grid already exists as `VisibilityGrid.visible: Vec<bool>` inside the `TeamVisibility` resource. The work is pure wire-format plumbing: read existing ECS data, serialize it into the observation JSON, and ensure backward compatibility via `#[serde(default)]`.

**Primary recommendation:** Add `vx: f32` and `vy: f32` to `UnitSnapshot`, add `visibility_grid: Vec<u8>` to `ServerMessage::Observe`, use `#[serde(default)]` on all new fields for backward compatibility, and expose `VisibilityGrid.visible` via a public accessor method.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| serde / serde_json | (existing) | JSON serialization for protocol messages | Already used throughout; all protocol structs derive Serialize/Deserialize |
| fixed (I20F12) | (existing) | Fixed-point arithmetic for positions/velocities | `FixedVel.dx`/`.dy` are `I20F12` type, need `.to_num::<f32>()` for wire format |
| bevy_ecs | (existing) | ECS queries for reading components | `FixedVel` is a Component queried alongside `FixedPos`, `Unit`, etc. |

### Supporting
No new dependencies required. All work uses existing crates.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `f32` for vx/vy on wire | `i32` fixed-point bits | f32 is human-readable in JSON, agents can use directly; fixed-point bits would require agents to decode |
| `Vec<u8>` (0/1) for visibility grid | `Vec<bool>` | u8 serializes as numbers in JSON (compact), bool serializes as true/false (verbose, ~5x larger); Vec<u8> is standard for grid data |
| Flat array for visibility | Nested `Vec<Vec<u8>>` | Flat is specified in requirements (9216-element array), matches internal storage, avoids 96 nested arrays in JSON |

## Architecture Patterns

### File Modification Map
```
src/server/protocol.rs        # Add vx, vy to UnitSnapshot; add visibility_grid to Observe
src/server/observation.rs      # Read FixedVel, convert to f32; read VisibilityGrid, convert to Vec<u8>
src/resources/visibility.rs    # Add public accessor for flat grid data
```

### Pattern 1: Adding Fields to Serde Structs with Backward Compatibility
**What:** Add new fields with `#[serde(default)]` so old clients that don't know about the field can still deserialize successfully.
**When to use:** Every time a new field is added to a protocol message.
**Example (from existing codebase):**
```rust
// Already used in protocol.rs for can_afford:
#[serde(default)]
pub can_afford: Vec<String>,

// Apply same pattern for new fields:
#[serde(default)]
pub vx: f32,
#[serde(default)]
pub vy: f32,
```
**Source:** Existing codebase pattern in `src/server/protocol.rs` line 63-64

### Pattern 2: Reading FixedVel in Observation Builder
**What:** Add `FixedVel` to the existing unit query in `build_observation()`, convert to f32 for the wire format.
**When to use:** When the ECS already has the data and we just need to pipe it to the observation.
**Example:**
```rust
// Current query (observation.rs line 50-53):
let mut query = world.query::<(
    &Unit, &FixedPos, &Health, Option<&Alive>,
    Option<&MovementTarget>, Option<&AttackState>,
)>();

// Extended query (add &FixedVel):
let mut query = world.query::<(
    &Unit, &FixedPos, &FixedVel, &Health, Option<&Alive>,
    Option<&MovementTarget>, Option<&AttackState>,
)>();
```
**Source:** `src/server/observation.rs` lines 50-55, `src/components/unit.rs` line 262 (`FixedVel::zero()` spawned on all units)

### Pattern 3: Exposing Grid Data via Accessor
**What:** Add a `pub fn as_u8_slice(&self) -> Vec<u8>` method to `VisibilityGrid` that converts `Vec<bool>` to `Vec<u8>` for serialization.
**When to use:** When internal representation (bool) differs from wire format (u8/number).
**Example:**
```rust
impl VisibilityGrid {
    /// Returns visibility data as a flat Vec<u8> (0=hidden, 1=visible)
    /// for serialization in observation messages.
    pub fn as_u8_vec(&self) -> Vec<u8> {
        self.visible.iter().map(|&v| if v { 1 } else { 0 }).collect()
    }
}
```

### Anti-Patterns to Avoid
- **Removing `#[serde(default)]` from new fields:** Would break backward compatibility immediately. Agents that don't know about vx/vy would fail to deserialize.
- **Using `Option<f32>` for vx/vy:** Unnecessary complexity. All units always have FixedVel (spawned with `FixedVel::zero()`). Use `f32` with `#[serde(default)]` (defaults to 0.0).
- **Cloning the entire VisibilityGrid inside build_observation:** The grid is already cloned once at line 26-27 of observation.rs (for fog filtering). Use the same clone to also extract the flat array.
- **Using PascalCase for new fields:** Violates the cross-language string contract. Observations use lowercase/snake_case. Fields must be `vx`, `vy`, `visibility_grid`.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Fixed-point to float conversion | Manual bit manipulation | `vel.dx.to_num::<f32>()` | I20F12 has built-in conversion; manual math risks precision errors |
| Bool-to-u8 grid conversion | Unsafe pointer cast | `.iter().map(\|&v\| v as u8)` | Safe, clear, and the compiler optimizes it; bool as u8 is guaranteed 0 or 1 |
| Default values for new serde fields | Custom Deserialize impl | `#[serde(default)]` | serde's built-in default mechanism handles missing fields automatically |

**Key insight:** This phase has zero algorithmic complexity. It's pure plumbing -- reading data that already exists in the ECS and adding it to the wire format.

## Common Pitfalls

### Pitfall 1: Bevy ECS Query Tuple Limit
**What goes wrong:** Bevy queries have a maximum tuple size. Adding `&FixedVel` to the existing 6-element query tuple in `build_observation` creates a 7-element tuple, which is within Bevy's limit (max 15), but worth verifying.
**Why it happens:** Bevy generates query trait impls for tuple sizes up to a limit.
**How to avoid:** Count existing query components before adding. Current query has 6 items (Unit, FixedPos, Health, Option<Alive>, Option<MovementTarget>, Option<AttackState>). Adding FixedVel makes 7. This is well within the limit.
**Warning signs:** Compiler error about missing trait implementation for large tuples.

### Pitfall 2: Visibility Grid Size Mismatch
**What goes wrong:** Tests use 64x64 grids (`TeamVisibility::new(64, 64)`) but production uses 96x96. If test assertions hardcode 9216 elements, they'll fail on 64x64 test grids (which have 4096 elements).
**Why it happens:** Test helpers create smaller grids for convenience.
**How to avoid:** In unit tests, assert `visibility_grid.len() == width * height` rather than `== 9216`. Only integration tests with `Simulation::new_with_setup()` should assert 9216.
**Warning signs:** Test failures with "expected 9216 elements, got 4096."

### Pitfall 3: Breaking the Pre-existing Failing Test
**What goes wrong:** `replay::snapshot::tests::test_unit_serialization` is already failing (known issue from STATE.md). Adding vx/vy to UnitSnapshot could affect the replay snapshot format if UnitStateData is also modified.
**Why it happens:** UnitStateData in replay/snapshot.rs is a SEPARATE struct from protocol.rs UnitSnapshot. They serve different purposes.
**How to avoid:** Do NOT modify `UnitStateData` in `replay/snapshot.rs`. The replay format is independent of the observation protocol. PROTO-01/PROTO-02 only affect the live observation wire format, not the replay snapshot format.
**Warning signs:** New test failures in replay module.

### Pitfall 4: Full-View (team=255) Visibility Grid
**What goes wrong:** The spectator/full-view perspective (team=255) uses `team_idx=0` for grid access but should send either a fully-visible grid or an empty grid for the visibility_grid field.
**Why it happens:** Full view means "show everything" -- the visibility grid concept doesn't apply.
**How to avoid:** For `team=255` (full view), send an empty `Vec<u8>` (or all-1s). The spectator viewer should treat missing/empty visibility_grid as "everything visible." Since the spec says "team's current visibility grid" and full view has no team, empty vec is cleanest.
**Warning signs:** Spectator crashing when trying to read a team-0 visibility grid that doesn't match what it expects.

### Pitfall 5: JSON Payload Size Increase
**What goes wrong:** Adding a 9216-element array to every observation message significantly increases payload size.
**Why it happens:** 9216 elements of `[0, 1, 0, 1, ...]` in JSON with commas is roughly 18-20KB of additional data per observation.
**How to avoid:** This is acceptable for a WebSocket protocol at 10Hz (180-200KB/s additional bandwidth). The alternative (bitpacking) would require agents to decode, adding complexity for minimal gain. Accept the tradeoff.
**Warning signs:** Agent timeout increases due to larger message parsing time. Monitor but unlikely to be an issue.

## Code Examples

### Example 1: Extended UnitSnapshot (protocol.rs)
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
    #[serde(default)]
    pub activity: String,
    #[serde(default)]
    pub activity_target: Option<serde_json::Value>,
    #[serde(default)]
    pub vx: f32,  // PROTO-01: velocity x component
    #[serde(default)]
    pub vy: f32,  // PROTO-01: velocity y component
}
```
**Source:** Existing UnitSnapshot in `src/server/protocol.rs` lines 229-241

### Example 2: Extended Observe Variant (protocol.rs)
```rust
ServerMessage::Observe {
    tick: u64,
    units: Vec<UnitSnapshot>,
    resource_nodes: Vec<ResourceNodeSnapshot>,
    building_counts: [u32; 2],
    energy: u32,
    events: Vec<EventSnapshot>,
    minerals: i32,
    gas: i32,
    supply_used: u32,
    supply_cap: u32,
    buildings: Vec<BuildingSnapshot>,
    upgrades: Vec<String>,
    production_queues: Vec<ProductionQueueSnapshot>,
    #[serde(default)]
    can_afford: Vec<String>,
    #[serde(default)]
    visibility_grid: Vec<u8>,  // PROTO-02: 96x96 flat array, 0=hidden, 1=visible
}
```

### Example 3: Reading FixedVel in build_observation (observation.rs)
```rust
// In the unit loop, after computing x, y, hp, etc.:
let vx = vel.dx.to_num::<f32>();
let vy = vel.dy.to_num::<f32>();

units.push(UnitSnapshot {
    unit_id: unit.id,
    unit_type: unit_type_str.to_string(),
    x, y, hp, max_hp,
    alive: is_alive,
    activity, activity_target,
    vx,  // NEW
    vy,  // NEW
});
```

### Example 4: Reading Visibility Grid (observation.rs)
```rust
// Already cloning the grid at line 23-27 for fog filtering.
// After cloning, also extract the flat u8 array:
let visibility_grid = if full_view {
    vec![]  // Full view doesn't need a visibility grid
} else {
    team_grid.as_u8_vec()
};
```

### Example 5: VisibilityGrid Accessor (visibility.rs)
```rust
impl VisibilityGrid {
    /// Returns the visibility data as a flat Vec<u8> (0=hidden, 1=visible)
    /// Row-major order: index = y * width + x
    pub fn as_u8_vec(&self) -> Vec<u8> {
        self.visible.iter().map(|&v| v as u8).collect()
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| N/A | Adding fields with `#[serde(default)]` | Established pattern in codebase | Zero-downtime protocol evolution |

**Deprecated/outdated:**
- Nothing deprecated. This is an additive change using well-established serde patterns.

## Open Questions

1. **Attack target velocity for stationary attackers**
   - What we know: Units that are attacking but not moving have `FixedVel::zero()`. The viewer (Phase 37) wants facing direction for stationary attackers (VIS-02).
   - What's unclear: Should vx/vy reflect the direction toward the attack target for stationary units, or should it stay 0.0 (with the viewer handling facing separately)?
   - Recommendation: Keep vx/vy as actual movement velocity (0.0 when stationary). The viewer can derive attack-facing from the `activity_target` field when `activity == "attacking"`. This keeps the protocol semantics clean (velocity = actual velocity) and avoids coupling protocol fields to viewer rendering logic. Phase 37 (VIS-02) can handle this.

2. **Velocity for dead/respawning units**
   - What we know: Dead units have no FixedVel updates (movement_system filters by `With<Alive>`). They retain whatever velocity they had when they died.
   - What's unclear: Should dead units report vx=0, vy=0?
   - Recommendation: Zero out vx/vy for dead units (`!is_alive` => vx=0, vy=0). This is trivial to implement and prevents stale velocity data from confusing agents or the viewer.

## Sources

### Primary (HIGH confidence)
- **Codebase direct inspection:**
  - `src/server/protocol.rs` - UnitSnapshot struct, ServerMessage::Observe variant, serde attributes
  - `src/server/observation.rs` - build_observation() function, existing query pattern, fog filtering
  - `src/resources/visibility.rs` - VisibilityGrid struct, Vec<bool> internal storage, 96x96 in production
  - `src/math/position.rs` - FixedVel struct, Vel type (I20F12), `.to_num::<f32>()` method
  - `src/systems/movement.rs` - movement_system sets FixedVel each tick
  - `src/components/unit.rs` - spawn_unit creates FixedVel::zero() for all units
  - `src/simulation/setup.rs` - Map is 96x96, TeamVisibility is 96x96
  - `src/cli/dummy_agent.rs` - Uses `..` destructuring on Observe, so new fields won't break it

### Secondary (MEDIUM confidence)
- serde `#[serde(default)]` documentation - well-known, stable feature since serde 1.0
- Rust `bool as u8` conversion - guaranteed by language spec to be 0 or 1

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - No new dependencies, all existing crate usage
- Architecture: HIGH - Direct codebase inspection, clear modification points
- Pitfalls: HIGH - Identified from actual code patterns (test grid sizes, replay separation, full-view handling)

**Research date:** 2026-02-22
**Valid until:** 2026-03-22 (stable -- no external dependencies to change)
