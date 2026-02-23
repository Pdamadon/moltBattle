# Architecture Patterns: v5.0 Game Fidelity Features

**Domain:** RTS game fidelity (unit collision, auto-attack, fog viz, death animations, selection circles)
**Researched:** 2026-02-22
**Confidence:** HIGH (based on direct codebase analysis + domain patterns)

## Current Architecture Summary

The system has two distinct halves:

**Server (Rust/Bevy ECS):** Deterministic 10Hz tick simulation. Systems run in explicit order via `.before()`/`.after()` chains in a single-threaded `Schedule`. State lives in ECS components (`FixedPos`, `Health`, `Alive`, `AttackTarget`, `MovementTarget`, `AttackState`, `FixedVel`) and resources (`GameMap`, `TeamVisibility`, `EventLog`, `SimRng`). The `GameMap` has a flat `walkable: Vec<bool>` grid with A\* pathfinding. `TeamVisibility` holds per-team `VisibilityGrid` with `reveal_circle()`/`hide_circle()`. Events use a 3-tier LOD system (LOD0=fine-grained, LOD1=viewer, LOD2=summary).

**Viewer (React + R3F + Three.js):** Receives `ObserveMessage` snapshots (via WebSocket or ReplayPlayer). `gameStore` (Zustand) holds current state. `InterpolationBuffer` stores last 5 snapshots with 150ms render delay for smooth position interpolation at 60fps. Units render via `InstancedMesh` per unit type, updating positions each frame from interpolated data. VFX events flow through `vfxStore` (push/drain pattern) to `CombatVFX` which emits particles via `wawa-vfx`. `AttackLines` renders flash-lines from attacker to target. `HealthBars` uses `@react-three/drei` `Html` components for DOM-based HP bars.

**Data flow:** Server -> `build_observation()` (fog-filters per team) -> `ObserveMessage` JSON -> WebSocket/Replay -> Viewer stores -> R3F components.

---

## Feature-by-Feature Architecture Analysis

### 1. Unit Collision / Spacing

**Integration point:** `movement_system` in `src/systems/movement.rs`

**Current behavior:** Units move along A\* path waypoints independently. Each unit checks its own path, moves toward next waypoint by `speed` per tick. No awareness of other unit positions. Multiple units can (and do) stack on the same tile.

**What needs to change -- SERVER SIDE:**

A new `collision_system` should run AFTER `movement_system` in the tick schedule. This is a post-movement separation pass, not pathfinding-level collision. The reason: modifying A\* pathfinding itself to account for dynamic unit positions would be extremely expensive (re-pathing every tick for every unit) and would break the deterministic invariant if not carefully ordered. A separation pass is the standard RTS approach (StarCraft 2 uses "nudge" separation).

**New component:**
```rust
#[derive(Component)]
pub struct CollisionRadius {
    pub radius: Pos, // fixed-point, e.g. 0.4 for most units
}
```

**New system: `collision_separation_system`**
- Runs AFTER `movement_system`, BEFORE `combat_system`
- For every pair of alive units within `radius_a + radius_b` distance, apply equal-and-opposite separation vectors
- Use spatial hashing (divide 96x96 map into ~6x6 cells) for O(n) pair detection instead of O(n^2)
- Cap separation displacement at 0.5 per tick to prevent jitter
- Only separate units that are BOTH alive (dead units ignored)
- Units in SiegeMode are immovable anchors (push the other unit only)

**Tick schedule insertion:**
```
fog_system
-> chase_target_system
-> movement_system
-> collision_separation_system  // NEW
-> combat_system
-> ...
```

**Determinism constraint:** Separation must iterate units in deterministic order. Use `Entity::to_bits()` sorting (already used by `chase_target_system`). Spatial hash buckets must be iterated in fixed order.

**Viewer impact:** NONE. The viewer already interpolates positions from snapshots. Separated positions will simply produce better-looking movement with no code changes needed.

**Data flow change:** `UnitSnapshot` already contains `x, y` -- separated positions will just be different values. No protocol change needed.

**Confidence:** HIGH. The existing `movement_system` is a clean insertion point. The spatial hash pattern is well-established for RTS games and the 96x96 map with ~50-100 units is a trivially small problem space. Fixed-point math is already in use.

---

### 2. Auto-Attack (Idle Units Engage Nearby Enemies)

**Integration point:** `chase_target_system` in `src/systems/chase.rs` and `combat_system` in `src/systems/combat.rs`

