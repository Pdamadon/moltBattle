# Technology Stack: v5.0 Game Fidelity Features

**Project:** MoltBots Battleground
**Researched:** 2026-02-22
**Overall confidence:** HIGH

## Executive Summary

The v5.0 game fidelity features (unit collision, auto-attack, selection circles, fog visualization, death animations, movement smoothing/facing) require **zero new dependencies**. Every feature can be built with the existing stack. This is the strongest possible position: no version risk, no bundle size increase, no new API surfaces to learn.

The existing stack is well-chosen and current. Three.js 0.171.0, R3F 9.5.0, drei 10.7.7, and wawa-vfx 1.2.10 provide all the primitives needed. On the Rust side, Bevy ECS 0.18.0 with fixed-point math and the existing spatial structures are sufficient for collision separation and auto-attack targeting.

---

## Current Installed Stack (Verified via package.json + Cargo.toml)

### Server (Rust)

| Dependency | Installed Version | Purpose |
|------------|-------------------|---------|
| bevy_ecs | 0.18.0 | ECS framework (components, systems, resources, scheduling) |
| fixed | 1.30.0 | Fixed-point arithmetic (FixedPos, FixedVel, Hp, Dmg) |
| pathfinding | 4.14.0 | A* pathfinding on GameMap grid |
| rand / rand_chacha | 0.8 / 0.3 | Deterministic RNG |
| indexmap | 2.13.0 | Deterministic ordered collections |
| serde / serde_json | 1.0 | Protocol serialization |
| postcard + zstd | 1 / 0.13 | Binary replay format |
| axum | 0.8.8 | HTTP + WebSocket server |
| tokio | 1.49.0 | Async runtime |
| sqlx (sqlite) | 0.8 | Match history database |

### Viewer (TypeScript)

| Dependency | Installed Version | Purpose |
|------------|-------------------|---------|
| three | 0.171.0 | 3D rendering engine |
| @react-three/fiber | 9.5.0 | React renderer for Three.js |
| @react-three/drei | 10.7.7 | R3F helpers (OrbitControls, SoftShadows, Html, CameraShake) |
| @react-three/postprocessing | 3.0.4 | Bloom, SSAO, ToneMapping |
| three-custom-shader-material | 6.4.0 | Extend MeshStandardMaterial with custom GLSL |
| wawa-vfx | 1.2.10 | GPU particle system (death bursts, destruction debris) |
| zustand | 5.0.11 | State management (gameStore, vfxStore, viewerStore) |
| react | 19.2.4 | UI framework |
| vite | 6.4.1 | Build tool |

---

## Stack Additions Required: NONE

Every v5.0 feature is buildable with existing dependencies. Here is the per-feature analysis:

### Feature 1: Unit Collision / Spacing (Server)

**Existing stack used:** `bevy_ecs 0.18.0`, `fixed 1.30.0`

**Why no new dependencies:**
- Collision separation is a simple O(n) spatial hash + pairwise nudge. The 96x96 map with at most ~200 units does not need a physics engine, quadtree crate, or spatial query library.
- A flat `Vec<Vec<Entity>>` spatial hash (16x16 grid of buckets over the 96x96 map = 6x6 tile cells per bucket) is ~20 lines of Rust. At 200 units, the naive N^2 approach within each bucket (max ~12 units per bucket in the worst case) is well under 1ms per tick.
- Fixed-point math for separation vectors uses the existing `Pos`/`Vel` types from `fixed 1.30.0`.
- No floating-point needed. No external spatial library needed.

**Rejected alternatives:**
| Library | Why NOT |
|---------|---------|
| `bevy_spatial` | Designed for Bevy App, not headless ECS. Adds KD-tree complexity for a problem that needs ~200 entity pairwise checks. |
| `avian2d` / `rapier` | Full physics engines. Massive overkill for nudge-separation. Would fight the deterministic fixed-point math system. |
| `bevy_quadtree` | External crate dependency for a data structure that is trivially implemented inline. Not worth the transitive dependency risk. |

**What to build in-house:**
- `SpatialGrid` resource: flat `Vec<Vec<Entity>>` bucketed by `(pos.x / CELL_SIZE, pos.y / CELL_SIZE)`. Rebuilt from scratch each tick (no incremental update needed at 200 entities).
- `collision_separation_system`: iterate bucket pairs, compute overlap, apply half-separation to each unit. Clamp displacement. ~80 lines of code.

