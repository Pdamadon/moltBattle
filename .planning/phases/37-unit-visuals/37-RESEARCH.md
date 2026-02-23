# Phase 37: Unit Visuals - Research

**Researched:** 2026-02-23
**Domain:** Three.js InstancedMesh rotation, procedural ground decals, per-instance animation state in React Three Fiber
**Confidence:** HIGH

## Summary

Phase 37 adds unit facing rotation, team-colored selection circles, and death fade-out animations to the existing `Units.tsx` component which renders units via `InstancedMesh`. The viewer already has velocity data available from the Rust protocol (Phase 36), but the TypeScript `UnitSnapshot` type does not yet include `vx`/`vy` fields. The `unit_died` event from the server includes `killer_id`, but the current death detection in `gameStore.ts` does not propagate this to the VFX system -- it needs to be enhanced for the "topple away from attacker" direction.

All work is within existing Three.js/R3F patterns already established in the codebase. No new libraries are needed. The key technical challenges are: (1) applying per-instance rotation via `Matrix4.compose()` in the existing `useFrame` loop, (2) maintaining per-unit facing state across frames outside of React state (for smooth lerp), and (3) managing death animation state for units that transition from alive to dead.

**Primary recommendation:** Extend the existing `Units.tsx` InstancedMesh pattern with rotation via `Matrix4.compose()`, add a separate non-instanced `SelectionCircles.tsx` component using `RingGeometry`, and track death animations in a ref-based animation state map that runs alongside the instanced mesh rendering.

## Standard Stack

### Core (already installed)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| three | ^0.171.0 | 3D rendering, Matrix4/Quaternion/Euler math | Already the project's 3D engine |
| @react-three/fiber | ^9.0.0 | React bindings for Three.js, useFrame hook | Already used for all 3D components |
| @react-three/drei | ^10.0.0 | R3F utilities (not directly needed but available) | Already installed |
| wawa-vfx | ^1.2.10 | Particle VFX system | Already used for death/destruction particles |
| zustand | ^5.0.2 | State management | Already used for game/viewer/VFX stores |

### Supporting
No new libraries needed. All functionality uses Three.js primitives.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Manual Matrix4.compose() | drei's `<Instance>` component | drei's Instance API wraps InstancedMesh with JSX per-instance, but loses the performance benefit of the existing tight useFrame loop; would require rewriting Units.tsx |
| RingGeometry for circles | Custom shader decal | Shader would be more performant at scale but far more complex; RingGeometry with a simple material is sufficient for max ~44 units |
| Ref-based animation map | Zustand store for death anims | Ref avoids React re-renders; death animation state is frame-level transient data, not UI state |

**Installation:**
```bash
# No new packages needed
```

## Architecture Patterns

### Current Structure (relevant files)
```
viewer/src/
  components/
    Units.tsx              # InstancedMesh rendering (MODIFY)
    Battlefield.tsx        # Top-level scene composition (MODIFY to add SelectionCircles)
    CombatVFX.tsx          # VFX event drain + particle emission (MODIFY for death anim coordination)
    HealthBars.tsx         # Per-unit HTML overlays (reference for per-unit iteration)
  store/
    gameStore.ts           # State + unit_died detection (MODIFY to propagate killer_id)
    vfxStore.ts            # VFX event types (MODIFY to add killer position data)
  types/
    protocol.ts            # TypeScript protocol types (MODIFY to add vx/vy)
  meshes/
    unitGeometries.ts      # Unit geometry + heights (reference for unit sizes)
  systems/
    Interpolator.ts        # Position interpolation buffer (EXTEND to include velocity)
```

### Pattern 1: InstancedMesh Rotation via Matrix4.compose()
**What:** Currently Units.tsx sets per-instance transforms using `tempMatrix.setPosition()` and `tempScale.makeScale()`. To add rotation, replace this with `Matrix4.compose(position, quaternion, scale)` which takes a `Vector3` position, `Quaternion` rotation, and `Vector3` scale in a single call.
**When to use:** Any time per-instance rotation is needed with InstancedMesh.
**Example:**
```typescript
// Source: Three.js Matrix4 API (verified in codebase pattern)
// Reusable objects (allocated once in useMemo, used every frame)
const tempPosition = useMemo(() => new THREE.Vector3(), []);
const tempQuaternion = useMemo(() => new THREE.Quaternion(), []);
const tempScaleVec = useMemo(() => new THREE.Vector3(), []);
const tempEuler = useMemo(() => new THREE.Euler(), []);

// In useFrame:
// Set Y-axis rotation from facing angle
tempEuler.set(0, facingAngle, 0);
tempQuaternion.setFromEuler(tempEuler);
tempPosition.set(pos.x, 0.25, pos.y);
tempScaleVec.set(UNIT_SCALE, UNIT_SCALE, UNIT_SCALE);
tempMatrix.compose(tempPosition, tempQuaternion, tempScaleVec);
meshRef.current!.setMatrixAt(i, tempMatrix);
```