**Current behavior:** Units only attack targets explicitly assigned via `AttackTarget` component (from agent commands). Idle units with no `AttackTarget` do nothing, even if enemies are adjacent.

**What needs to change -- SERVER SIDE:**

A new `auto_attack_system` runs BEFORE `chase_target_system`. It scans alive units that have NO `AttackTarget` component and finds the nearest visible enemy within attack range (using `TeamVisibility`). If found, it inserts an `AttackTarget::Unit { target_entity, target_unit_id }` component.

**System design:**
```rust
pub fn auto_attack_system(
    mut commands: Commands,
    idle_units: Query<(Entity, &Unit, &FixedPos, &AttackState), (With<Alive>, Without<AttackTarget>)>,
    potential_targets: Query<(Entity, &Unit, &FixedPos), With<Alive>>,
    visibility: Res<TeamVisibility>,
) {
    // For each idle unit:
    //   1. Skip workers (workers don't auto-attack)
    //   2. Find nearest visible enemy within vision_radius (NOT attack_range -- vision triggers pursuit)
    //   3. Insert AttackTarget::Unit
    //   4. chase_target_system will then handle pathfinding to target
}
```

**Tick schedule insertion:**
```
fog_system
-> auto_attack_system            // NEW -- assign targets to idle units
-> chase_target_system           // existing -- pathfinds to assigned targets
-> movement_system
-> collision_separation_system
-> combat_system
-> ...
```

**Key design decisions:**
- **Detection range = vision_radius, not attack_range.** Units should begin pursuing enemies they can see, not wait until enemies are in attack range. This matches SC2/WC3 behavior ("aggro range" = sight range).
- **Workers skip auto-attack.** Workers should never auto-engage; they have economic tasks.
- **Priority: nearest enemy.** Simple distance-based targeting. No threat/priority logic (that would be "coded automation" which is out of scope per PROJECT.md).
- **Re-acquire every N ticks, not every tick.** Check idle units every 5 ticks (0.5s) to avoid excessive entity scanning. Use `TickCounter.current % 5 == 0` guard.
- **Respect existing AttackTarget.** Only act on units WITHOUT `AttackTarget`. If an agent explicitly commands a unit, that command takes priority.

**New event:** `GameEvent::AutoAttackEngaged { unit_id, target_id }` (LOD0) for debugging/replay. Optional.

**Determinism constraint:** Sort idle units by entity bits before processing. First-found target for each unit is deterministic if potential targets are iterated in entity order.

**Viewer impact:** NONE. The viewer already shows attack lines and combat VFX when units attack. Auto-attack just means more units will have `AttackTarget` -- existing visualization handles it.

**Agent impact:** MEDIUM. Agents currently control all targeting. Auto-attack means idle units will engage without commands. This is a gameplay change that benefits all agents equally. The observation already shows unit activity as "attacking"/"moving" -- auto-engaged units will show these states.

**Confidence:** HIGH. The `AttackTarget` / `chase_target_system` / `combat_system` pipeline is clean. Auto-attack is just "insert AttackTarget on idle units" -- the rest of the pipeline handles it.

---

### 3. Fog of War Visualization (3D Viewer)

**Integration point:** `Terrain.tsx` (shader), `gameStore.ts` (state), `ObserveMessage` (data)

**Current behavior:** Fog of war is enforced SERVER-SIDE. The `build_observation()` function in `observation.rs` filters units/buildings by `TeamVisibility` before sending `ObserveMessage`. The viewer receives only fog-visible entities. However, the 3D terrain itself shows no fog overlay -- the full map is always visible. The `FogOfWar.tsx` component is just a toggle button that switches perspective (full/team_0/team_1) by reconnecting the WebSocket. There is no visual darkening of unseen terrain.

**What needs to change -- VIEWER SIDE ONLY:**

This is a purely client-side feature. The server already fog-filters entities. We need to darken the terrain in areas the selected team cannot see.

**Approach: Visibility texture + terrain shader overlay**

1. **Expand `ObserveMessage`** to include a `visibility_grid: number[]` field (or a compact bitfield). The server's `build_observation()` already has access to `TeamVisibility.grids[team]`. Serialize the grid's `visible: Vec<bool>` as a flat `Vec<u8>` (0 or 1 per cell). For a 96x96 map this is 9,216 bytes -- trivially small.

2. **Alternative: compute visibility client-side.** Since the viewer knows all visible unit positions and their vision radii, it could reconstruct the visibility grid locally. This avoids protocol changes but requires unit vision radius data in the snapshot. The server approach is more accurate (matches server fog exactly) and simpler.