**Confidence:** HIGH -- this is textbook game dev with no library needed.

---

### Feature 2: Auto-Attack (Server)

**Existing stack used:** `bevy_ecs 0.18.0`, `fixed 1.30.0`, existing `TeamVisibility`

**Why no new dependencies:**
- Auto-attack is a targeting query: "for each idle alive unit, find the nearest visible enemy in attack range." This reuses the same spatial hash from Feature 1.
- The combat system already has `AttackTarget`, `AttackState`, `is_in_cone()`, and `derive_facing()`. Auto-attack just needs to assign an `AttackTarget` when one is not present and the unit is idle.
- Visibility check uses the existing `TeamVisibility.grids[team].is_unit_visible(pos)`.

**What to build in-house:**
- `auto_attack_system`: runs AFTER `collision_separation_system`, BEFORE `combat_system`. For each alive unit without `AttackTarget` and without active `MovementTarget`, query the spatial grid for enemies within `attack_range`, pick the nearest, insert `AttackTarget`. ~60 lines.
- Reuses the `SpatialGrid` resource from Feature 1 (already rebuilt this tick).

**Confidence:** HIGH -- extends existing patterns (combat.rs already does range checks and targeting).

---

### Feature 3: Unit Facing / Rotation (Viewer)

**Existing stack used:** `three 0.171.0` (InstancedMesh, Matrix4, Quaternion), `@react-three/fiber 9.5.0`

**Why no new dependencies:**
- Per-instance rotation on InstancedMesh is done via `Matrix4.compose(position, quaternion, scale)` or the existing `Object3D` dummy pattern. This is core Three.js functionality, stable since r125+.
- The current `Units.tsx` already uses `tempMatrix.setPosition()` and `tempScale.makeScale()` in `useFrame()`. Adding rotation means:
  1. Compute facing angle: `Math.atan2(currY - prevY, currX - prevX)` from interpolated positions.
  2. Compose the matrix: `tempMatrix.compose(position, quaternion.setFromAxisAngle(Y_AXIS, angle), scale)`.
- The `InterpolationBuffer` already provides both previous and current positions (it interpolates between two snapshots). The facing direction falls naturally out of the interpolation delta.
- For stationary attacking units, derive facing from `unit_under_attack` event positions (attacker faces target).

**Key API used (Three.js 0.171.0, verified stable):**
```typescript
const tempQuat = new THREE.Quaternion();
const Y_AXIS = new THREE.Vector3(0, 1, 0);

// Per instance in useFrame:
const angle = Math.atan2(dz, dx);
tempQuat.setFromAxisAngle(Y_AXIS, -angle);
tempMatrix.compose(tempPosition, tempQuat, tempScaleVec);
meshRef.current.setMatrixAt(i, tempMatrix);
```

**Confidence:** HIGH -- standard InstancedMesh pattern, no API changes in recent Three.js releases.

---

### Feature 4: Selection Circles / Base Rings (Viewer)

**Existing stack used:** `three 0.171.0` (InstancedMesh, RingGeometry/CircleGeometry, MeshBasicMaterial), `@react-three/fiber 9.5.0`

**Why no new dependencies:**
- Selection circles are a second InstancedMesh layer using `THREE.RingGeometry(innerRadius, outerRadius, segments)` positioned at each unit's interpolated `(x, 0.01, y)`.
- Team color via `setColorAt()` on the instanced mesh (same pattern as `Units.tsx`).
- The circles are flat geometry on the ground plane -- no shader needed. `MeshBasicMaterial` with alpha for slight transparency.
- For building base rings, static meshes placed at building positions (same data already in `gameStore.buildings`).

**Rejected alternatives:**
| Approach | Why NOT |
|----------|---------|
| drei `<Decal>` | Decals project onto parent mesh surfaces. Selection circles are ground-plane geometry, not surface projections. Decal is the wrong abstraction. |
| drei `<Ring>` | drei's Ring is a single mesh, not instanced. For 100+ units, individual R3F components would kill performance. InstancedMesh is the correct pattern. |
| Custom shader material | Overkill for flat colored rings. `MeshBasicMaterial` at y=0.01 is simpler, cheaper, and sufficient. |