### Pattern 2: Per-Unit Mutable State via useRef Map
**What:** Store per-unit facing angle, death animation progress, and last-known-velocity in a `useRef<Map>` rather than React state. This avoids triggering re-renders on every frame update.
**When to use:** Any per-entity animation state that changes at 60fps.
**Example:**
```typescript
interface UnitAnimState {
  facingAngle: number;       // Current facing direction in radians
  lastVx: number;            // Last non-zero velocity.x
  lastVy: number;            // Last non-zero velocity.y
  deathProgress: number;     // 0 = alive, 0..1 = dying, 1 = fully dead
  deathStartTime: number;    // performance.now() when death started
  deathToppleAngle: number;  // Direction to topple (away from attacker)
}

const unitStatesRef = useRef<Map<string, UnitAnimState>>(new Map());
```

### Pattern 3: Selection Circles as Separate InstancedMesh
**What:** Rather than adding circles to the unit InstancedMesh (which uses unit geometry), render selection circles as a separate `<instancedMesh>` with a `RingGeometry`. This keeps the unit geometry clean and allows independent control (e.g., instant disappear on death while unit model fades).
**When to use:** Ground decals/indicators that are visually distinct from the 3D model.
**Example:**
```typescript
// Ring geometry: inner radius slightly less than outer for thin ring
const ringGeo = useMemo(
  () => new THREE.RingGeometry(0.3, 0.4, 32),
  []
);
// Rotate ring to lie flat on ground (RingGeometry is in XY plane by default)
ringGeo.rotateX(-Math.PI / 2);

// In JSX:
<instancedMesh ref={circleRef} args={[ringGeo, undefined, maxCircles]}>
  <meshBasicMaterial
    transparent
    opacity={0.6}
    depthWrite={false}
    side={THREE.DoubleSide}
  />
</instancedMesh>
```

### Anti-Patterns to Avoid
- **Storing per-frame animation state in Zustand/React state:** This triggers re-renders 60 times per second and kills performance. Use `useRef` for any state that changes every frame.
- **Creating new Matrix4/Vector3/Quaternion objects per frame:** This creates GC pressure. The current code already correctly uses `useMemo` for reusable temp objects -- maintain this pattern.
- **Using `<Html>` or DOM elements for selection circles:** DOM overlays are expensive per-unit. Use Three.js geometry instead.
- **Modifying unit geometry to include circle:** Geometry is shared across all instances of a unit type. Circles need to be per-unit with different sizes per type and need to disappear independently on death.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Angle wrapping | Custom modulo logic | `THREE.MathUtils.euclideanModulo(angle, Math.PI * 2)` | Edge cases with negative angles |
| Shortest rotation path | Direct angle subtraction | Compute delta, wrap to [-PI, PI] range | Naive subtraction causes 270-degree spins instead of 90-degree turns |
| Matrix composition | Manual multiply of position * rotation * scale matrices | `Matrix4.compose(pos, quat, scale)` | Single call, correct order, no matrix multiplication bugs |
| Lerp with deltaTime | Fixed-step lerp | `currentAngle + delta * (1 - Math.pow(dampFactor, deltaTime))` or simple `MathUtils.lerp` with `deltaTime` factor | Frame-rate independent smoothing |

**Key insight:** Angle math is deceptively error-prone. The shortest-rotation-path calculation (avoiding the >180-degree spin) must be handled explicitly. The >90-degree snap threshold (from CONTEXT.md decisions) simplifies this: if the angular difference exceeds PI/2, just snap.

## Common Pitfalls