**Recommended: Server-side visibility grid in observation.**

3. **New viewer component: `FogOverlay.tsx`** (or extend `Terrain.tsx`)
   - Receives visibility data from `gameStore`
   - Creates a `THREE.DataTexture` (96x96, LuminanceFormat or RedFormat) from the visibility grid
   - Updates texture each tick when new observation arrives
   - Applies texture as a darkening factor in the terrain shader

4. **Terrain shader modification:**
   - Add uniform `sampler2D uFogTexture` to the existing CSM fragment shader in `Terrain.tsx`
   - Sample fog texture using world-position UVs: `float fogVal = texture2D(uFogTexture, vWorldPos / 96.0).r;`
   - Apply: darken unseen areas to ~20% brightness, add slight blue tint
   - Smooth transitions using bilinear texture filtering (set `THREE.LinearFilter` on DataTexture)

5. **Unit/building hiding:** Already handled by server-side fog filtering. Entities not in fog are simply absent from `ObserveMessage.units`.

**Protocol change:**
```typescript
// In ObserveMessage:
visibility_grid?: number[]; // 96*96 flat array, 0=hidden, 1=visible
```

**Server change (observation.rs):**
```rust
// In build_observation():
let visibility_data: Vec<u8> = if full_view {
    vec![1u8; 96 * 96] // All visible
} else {
    team_grid.to_flat_u8() // New method on VisibilityGrid
};
```

**Replay impact:** Replay snapshots currently show full view (team=255). For per-team fog in replays, the replay export would need to include both team grids. This is a nice-to-have, not required for v5.0. Initial implementation can show fog only in live mode.

**Confidence:** HIGH for the shader approach. The existing `Terrain.tsx` already uses a custom fragment shader with `CustomShaderMaterial` (CSM). Adding a fog texture uniform is a well-understood extension. The Medium article by Alex Goldring describes exactly this pattern for Three.js.

---

### 4. Selection Circles / Base Rings

**Integration point:** `Units.tsx` (viewer), `Battlefield.tsx` (scene graph)

**Current behavior:** Units are rendered as `InstancedMesh` groups per unit type. No visual indicator of unit ownership beyond team color on the mesh itself.

**What needs to change -- VIEWER SIDE ONLY:**

**New component: `SelectionCircles.tsx`**
- Renders a flat, team-colored ring on the ground beneath each alive unit
- Uses `InstancedMesh` with a `RingGeometry` (or `CircleGeometry` with center cut out)
- One instanced mesh per team (blue rings, red rings)
- Updates positions each frame from `interpolationBuffer.getInterpolatedPositions()` (same pattern as `Units.tsx`)
- Material: `MeshBasicMaterial` with `transparent: true`, `opacity: 0.4`, `side: DoubleSide`, `depthWrite: false`
- Position Y offset: 0.02 (just above ground to avoid z-fighting)

**Sizing by unit type:**
```typescript
const CIRCLE_RADII: Record<string, number> = {
  worker: 0.3,
  marine: 0.35,
  marauder: 0.45,
  tank: 0.55,
  firebat: 0.4,
  scout: 0.3,
  disruptor: 0.5,
  sniper: 0.35,
};
```

**Data needed:** Unit type, team, position, alive status -- all already in `UnitSnapshot` and `interpolationBuffer`.

**Server impact:** NONE. Purely viewer-side.

**Scene graph insertion:**
```tsx
// In Battlefield.tsx:
<Terrain />
<SelectionCircles />  // NEW -- render before units so rings are below
<Units />
...
```

**Confidence:** HIGH. This is a standard instanced rendering pattern already used by `Units.tsx`. No new data or systems needed.

---

### 5. Death Animations / Destruction Effects

**Integration point:** `CombatVFX.tsx`, `vfxStore.ts`, `gameStore.ts` (death detection), `DeathEffects.tsx`

**Current behavior:** Death is already detected in `gameStore.ts::updateFromObservation()` via alive-state diff. `CombatVFXEvent` of type `unit_died` is pushed to `vfxStore`. `CombatVFX.tsx` drains events and emits 8 particles per death via `wawa-vfx`. Building destruction has 15-particle debris. Screen shake on mass casualties and building destruction.

**What to enhance:**