**What to build:**
- `SelectionCircles.tsx`: new component. One `InstancedMesh` per team (or per size category). `RingGeometry(0.3, 0.4, 32)` for standard units, larger for tanks/marauders. Update positions in `useFrame()` from interpolation buffer, same as Units.tsx pattern.
- Optionally add a subtle pulse animation (scale oscillation over time) for visual appeal -- pure Three.js math, no library needed.

**Confidence:** HIGH -- trivial Three.js geometry + instancing.

---

### Feature 5: Fog of War Visualization (Viewer)

**Existing stack used:** `three 0.171.0` (DataTexture, ShaderMaterial or CustomShaderMaterial), `three-custom-shader-material 6.4.0`, `@react-three/fiber 9.5.0`

**Why no new dependencies:**
- Fog of war visualization is a shader overlay on the terrain. Two proven approaches exist with the current stack:

**Approach A (Recommended): DataTexture + CustomShaderMaterial on Terrain**
- Generate a 96x96 `THREE.DataTexture` (one byte per cell: 0=unexplored dark, 128=explored-but-not-visible dimmed, 255=visible) updated each frame from unit positions + vision radii.
- The Terrain already uses `three-custom-shader-material` (CSM) for noise and resource tints. Add a fog uniform (`uniform sampler2D uFogMap`) to the existing terrain fragment shader. Sample the fog texture and multiply `csm_DiffuseColor.rgb` by the fog value.
- Blur the DataTexture (bilinear sampling in GLSL, or pre-blur with a simple 3x3 box filter on the CPU) to soften edges.
- This is exactly the Civilization VI fog of war pattern (visibility mask sampled in tile shader) adapted for Three.js.