### Pitfall 1: InstancedMesh Matrix Ordering
**What goes wrong:** Using `matrix.multiply(rotationMatrix)` after `matrix.setPosition()` applies rotation in world space, not local space. The unit rotates around the world origin instead of its own center.
**Why it happens:** Matrix multiplication order matters: `M = T * R * S` (translate last) is correct for "rotate then place", which is what `Matrix4.compose()` does internally.
**How to avoid:** Use `Matrix4.compose(position, quaternion, scale)` which guarantees correct TRS order.
**Warning signs:** Units orbit around (0,0,0) instead of spinning in place.

### Pitfall 2: Velocity-to-Angle When Velocity is Zero
**What goes wrong:** `Math.atan2(0, 0)` returns 0, causing unit to snap to default orientation when stationary.
**Why it happens:** Velocity is (0,0) when unit is idle or has just stopped.
**How to avoid:** Check velocity magnitude before computing angle. If below threshold (~0.01), keep the previous facing angle. This is already decided in CONTEXT.md: "unit holds its last facing direction."
**Warning signs:** Units snap to face north/east when they stop moving.

### Pitfall 3: Death Animation Timing with InstancedMesh Count
**What goes wrong:** Dying units still occupy an instance slot. If you skip rendering dead units, instance indices shift and surviving units jump to wrong positions.
**Why it happens:** InstancedMesh maps instances by index. The current code iterates `units.forEach((unit, i)` where `i` is the instance index.
**How to avoid:** Continue rendering dying units (with shrink + topple transform) in their same instance slot. Only stop rendering after the animation completes. Keep the instance count stable during animations.
**Warning signs:** Living units visually "teleport" when a nearby unit dies.

### Pitfall 4: Selection Circle Z-Fighting with Terrain
**What goes wrong:** Ground-level circles flicker against the terrain mesh.
**Why it happens:** The circle mesh and terrain mesh are at the same Y-height, causing depth buffer fighting.
**How to avoid:** Render circles at a slight Y offset (e.g., `y = 0.02`) and use `depthWrite: false` and `polygonOffset` on the material.
**Warning signs:** Circle flickers/shimmers when camera moves.

### Pitfall 5: Protocol Type Mismatch -- vx/vy Missing in TypeScript
**What goes wrong:** TypeScript `UnitSnapshot` interface does not include `vx` or `vy` fields. Accessing `unit.vx` will be `undefined`.
**Why it happens:** Phase 36 added vx/vy to the Rust `UnitSnapshot` but the viewer's `protocol.ts` was not updated.
**How to avoid:** First task must add `vx: number` and `vy: number` (with defaults) to the TypeScript `UnitSnapshot` interface. Also add `activity` and `activity_target` if needed.
**Warning signs:** All units appear to face the same direction (angle computed from `undefined` values).

### Pitfall 6: Replay Export Missing vx/vy
**What goes wrong:** Replays exported before Phase 36 (or current export format) don't include vx/vy in `ExportUnit`. The replay export in `export.rs` maps from `WorldStateData` which stores raw position bits, not velocity.
**Why it happens:** The replay export format (`ExportUnit` in `export.rs`) currently only has `unit_id, unit_type, x, y, hp, max_hp, alive` -- no vx/vy. Velocity data was not part of the snapshot format (`UnitStateData`).
**How to avoid:** For replay mode, compute velocity from position deltas between consecutive snapshots: `vx = (current.x - prev.x) / deltaTime`. For live mode, vx/vy comes from the server directly.
**Warning signs:** Units in replay mode never rotate (all velocities are zero/undefined).

### Pitfall 7: Death Topple Direction Requires Killer Position
**What goes wrong:** The `unit_died` VFX event currently does not include the killer's position. The topple "away from attacker" direction cannot be computed.
**Why it happens:** `gameStore.ts` detects death via `prev.alive && !unit.alive` state diff but does not cross-reference with `unit_died` events from the server (which have `killer_id`) or look up the killer's position.
**How to avoid:** When detecting a death in `gameStore.ts`, look up the most recent `unit_under_attack` event for that unit to find the attacker's position, OR compute the direction from the last known `unit_under_attack` event's attacker position. Alternatively, use a simpler heuristic: topple in the direction opposite to the unit's last velocity (they were likely running from the fight), or use a random direction as fallback.
**Warning signs:** All units topple in the same direction.

## Code Examples