**a) Death fade-out:** Currently dead units turn gray but remain visible (they stay in the `UnitSnapshot` data). Add a fade-out animation:
- In `Units.tsx`, track "recently died" units with a timer
- Over 1-2 seconds, scale the dead unit mesh down to 0 and fade alpha
- Requires changing `MeshStandardMaterial` to support per-instance alpha, OR use a separate instanced mesh for dying units with a transparent material
- Simpler approach: just scale dead units to 0 over ~20 frames in `useFrame`. The gray color already signals death; the scale-down makes them disappear.

**b) Enhanced death burst:** Increase particle count for larger units (Tank death = 15 particles, Marine = 8). Team-colored particles already exist. Add a brief flash of light at death position using a `PointLight` that decays over 0.2s.

**c) Building destruction improvements:** The existing 15-particle debris is good. Add a smoke column effect (persistent particle emitter for ~3 seconds at destruction site).

**Server impact:** NONE for death animations. The server already emits `UnitDied` events and keeps dead units in snapshots briefly.

**One consideration:** Dead units are currently included in observations (`alive: false`). For the fade-out to work, dead units must persist in the observation for at least ~1-2 seconds (10-20 ticks). Verify the server keeps dead entities for sufficient ticks before despawning. Check `death_system`:

Looking at the existing `death_system` in `combat.rs` (imported as `death_system`), and the unit snapshot includes `alive: false` -- dead units stay in the ECS world. The viewer already handles the alive-state transition. The enhancement is purely visual timing on the viewer side.

**Confidence:** HIGH. Existing VFX pipeline handles death events. Enhancements are incremental.

---

### 6. Unit Facing Direction

**Integration point:** `movement_system` (server), `Units.tsx` (viewer)

**Current behavior:** Server computes `FixedVel` (dx, dy) each tick in `movement_system`. `combat_system` already derives facing from velocity for cone-attack calculations (see `derive_facing()`). However, velocity is NOT included in `ObserveMessage` or `UnitSnapshot`. The viewer has no facing data.

**What needs to change:**

**Option A: Add velocity to UnitSnapshot (recommended)**
```rust
// In UnitSnapshot:
pub vx: f32, // or i16 for compactness
pub vy: f32,
```
```typescript
// In UnitSnapshot:
vx?: number;
vy?: number;
```

The viewer can then:
1. Compute facing angle: `Math.atan2(vy, vx)`
2. Apply Y-axis rotation to each unit's instance matrix in `Units.tsx`
3. When velocity is zero, maintain last facing direction (store per-unit last angle)

**Option B: Derive facing from position deltas in viewer**
Use interpolation buffer's previous and current positions to compute direction. Less accurate (quantized to snapshot rate) but zero protocol change.

**Recommended: Option A.** The server already has precise velocity. Adding two floats per unit to the snapshot is negligible bandwidth.

**Instance matrix update in Units.tsx:**
```typescript
// Current:
tempMatrix.setPosition(pos.x, 0.25, pos.y);
tempMatrix.multiply(tempScale);

// New:
const angle = pos.vx !== 0 || pos.vy !== 0
  ? Math.atan2(pos.vy, pos.vx)
  : lastFacing.get(key) ?? 0;
lastFacing.set(key, angle);
tempMatrix.makeRotationY(-angle);
tempMatrix.setPosition(pos.x, 0.25, pos.y);
tempMatrix.premultiply(tempScale);
```

**Confidence:** HIGH. `FixedVel` is already computed. Adding it to the snapshot is trivial.

---

### 7. Movement Smoothing

**Integration point:** `Interpolator.ts` (viewer)

**Current behavior:** `InterpolationBuffer` already provides linear interpolation between snapshots with 150ms render delay. This already produces smooth movement at 60fps from 10Hz data.

**What could be enhanced:**
- **Cubic interpolation** instead of linear: Smoother acceleration/deceleration at path waypoints. Requires storing 3-4 snapshots instead of 2 for the interpolation window.
- **Velocity-based interpolation:** If velocity is added to snapshots (feature 6), use it for Hermite/cubic interpolation instead of pure positional lerp. This produces natural curves instead of straight-line segments.

**This is low priority.** The current linear interpolation is already good. Cubic would be a polish item.

**Confidence:** MEDIUM. The interpolation buffer is well-structured for enhancement, but cubic interpolation with velocity requires more testing to avoid overshooting.

---

## Component Map: New vs Modified