**Approach B (Alternative): Overlay Plane**
- Separate `PlaneGeometry` above terrain with a `ShaderMaterial` that reads the same fog DataTexture and renders as a dark semi-transparent layer with cutouts.
- More modular (doesn't modify terrain shader) but adds a draw call and potential z-fighting.

**Why Approach A is recommended:**
- Terrain.tsx already has CustomShaderMaterial with custom fragment shader. Adding one more `uniform sampler2D` and a multiply is minimal code.
- No additional geometry, no z-fighting, no extra draw call.
- The CSM library (already installed at v6.4.0) is designed for exactly this: extending standard materials with additional uniforms and GLSL.

**Vision radius data:**
- Currently vision_radius is server-only (`UnitStats.vision_radius: u32`). Two options:
  1. Hardcode per-unit-type vision radii in viewer (matching server values). Simple, no protocol change.
  2. Add `vision_radius` to `UnitSnapshot` wire format. Cleaner but requires server change.
- Recommend option 1 for this milestone (hardcoded client-side), with option 2 as a follow-up cleanup.

**"Explored" tracking:**
- The viewer needs to track which cells have EVER been visible (explored vs. unexplored).
- A persistent `Uint8Array(96 * 96)` in a Zustand store (or viewerStore), OR'd with current visibility each tick.
- When perspective changes, reset the explored grid.

**Confidence:** HIGH for the shader technique, MEDIUM for the full explored-state tracking (needs careful lifecycle management across perspective changes and match resets).

---

### Feature 6: Death Animations & Destruction Effects (Viewer)

**Existing stack used:** `wawa-vfx 1.2.10`, existing `CombatVFX.tsx` + `DeathEffects.tsx` + `DestructionEffects.tsx`

**Why no new dependencies:**
- Death effects already exist (8-particle burst via `vfxStore.emit('deathBurst', ...)`). The improvement is to make dead units linger and fade rather than vanishing instantly.
- The current flow: `gameStore.updateFromObservation()` detects `prev.alive && !unit.alive`, pushes `unit_died` VFX event, and the unit's instanced mesh slot immediately turns gray. Next observation, the dead unit is gone from the snapshot.
- **Enhancement approach:** When a unit dies, store its last known position + facing + unit type in a `deadUnits` array (in vfxStore or a new store). In a new `DeadUnitCorpses.tsx`, render these as static instanced meshes with a fade-out over ~2 seconds (reducing opacity via material or scale).
- For building destruction: more particles (already configured at 15 per event), camera shake (already implemented). Enhancement: add lingering rubble meshes at building position for ~5 seconds.
- All achievable with existing wawa-vfx for particles + vanilla Three.js for lingering corpse meshes.

**wawa-vfx capabilities confirmed (v1.2.10):**
- `VFXParticles` with configurable gravity, fadeAlpha, fadeSize, intensity, renderMode (Billboard, StretchBillboard)
- `vfxStore.emit()` for imperative particle emission
- AdditiveBlending for glow effects above Bloom threshold
- 42 easing options for particle lifetime transitions
- These are sufficient for enhanced death bursts (more particles, longer lifetime, trail effects via StretchBillboard mode).

**Confidence:** HIGH -- extends existing patterns with no new dependencies.

---

### Feature 7: Movement Smoothing (Viewer)

**Existing stack used:** `InterpolationBuffer` (custom, in `viewer/src/systems/Interpolator.ts`)

**Why no new dependencies:**
- Movement smoothing already works. The `InterpolationBuffer` does linear interpolation between snapshots with a 150ms render delay, producing smooth 60fps movement from 10Hz server ticks.
- Current issue: position interpolation is linear (straight lines between snapshots). Units that follow curved A* paths may appear to cut corners.
- **Enhancement:** Apply cubic Hermite interpolation (Catmull-Rom spline) instead of linear lerp. This uses position + velocity from adjacent snapshots to produce smooth curves.
- Catmull-Rom interpolation is ~6 lines of math. The InterpolationBuffer already stores positions for the past 5 snapshots.
- If velocity data is needed for better curves, the velocity can be derived from position deltas between snapshots (no server change required).

**Confidence:** HIGH -- pure math enhancement to existing code.

---

## Stack: What NOT to Add (and Why)

These were considered and explicitly rejected:

| Library / Tool | Category | Why NOT |
|----------------|----------|---------|
| `rapier` / `avian2d` | Physics engine | Massive overkill for nudge separation. Would fight deterministic fixed-point math. 200 units do not need a physics broadphase. |
| `bevy_spatial` | Spatial indexing | Designed for Bevy App (with automatic tracking), not headless ECS. A 20-line spatial hash is simpler and deterministic. |
| `cannon-es` / `@dimforge/rapier3d-compat` | Client physics | Unit positions come from server. Client has no physics authority. Adding client-side physics would desync from server truth. |
| `@react-three/xr` | Immersive rendering | Not relevant to spectator viewer. |
| `postprocessing` (custom effects) | Fog of war | The existing `@react-three/postprocessing` could theoretically do screen-space fog, but modifying the terrain shader is cleaner, cheaper, and doesn't require post-processing pipeline changes. |
| `leva` / `dat.gui` | Debug controls | Useful for development but not a dependency to add to production. Use browser devtools + Zustand devtools instead. |
| `@react-three/rapier` | React physics | Same as cannon-es argument. Client physics is the wrong abstraction when server is authoritative. |
| Additional animation libraries (`react-spring`, `framer-motion-3d`) | Tweening | All animations needed (fade-out, pulse, scale) are trivial `useFrame()` math. Adding a tweening library for `t += dt; opacity = 1 - t/duration` is unjustifiable. |

---

## Server-Side: No New Crate Dependencies

The Cargo.toml stays unchanged. Here is what each new server system uses from existing crates:

| New System | Existing Dependency Used | How |
|------------|--------------------------|-----|
| `collision_separation_system` | `bevy_ecs` (Query, Component, Resource), `fixed` (FixedPos arithmetic) | New system + SpatialGrid resource, standard ECS patterns |
| `auto_attack_system` | `bevy_ecs` (Query, Commands, With/Without filters), `fixed` (distance calculations) | New system, reuses SpatialGrid and existing AttackTarget/AttackState |
| Protocol additions (optional `vision_radius`) | `serde` (Serialize/Deserialize) | Add field to UnitSnapshot, serde handles it |

---

## Viewer-Side: No New npm Dependencies

The package.json stays unchanged. Here is what each new viewer component uses:

| New Component | Existing Dependency Used | How |
|---------------|--------------------------|-----|
| `SelectionCircles.tsx` | `three` (InstancedMesh, RingGeometry, MeshBasicMaterial), `@react-three/fiber` (useFrame) | Same instancing pattern as Units.tsx |
| Unit facing in `Units.tsx` | `three` (Quaternion, Matrix4.compose), `@react-three/fiber` (useFrame) | Enhancement to existing useFrame loop |
| Fog overlay in `Terrain.tsx` | `three` (DataTexture, Uniform), `three-custom-shader-material` (existing on Terrain) | Add uniform + GLSL to existing shader |
| `DeadUnitCorpses.tsx` | `three` (InstancedMesh, MeshStandardMaterial), `zustand` (new dead-units store) | Same instancing pattern, new store slice |
| Corpse fade-out | `@react-three/fiber` (useFrame) | `opacity -= dt / duration` per frame |
| Interpolation enhancement | None (pure math) | Replace linear lerp with Catmull-Rom in Interpolator.ts |

---

## Version Compatibility Notes

All existing versions are compatible with these features. No upgrades needed:

| Package | Installed | Min Required | Notes |
|---------|-----------|--------------|-------|
| three | 0.171.0 | ~0.130+ | InstancedMesh API stable since r125. DataTexture API unchanged. |
| @react-three/fiber | 9.5.0 | 9.0+ | useFrame, Canvas, primitive element all stable. |
| @react-three/drei | 10.7.7 | 10.0+ | Using OrbitControls, SoftShadows, Html, CameraShake -- all stable. |
| three-custom-shader-material | 6.4.0 | 6.0+ | Uniform injection and fragment shader extension fully supported. |
| wawa-vfx | 1.2.10 | 1.0+ | VFXParticles, vfxStore.emit(), RenderMode all available. |
| bevy_ecs | 0.18.0 | 0.18.0 | Pinned version. System scheduling, Query, Component all working. |
| fixed | 1.30.0 | 1.0+ | Fixed-point arithmetic unchanged. |

---

## Installation

No installation required. Zero new dependencies.

```bash
# Nothing to install!
# All features build on existing stack.
```

---

## Sources

**Verified via direct codebase inspection:**
- `/Users/peteramadon/programming/games/moltBattle/viewer/package.json` -- all viewer dependency versions
- `/Users/peteramadon/programming/games/moltBattle/Cargo.toml` -- all server dependency versions
- `/Users/peteramadon/programming/games/moltBattle/viewer/src/components/Units.tsx` -- existing InstancedMesh pattern
- `/Users/peteramadon/programming/games/moltBattle/viewer/src/systems/Interpolator.ts` -- existing interpolation approach
- `/Users/peteramadon/programming/games/moltBattle/viewer/src/components/Terrain.tsx` -- existing CSM shader usage
- `/Users/peteramadon/programming/games/moltBattle/viewer/src/components/CombatVFX.tsx` -- existing wawa-vfx usage
- `/Users/peteramadon/programming/games/moltBattle/src/systems/movement.rs` -- movement system for collision integration point
- `/Users/peteramadon/programming/games/moltBattle/src/systems/combat.rs` -- combat system with targeting/facing logic
- `/Users/peteramadon/programming/games/moltBattle/src/systems/fog.rs` -- fog of war server system
- `/Users/peteramadon/programming/games/moltBattle/src/server/protocol.rs` -- UnitSnapshot wire format
- `/Users/peteramadon/programming/games/moltBattle/src/server/observation.rs` -- observation building

**Web research (cross-referenced):**
- [Three.js InstancedMesh setMatrixAt discussion](https://github.com/mrdoob/three.js/issues/18230) -- Confirmed Matrix4.compose() pattern for per-instance rotation
- [Civ VI Fog of War case study](https://lexdev.net/tutorials/case_studies/civilization_fogofwar.html) -- Visibility mask texture sampled in tile shader pattern
- [Fog of War implementation patterns](https://medium.com/@travnick/fog-of-war-282c8335a355) -- DataTexture approach for Three.js
- [RTS unit collision: spatial hashing approach](https://gamedev.net/forums/topic/504958-collision-detection-collision-avoidance-for-rts-games/4293386/) -- Grid-based spatial hash for unit separation
- [Boids/steering for RTS](https://www.jdxdev.com/blog/2021/03/19/boids-for-rts/) -- Separation force approach (used for collision nudge pattern)
- [wawa-vfx npm](https://www.npmjs.com/package/wawa-vfx) -- Confirmed v1.2.10 features (StretchBillboard, easing, emit API)
- [three-custom-shader-material GitHub](https://github.com/FarazzShaikh/THREE-CustomShaderMaterial) -- Confirmed uniform injection for additional sampler2D
- [HowToRTS: Avoidance Behaviours](https://howtorts.github.io/2014/01/14/avoidance-behaviours.html) -- Separation pass vs pathfinding-level collision analysis