### Example 1: Facing Angle from Velocity with Snap/Lerp
```typescript
// Source: Direct from Three.js Math + CONTEXT.md decisions

/** Compute target facing angle from velocity. Returns null if velocity is near-zero. */
function velocityToAngle(vx: number, vy: number): number | null {
  const magSq = vx * vx + vy * vy;
  if (magSq < 0.0001) return null; // Near-zero velocity
  // atan2 gives angle from +Z axis (our "forward" in XZ plane)
  // vx maps to X axis, vy maps to Z axis in world space
  return Math.atan2(vx, vy);
}

/** Shortest angular distance, wrapped to [-PI, PI] */
function angleDelta(current: number, target: number): number {
  let delta = target - current;
  while (delta > Math.PI) delta -= Math.PI * 2;
  while (delta < -Math.PI) delta += Math.PI * 2;
  return delta;
}

/**
 * Update facing angle with snap threshold and size-based lerp speed.
 * Returns new facing angle.
 */
function updateFacing(
  current: number,
  target: number,
  dt: number,
  rotationSpeed: number, // radians per second
  snapThreshold: number = Math.PI / 2, // >90 degrees = snap
): number {
  const delta = angleDelta(current, target);
  if (Math.abs(delta) > snapThreshold) {
    return target; // Snap for large direction changes
  }
  // Smooth lerp toward target
  const step = rotationSpeed * dt;
  if (Math.abs(delta) < step) return target;
  return current + Math.sign(delta) * step;
}
```

### Example 2: Death Animation Transform
```typescript
// Source: Three.js Matrix4.compose + CONTEXT.md decisions (0.75s, topple away from attacker)

const DEATH_DURATION = 0.75; // seconds

function computeDeathTransform(
  position: THREE.Vector3,
  deathProgress: number, // 0..1
  toppleDirection: number, // angle in radians (direction to fall toward)
  baseScale: number,
): { position: THREE.Vector3; quaternion: THREE.Quaternion; scale: THREE.Vector3 } {
  // Ease-in for natural falling feel: slow start, accelerating
  const eased = deathProgress * deathProgress; // quadratic ease-in

  // Scale shrinks from 1.0 to 0.0
  const scale = baseScale * (1 - eased * 0.8); // shrink to 20% at end

  // Topple: rotate around horizontal axis in the topple direction
  // Max topple angle: 90 degrees (PI/2) = fully fallen
  const toppleAngle = eased * (Math.PI / 2);

  // Build quaternion: first face topple direction, then apply tilt
  const yaw = new THREE.Quaternion().setFromAxisAngle(
    new THREE.Vector3(0, 1, 0), toppleDirection
  );
  const tilt = new THREE.Quaternion().setFromAxisAngle(
    new THREE.Vector3(1, 0, 0), toppleAngle
  );
  const finalQuat = yaw.multiply(tilt);

  // Sink slightly as it falls (Y drops)
  const sinkY = eased * 0.15 * baseScale;

  return {
    position: new THREE.Vector3(position.x, position.y - sinkY, position.z),
    quaternion: finalQuat,
    scale: new THREE.Vector3(scale, scale, scale),
  };
}
```

### Example 3: Selection Circle Ring with Glow
```typescript
// Source: Three.js RingGeometry + MeshBasicMaterial

// Per unit-type ring sizes (matches unit footprint)
const UNIT_RING_SIZES: Record<string, { inner: number; outer: number }> = {
  worker:    { inner: 0.25, outer: 0.32 },
  marine:    { inner: 0.30, outer: 0.38 },
  marauder:  { inner: 0.40, outer: 0.50 },
  tank:      { inner: 0.50, outer: 0.62 },
  firebat:   { inner: 0.38, outer: 0.48 },
  scout:     { inner: 0.22, outer: 0.28 },
  disruptor: { inner: 0.32, outer: 0.40 },
  sniper:    { inner: 0.28, outer: 0.35 },
};

// For the glow effect: second larger ring with lower opacity
// rendered underneath, slightly larger radius, creates "outer glow"
```

### Example 4: Interpolator Extension for Velocity Data
```typescript
// Source: Existing Interpolator.ts pattern

// Extend the Snapshot unit data to include velocity
interface SnapshotUnitData {
  x: number;
  y: number;
  hp: number;
  alive: boolean;
  vx: number;  // NEW: from protocol
  vy: number;  // NEW: from protocol
}

// Extend getInterpolatedPositions return type or add new method
getInterpolatedState(): Map<string, { x: number; y: number; vx: number; vy: number }> {
  // For live mode: interpolate position, pass through latest vx/vy
  // For replay mode with no vx/vy: compute from position delta
}
```