### New Server Components
| Component/System | File | Purpose |
|---|---|---|
| `CollisionRadius` | `src/components/unit.rs` | Per-unit collision size |
| `collision_separation_system` | `src/systems/collision.rs` (NEW) | Post-movement unit separation |
| `auto_attack_system` | `src/systems/auto_attack.rs` (NEW) | Idle unit enemy detection |
| `VisibilityGrid::to_flat_u8()` | `src/resources/visibility.rs` | Serialize fog grid for viewer |

### Modified Server Files
| File | Change |
|---|---|
| `src/simulation/tick.rs` | Add `collision_separation_system` and `auto_attack_system` to schedule |
| `src/server/protocol.rs` | Add `visibility_grid` to `Observe`, add `vx`/`vy` to `UnitSnapshot` |
| `src/server/observation.rs` | Include visibility grid and velocity in observation building |
| `src/replay/snapshot.rs` | Include velocity in snapshot serialization |

### New Viewer Components
| Component | File | Purpose |
|---|---|---|
| `SelectionCircles` | `viewer/src/components/SelectionCircles.tsx` (NEW) | Team-colored ground rings |
| `FogOverlay` | `viewer/src/components/FogOverlay.tsx` (NEW) OR extend `Terrain.tsx` | Fog darkening shader |

### Modified Viewer Files
| File | Change |
|---|---|
| `viewer/src/types/protocol.ts` | Add `visibility_grid`, `vx`, `vy` to types |
| `viewer/src/components/Battlefield.tsx` | Add `SelectionCircles` and `FogOverlay` to scene |
| `viewer/src/components/Units.tsx` | Apply rotation from velocity for unit facing |
| `viewer/src/components/CombatVFX.tsx` | Enhanced death particles (scale by unit type) |
| `viewer/src/systems/Interpolator.ts` | Store velocity data alongside positions |
| `viewer/src/store/gameStore.ts` | Store `visibility_grid` from observation |
| `viewer/src/components/Terrain.tsx` | Add fog texture uniform to shader |

---

## Data Flow Changes

### Current Data Flow
```
Server ECS World
  -> build_observation(world, team, tick)
  -> ServerMessage::Observe { units, buildings, events, ... }
  -> WebSocket JSON
  -> Viewer gameStore.updateFromObservation()
  -> InterpolationBuffer.addSnapshot()
  -> useFrame() reads interpolated positions
  -> InstancedMesh updates
```

### New Data Flow (additions marked with +)
```
Server ECS World
  -> build_observation(world, team, tick)
  -> ServerMessage::Observe {
       units (+ vx, vy per unit),      // unit facing
       visibility_grid: Vec<u8>,        // fog viz
       ...existing fields...
     }
  -> WebSocket JSON
  -> Viewer gameStore.updateFromObservation()
       + stores visibility_grid
  -> InterpolationBuffer.addSnapshot()
       + stores velocity per unit
  -> useFrame() reads interpolated positions + velocity
  -> InstancedMesh updates (+ rotation from velocity)
  -> SelectionCircles reads same positions
  -> FogOverlay reads visibility_grid, updates DataTexture
  -> Terrain shader samples fog texture
```

### Collision has NO data flow change
Collision separation happens server-side within the tick. The viewer sees the result as different (non-stacked) positions -- no protocol change.

### Auto-attack has NO data flow change
Auto-attack inserts `AttackTarget` components server-side. The observation already reports unit activity and attack events. No protocol change.

---

## Suggested Build Order

Based on dependency analysis and risk:

### Phase 1: Server-Side Simulation Features
**Build:** `collision_separation_system`, `auto_attack_system`

Rationale: These are the only features that modify the simulation. They must be built first because:
1. They change game behavior (affects balance testing)
2. They require determinism verification (unit tests)
3. All other features are viewer-only and can be developed independently

**Order within phase:**
1. `auto_attack_system` first (simpler, fewer interactions)
2. `collision_separation_system` second (spatial hashing, more complex)
3. Both added to tick schedule, tests pass

**Dependencies:** None -- these build on existing components.

### Phase 2: Protocol Extensions
**Build:** Add `vx`/`vy` to `UnitSnapshot`, add `visibility_grid` to `Observe`

Rationale: Multiple viewer features depend on this data. Ship the protocol changes together so viewer work is unblocked.

**Dependencies:** Phase 1 (collision changes positions, velocity is meaningful).

### Phase 3: Viewer Visual Features (parallelizable)
These have no dependencies on each other and could be built in any order:

**3a: Selection Circles** -- simplest, highest visual impact, viewer-only
**3b: Unit Facing** -- uses velocity from Phase 2
**3c: Fog of War Overlay** -- uses visibility_grid from Phase 2, shader work
**3d: Death Animation Enhancement** -- extends existing VFX pipeline

**Dependencies:** Phase 2 (protocol data for facing and fog).

### Phase 4: Polish
**Build:** Movement smoothing (cubic interpolation), fog in replays, any remaining polish

**Dependencies:** Phase 3 complete.

---

## Anti-Patterns to Avoid

### Anti-Pattern 1: Collision via Pathfinding
**What:** Making the A\* pathfinder treat unit positions as dynamic obstacles.
**Why bad:** Re-pathing every unit every tick is O(n * map_size * log(map_size)). With 100 units on a 96x96 map, this would dominate tick time. Also causes oscillation (unit A avoids B, B avoids A, both re-path, infinite loop).
**Instead:** Post-movement separation pass. Separation is O(n) with spatial hashing and produces stable, visually pleasing results.

### Anti-Pattern 2: Client-Side Fog Reconstruction Without Server Data
**What:** Having the viewer reconstruct fog of war by computing visibility circles from unit positions and vision radii.
**Why bad:** The viewer doesn't know about smoke clouds, scan buffs, building vision, construction vision reduction, or cloaked units. The reconstruction would diverge from server truth.
**Instead:** Send the authoritative visibility grid from the server.

### Anti-Pattern 3: Per-Unit Mesh for Selection Circles
**What:** Creating a separate `THREE.Mesh` for each unit's selection circle.
**Why bad:** 100 units = 100 draw calls. GPU performance scales with draw calls, not vertices.
**Instead:** `InstancedMesh` with one draw call per team (2 total). Same pattern as `Units.tsx`.

### Anti-Pattern 4: Auto-Attack Checking Every Tick
**What:** Running the nearest-enemy scan for all idle units every tick.
**Why bad:** With 50 idle units and 50 enemies, that is 2500 distance comparisons per tick. At 10Hz, acceptable but wasteful.
**Instead:** Check every 5 ticks (0.5s delay before engaging), which is also more realistic reaction time. Use spatial hashing from collision system if available.

### Anti-Pattern 5: Fog Texture at Full Resolution
**What:** Creating a visibility texture at world resolution (96x96) and applying without filtering.
**Why bad:** 96x96 means each fog cell is exactly 1 world unit. The boundary between visible and hidden is a hard pixel edge, which looks terrible.
**Instead:** Use `THREE.LinearFilter` on the `DataTexture` for free bilinear interpolation, producing smooth fog edges. Optionally blur the grid before uploading.

---

## Scalability Considerations

| Concern | Current (50 units) | At 200 units | Mitigation |
|---|---|---|---|
| Collision pairs | ~100 checks/tick | ~1,600 checks/tick | Spatial hash keeps it O(n) |
| Auto-attack scan | ~250 comparisons/5 ticks | ~4,000 comparisons/5 ticks | Spatial hash from collision, or skip if acceptable |
| Visibility grid | 9,216 bytes/tick | Same (map size, not unit count) | Trivial |
| Instance count (viewer) | 50 instances | 200 instances | InstancedMesh handles thousands |
| Fog texture updates | 1 texture upload/tick | Same | 96x96 texture is trivial for GPU |

The 96x96 map and ~100 unit count mean all proposed features are well within performance budget. No optimization concerns.

---

## Sources

- Direct codebase analysis (all files referenced above)
- [RTS Unit Group Movement: Deterrence - Gamedeveloper.com](https://www.gamedeveloper.com/game-platforms/rts-unit-group-movement-deterrence---video-devlog-5) -- collision/separation patterns
- [Group Pathfinding and Movement in RTS Style Games](https://www.gamedeveloper.com/programming/group-pathfinding-movement-in-rts-style-games) -- separation vs pathfinding-level collision
- [Fog of War in Three.js - Alex Goldring](https://medium.com/@travnick/fog-of-war-282c8335a355) -- DataTexture approach for Three.js fog
- [3D Fog of War in Unity](https://lorenzomorini.dev/blog/2/post.html) -- shader-based fog overlay pattern
- [Implementing Dynamic Fog of War in Unity for RTS Games 2025](https://successknocks.com/implementing-dynamic-fog-of-war-in-unity-for-rts/) -- render texture approach
- [GameDev.net: RTS Unit Aggro Range](https://www.gamedev.net/forums/topic/673951-rts-unit-34agro34-range-auto-attack-help/5267057/) -- auto-attack range patterns