## Data Flow Analysis

### VIS-01/VIS-02: Unit Facing from Velocity/Attack Target

**Live mode data flow:**
1. Server sends `UnitSnapshot` with `vx`, `vy` fields (Phase 36)
2. `gameStore.updateFromObservation()` stores units (vx/vy currently ignored by TS types)
3. `Interpolator.addSnapshot()` stores positions (does NOT store vx/vy yet)
4. `Units.tsx` useFrame reads interpolated positions

**What needs to change:**
1. Add `vx`, `vy` to TypeScript `UnitSnapshot` interface in `protocol.ts`
2. Extend `Interpolator` to store and expose vx/vy per unit
3. In `Units.tsx`, read vx/vy and compute facing angle per unit
4. Apply rotation via `Matrix4.compose()` instead of current position-only approach

**VIS-02 (attack facing):** When `vx=0, vy=0` AND the unit's `activity` is `"attacking"`, the unit should face its attack target. The `activity_target` field (from Rust protocol) contains the target position. However, `activity` and `activity_target` are NOT yet in the TypeScript types. Alternative approach: when velocity is zero, just hold the last facing direction (per CONTEXT.md decision). This effectively handles attack facing too, since a stationary attacking unit will have been facing toward its target based on its last movement. If more precise attack facing is desired later, the `activity`/`activity_target` fields can be added.

**Replay mode consideration:** The replay export (`ExportUnit`) does NOT include vx/vy. Two options:
1. Compute velocity from position deltas: `vx = (pos[t].x - pos[t-1].x) / tickDelta`
2. Update replay export to include vx/vy from stored velocity data

Option 1 is simpler and works with existing replay files. Option 2 would require re-exporting replays.

### VIS-03: Selection Circles

**Data needed:** Unit positions (already interpolated), unit types (for ring size), team (for color), alive status (for visibility), viewing perspective (for "own team only" filter).

**Viewing team determination:** The `viewerStore.perspective` field has `'full' | 'team_0' | 'team_1'`. When `'full'`, show circles for all units. When `'team_X'`, show circles only for team X. This already exists in the viewer store.

### VIS-04/VIS-05: Death Animation + Particle Continuation

**Death detection data flow:**
1. `gameStore.updateFromObservation()` compares `prev.alive && !unit.alive`
2. Pushes `unit_died` VFX event with position and team
3. `CombatVFX.tsx` drains events and emits death burst particles

**What needs to change for death direction:**
1. The `unit_died` event from the server includes `killer_id` (not position)
2. To get killer direction, look up the killer's position from the current unit list
3. Pass the killer direction into the death animation state
4. Alternative: use the "last known attacker direction" from recent `unit_under_attack` events

**Simplest approach for killer direction:**
When detecting death in `gameStore.ts`, also check the observation's events array for a `unit_died` event matching this unit. Extract `killer_id`, look up that unit's position in the current snapshot, compute direction vector from dead unit to killer, and store the inverse (away from killer) as the topple direction.

## Rotation Speed Per Unit Type

Based on CONTEXT.md decision ("Size-based rotation speed: larger units rotate more slowly, smaller units faster"), here are recommended values:

| Unit Type | Body Width | Suggested Rotation Speed (rad/s) | Rationale |
|-----------|-----------|----------------------------------|-----------|
| scout | 0.50 | 12.0 | Smallest, most agile |
| worker | 0.35 | 10.0 | Small utility unit |
| marine | 0.40 | 8.0 | Standard infantry |
| sniper | 0.30 | 7.0 | Thin but deliberate |
| firebat | 0.55 | 6.0 | Medium armored |
| disruptor | 0.70 | 5.5 | Medium tech unit |
| marauder | 0.60 | 5.0 | Heavy armored infantry |
| tank | 0.70+ | 3.5 | Heaviest, slowest rotation |

These values give a visible difference between fast scouts whipping around and lumbering tanks slowly turning. At 10 rad/s, a 90-degree turn takes ~0.16 seconds; at 3.5 rad/s it takes ~0.45 seconds.

## Claude's Discretion Recommendations

### Death particle burst during fade
**Recommendation:** Continue existing death burst as-is (8 particles, current settings). The death burst fires once on the death event and has a lifetime of 0.3-0.7s, which overlaps nicely with the 0.75s topple animation. No need to intensify -- the topple animation itself adds visual weight.

### Spawn animation for newly produced units
**Recommendation:** Quick scale-up over 0.3s (from 0 to full scale). This is natural and matches the death animation symmetry. Detect new units by checking if a unit key appears in the current snapshot but wasn't in the previous one (and is alive). Simple quadratic ease-out: `scale = eased * UNIT_SCALE` where `eased = 1 - (1-t)^2`.

### Rapid state transition handling for rotation
**Recommendation:** Latest-wins. At 10Hz tick rate, a unit's velocity can change direction every 100ms. With smooth lerp, the rotation will naturally trail behind rapid changes, which looks fine. If a direction change exceeds 90 degrees, the snap threshold kicks in anyway. Latest-wins is simpler and the 10Hz rate already provides natural dampening.

### Easing curve for death topple
**Recommendation:** Quadratic ease-in (`t * t`). This gives a slow start (unit tips) followed by an accelerating fall, mimicking real physics of an object toppling. More natural than linear, simpler than cubic.

## Open Questions

1. **Replay vx/vy availability**
   - What we know: Replay export (`ExportUnit` in `export.rs`) does NOT include vx/vy. The binary snapshot (`UnitStateData`) does not include velocity either. Live observations include vx/vy.
   - What's unclear: Whether we should update the replay export format to include velocity (requires Rust changes + re-export) or compute velocity from position deltas in the viewer.
   - Recommendation: Compute from position deltas in the viewer for now. This works with all existing replay files and requires no Rust changes. If precision matters later, update the export format.

2. **VIS-02 Attack Facing Precision**
   - What we know: The protocol sends `activity: "attacking"` and potentially `activity_target` with position data, but these fields aren't in the TS types yet. The decision says "hold last facing direction" when velocity is zero.
   - What's unclear: Whether holding last facing direction is sufficient for visual attack facing, or whether explicit target-direction facing is needed.
   - Recommendation: Start with "hold last facing" (satisfies the decision). If attack-facing looks wrong in testing (e.g., unit faces away from its target), add activity/activity_target parsing as a follow-up.

## Sources

### Primary (HIGH confidence)
- Codebase analysis: `viewer/src/components/Units.tsx` -- current InstancedMesh rendering pattern
- Codebase analysis: `src/server/protocol.rs` -- Rust UnitSnapshot with vx/vy fields
- Codebase analysis: `src/server/observation.rs` -- build_observation vx/vy wiring
- Codebase analysis: `viewer/src/types/protocol.ts` -- TypeScript types (missing vx/vy)
- Codebase analysis: `viewer/src/systems/Interpolator.ts` -- interpolation buffer pattern
- Codebase analysis: `viewer/src/store/gameStore.ts` -- death detection logic
- Codebase analysis: `src/types/event.rs` -- UnitDied event with killer_id
- Codebase analysis: `src/cli/export.rs` -- replay export format (missing vx/vy)
- Codebase analysis: `viewer/src/meshes/unitGeometries.ts` -- unit sizes for ring/rotation scaling
- Three.js Matrix4.compose() API -- standard TRS composition method

### Secondary (MEDIUM confidence)
- Three.js InstancedMesh + per-instance rotation -- well-established pattern in Three.js community
- RingGeometry for ground decals -- standard Three.js approach, confirmed by codebase's existing geometry patterns

### Tertiary (LOW confidence)
- Rotation speed values (3.5-12.0 rad/s) -- subjective, will need visual tuning

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all existing libraries, no new deps
- Architecture: HIGH -- extends established InstancedMesh and useFrame patterns already in codebase
- Data flow: HIGH -- verified protocol fields, interpolation system, and event system by reading source
- Pitfalls: HIGH -- identified from direct codebase analysis (TS type mismatch, replay format gap, z-fighting)
- Rotation speeds: LOW -- subjective values, need visual tuning
- Death topple direction: MEDIUM -- killer_id exists in events but wiring requires careful cross-referencing

**Research date:** 2026-02-23
**Valid until:** 2026-03-23 (30 days -- stable codebase patterns)
