# Phase 31: Distinct Entity Meshes - Research

**Researched:** 2026-02-20
**Domain:** Three.js composed primitive meshes, InstancedMesh, R3F geometry patterns
**Confidence:** HIGH

## Summary

Phase 31 replaces the identical box/primitive geometries for 8 unit types and 8 building types with recognizable composed silhouettes, using only Three.js built-in primitives (BoxGeometry, CylinderGeometry, ConeGeometry, SphereGeometry, etc.) per the project's "no GLTF/external models" constraint.

The key architectural insight is a **hybrid approach**: units use `mergeGeometries` to compose multi-primitive silhouettes into a single `BufferGeometry` per type, preserving the existing `InstancedMesh` pattern; buildings use individual `<group>` with child `<mesh>` elements since building counts are low (~10-20). This preserves peak rendering performance for units while allowing maximum flexibility for buildings.

**Primary recommendation:** Use `mergeGeometries` from `three/examples/jsm/utils/BufferGeometryUtils.js` to compose unit silhouettes, keeping the existing `InstancedMesh` architecture unchanged. Use vertex colors on merged geometry for accent tints (darker treads, weapon barrels) that multiply with `instanceColor` team colors.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| three | 0.171.0 | Geometry primitives + mergeGeometries | Already installed; provides BoxGeometry, CylinderGeometry, ConeGeometry, SphereGeometry, OctahedronGeometry, and BufferGeometryUtils |
| @react-three/fiber | ^9.0.0 | R3F declarative scene graph | Already installed; `<instancedMesh>`, `<group>`, `<mesh>` components |
| @react-three/drei | ^10.0.0 | Helpers | Already installed; not directly needed for meshes but provides utilities |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| three/examples/jsm/utils/BufferGeometryUtils.js | (bundled with three 0.171) | `mergeGeometries()` for composing unit silhouettes | Unit mesh factory — merge multiple primitives into one BufferGeometry |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `three/examples/jsm/utils/BufferGeometryUtils.js` | `three-stdlib` (installed as transitive dep) | three-stdlib exports the older `mergeBufferGeometries` name; direct three.js import is canonical |
| Merged geometry + InstancedMesh | Individual `<group>` per unit | Would produce 300+ draw calls for 100 units; unnecessary for static silhouettes |
| Individual meshes for buildings | Merged geometry for buildings | Buildings are ~10-20 count; individual meshes give artistic flexibility with negligible perf cost |

**Installation:**
```bash
# No new packages needed - all dependencies already installed
```

## Architecture Patterns

### Recommended Project Structure
```
viewer/src/
├── components/
│   ├── Units.tsx          # Modified: use composed UNIT_GEOMETRIES
│   ├── Buildings.tsx      # Modified: use composed <group> per building type
│   └── ...existing...
├── meshes/
│   ├── unitGeometries.ts  # NEW: merged geometry factory for 8 unit types
│   └── buildingMeshes.tsx # NEW: React components for 8 building types
└── ...existing...
```

### Pattern 1: Merged Geometry Factory (Units)

**What:** Create a module that exports pre-merged BufferGeometry objects for each unit type, composed from multiple Three.js primitives. Each geometry is created once and reused by InstancedMesh.

**When to use:** For entity types rendered via InstancedMesh (units — high count, per-frame position updates).

**Example:**
```typescript
// Source: Three.js 0.171 BufferGeometryUtils + verified shader behavior
import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

function addVertexColors(geometry: THREE.BufferGeometry, color: THREE.Color): THREE.BufferGeometry {
  const count = geometry.attributes.position.count;
  const colors = new Float32Array(count * 3);
  for (let i = 0; i < count; i++) {
    colors[i * 3] = color.r;
    colors[i * 3 + 1] = color.g;
    colors[i * 3 + 2] = color.b;
  }
  geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return geometry;
}

function createTankGeometry(): THREE.BufferGeometry {
  const white = new THREE.Color(1, 1, 1);
  const darkAccent = new THREE.Color(0.35, 0.35, 0.35);

  // Body (wide, low box)
  const body = new THREE.BoxGeometry(0.7, 0.35, 0.9);
  body.translate(0, 0.175, 0);
  addVertexColors(body, white);

  // Turret (cylinder on top)
  const turret = new THREE.CylinderGeometry(0.25, 0.3, 0.2, 8);
  turret.translate(0, 0.45, 0);
  addVertexColors(turret, white);

  // Barrel (thin cylinder extending forward)
  const barrel = new THREE.CylinderGeometry(0.06, 0.06, 0.5, 6);
  barrel.rotateX(Math.PI / 2);
  barrel.translate(0, 0.45, 0.4);
  addVertexColors(barrel, darkAccent);

  // Treads (dark boxes on sides)
  const leftTread = new THREE.BoxGeometry(0.12, 0.2, 0.95);
  leftTread.translate(-0.4, 0.1, 0);
  addVertexColors(leftTread, darkAccent);

  const rightTread = new THREE.BoxGeometry(0.12, 0.2, 0.95);
  rightTread.translate(0.4, 0.1, 0);
  addVertexColors(rightTread, darkAccent);

  return mergeGeometries([body, turret, barrel, leftTread, rightTread])!;
}

export const UNIT_GEOMETRIES: Record<string, THREE.BufferGeometry> = {
  worker: createWorkerGeometry(),
  marine: createMarineGeometry(),
  marauder: createMarauderGeometry(),
  tank: createTankGeometry(),
  firebat: createFirebatGeometry(),
  scout: createScoutGeometry(),
  disruptor: createDisruptorGeometry(),
  sniper: createSniperGeometry(),
};
```

### Pattern 2: Composed Building Components (Buildings)

**What:** Replace single-primitive building meshes with `<group>` components containing multiple child `<mesh>` elements. Each building type gets a distinct composed shape.

**When to use:** For entity types rendered individually (buildings — low count, position set once).

**Example:**
```tsx
// Building component with composed mesh
function TownHallMesh({ teamColor, opacity }: { teamColor: string; opacity: number }) {
  return (
    <group>
      {/* Main structure */}
      <mesh castShadow receiveShadow>
        <boxGeometry args={[2.6, 1.6, 2.6]} />
        <meshStandardMaterial color={teamColor} transparent={opacity < 1} opacity={opacity} />
      </mesh>
      {/* Roof/spire */}
      <mesh position={[0, 1.2, 0]} castShadow>
        <coneGeometry args={[1.0, 1.0, 4]} />
        <meshStandardMaterial color={teamColor} transparent={opacity < 1} opacity={opacity} />
      </mesh>
      {/* Door/entrance accent */}
      <mesh position={[0, -0.4, 1.35]}>
        <boxGeometry args={[0.6, 0.8, 0.1]} />
        <meshStandardMaterial color="#333333" />
      </mesh>
    </group>
  );
}
```

### Pattern 3: InstancedMesh with Vertex Colors and instanceColor

**What:** When `vertexColors: true` is set on the material and `instanceColor` is used on the InstancedMesh, Three.js multiplies them together in the vertex shader. This enables accent tinting on composed geometries while preserving per-instance team colors.

**Verified from Three.js 0.171 source** (`ShaderChunk/color_vertex.glsl.js`):
```glsl
vColor = vec4(1.0);          // Initialize to white
vColor *= color;             // Multiply by vertex attribute color
vColor.xyz *= instanceColor.xyz;  // Multiply by instance color
```
And in fragment:
```glsl
diffuseColor.rgb *= vColor;  // Apply combined color to diffuse
```

**Color multiplication behavior:**
- White vertex color (1,1,1) = full team color passthrough
- Grey vertex color (0.3, 0.3, 0.3) = darkened team color (good for treads, barrels, dark accents)
- Any vertex color = that color * team color (creates tinted accents)

**When to use:** When units need visible sub-part distinction (e.g., darker weapon barrels, metallic treads) while still showing team colors via instanceColor.

**Material setup:**
```tsx
<instancedMesh args={[geometry, undefined, count]} castShadow receiveShadow>
  <meshStandardMaterial vertexColors />
</instancedMesh>
```

### Anti-Patterns to Avoid
- **Individual `<mesh>` per unit instance:** With 100 units x 3 parts = 300+ draw calls. Use mergeGeometries + InstancedMesh instead.
- **Runtime geometry creation in render loop:** All geometries must be created once (module scope or useMemo). Never create geometry inside useFrame or on every render.
- **Mixing geometry attribute sets in mergeGeometries:** All geometries passed to mergeGeometries MUST have the same attribute set. If one has vertex colors, ALL must have vertex colors, or the merge will fail with a console error.
- **Forgetting `geometry.translate()` before merge:** Transform geometries BEFORE merging. After merge, individual part positions are baked in and cannot be changed.
- **Using `three-stdlib` `mergeBufferGeometries`:** This is the deprecated name. Use `mergeGeometries` from `three/examples/jsm/utils/BufferGeometryUtils.js` directly.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Merging multiple geometries into one | Custom geometry buffer manipulation | `mergeGeometries` from Three.js BufferGeometryUtils | Handles index buffers, attributes alignment, morph targets; error-prone to DIY |
| Per-part vertex coloring | Manual buffer attribute arrays | `addVertexColors` helper + `mergeGeometries` | All geometries must have matching attributes; helper ensures consistency |
| Team color on instanced meshes | Per-mesh material color changes | `InstancedMesh.setColorAt()` + `instanceColor` | Built-in Three.js feature, zero overhead vs material swapping |

**Key insight:** The entire "composed mesh" system is built from Three.js primitives + one utility function (`mergeGeometries`). No external libraries, no custom shaders, no asset pipeline.

## Common Pitfalls

### Pitfall 1: mergeGeometries Attribute Mismatch
**What goes wrong:** `mergeGeometries` returns null and logs "All geometries must have compatible attributes"
**Why it happens:** Some geometries have vertex colors and others don't, or some are indexed and others aren't
**How to avoid:** Apply `addVertexColors` to EVERY geometry before merging, even if the color is white. Ensure all geometries are created from the same primitive family (all BufferGeometry-based).
**Warning signs:** Console errors about compatible attributes; null return from mergeGeometries

### Pitfall 2: Unit Type Name Mismatch (Viewer vs Server)
**What goes wrong:** Units render as unknown/invisible because type names don't match
**Why it happens:** The phase description mentions "Reaper, SiegeTank, Medic, Ghost, Viking, Battlecruiser" but the actual Rust server uses different names.
**How to avoid:** Use the ACTUAL unit types from the server's `UnitType` enum:
- `Worker`, `Marine`, `Marauder`, `Tank`, `Firebat`, `Scout`, `Disruptor`, `Sniper`
The viewer already lowercases these in UNIT_GEOMETRIES keys. The protocol type comment in `protocol.ts` line 89 confirms the set.
**Warning signs:** Units rendered with fallback geometry or not at all

### Pitfall 3: Construction Progress Regression
**What goes wrong:** Buildings no longer show construction progress (VMSH-04)
**Why it happens:** When switching from single-mesh buildings to composed `<group>`, the `scale={[1, scaleY, 1]}` applied to the old single mesh no longer works correctly with multi-part buildings
**How to avoid:** Apply `scaleY` to the outer `<group>`, which uniformly scales all children. Alternatively, clip geometry height using a clipping plane or progressively reveal parts.
**Warning signs:** Buildings appearing at full size regardless of construction_progress

### Pitfall 4: Geometry Height Offset Miscalculation
**What goes wrong:** Units float above or sink into the terrain
**Why it happens:** Each composed geometry has a different total height, and the Y position (0.5 currently for all units) doesn't match
**How to avoid:** Each geometry factory should translate its parts so the base sits at Y=0. Then the Units.tsx Y position just needs to be 0 (or a small offset like 0.01). Alternatively, embed the correct Y offset per type.
**Warning signs:** Units visually clipping through terrain or hovering

### Pitfall 5: HealthBar Height Offset
**What goes wrong:** Health bars appear at the wrong height above the unit after mesh height changes
**Why it happens:** HealthBars.tsx uses a fixed `heightOffset={1.5}` for all units. New composed meshes have varying heights.
**How to avoid:** Export a `UNIT_HEIGHTS` constant from the geometry factory that HealthBars can use. Or define per-type health bar offsets.
**Warning signs:** Health bars overlapping with or floating far above unit meshes

### Pitfall 6: getBuildingCenter() Used by Other Components
**What goes wrong:** Production indicators and health bars appear at wrong positions after building mesh changes
**Why it happens:** `getBuildingCenter()` in Buildings.tsx calculates center position from the old BUILDING_CONFIGS geometry. It's imported by HealthBars.tsx and ProductionIndicators.tsx.
**How to avoid:** Update `getBuildingCenter()` to return correct center positions for new composed building shapes. Ensure the height calculation accounts for the tallest part of each composed building.
**Warning signs:** Production indicators and health bars offset from buildings

## Code Examples

### Geometry Factory: Creating a Composed Marine

```typescript
// Source: Three.js 0.171 primitives + verified mergeGeometries behavior
import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

const WHITE = new THREE.Color(1, 1, 1);
const DARK = new THREE.Color(0.3, 0.3, 0.3);

function addVertexColors(geo: THREE.BufferGeometry, color: THREE.Color): THREE.BufferGeometry {
  const count = geo.attributes.position.count;
  const colors = new Float32Array(count * 3);
  for (let i = 0; i < count; i++) {
    colors[i * 3] = color.r;
    colors[i * 3 + 1] = color.g;
    colors[i * 3 + 2] = color.b;
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return geo;
}

function createMarineGeometry(): THREE.BufferGeometry {
  // Body: upright box
  const body = new THREE.BoxGeometry(0.4, 0.5, 0.35);
  body.translate(0, 0.25, 0);
  addVertexColors(body, WHITE);

  // Head: small sphere on top
  const head = new THREE.SphereGeometry(0.15, 8, 6);
  head.translate(0, 0.6, 0);
  addVertexColors(head, WHITE);

  // Weapon: thin cylinder held forward
  const weapon = new THREE.CylinderGeometry(0.04, 0.04, 0.4, 6);
  weapon.rotateX(Math.PI / 2);
  weapon.translate(0.2, 0.35, 0.2);
  addVertexColors(weapon, DARK);

  return mergeGeometries([body, head, weapon])!;
}
```

### InstancedMesh Usage with Vertex Colors

```tsx
// In Units.tsx — minimal change from current code
<instancedMesh
  ref={meshRef}
  args={[geometry, undefined, units.length]}
  castShadow
  receiveShadow
>
  <meshStandardMaterial vertexColors />
</instancedMesh>
```

The only material change: add `vertexColors` prop. The `setColorAt()` / `instanceColor` logic in `useFrame` remains identical.

### Building Composed Mesh: Turret Example

```tsx
function TurretMesh({ teamColor, isConstructing, opacity }: BuildingMeshProps) {
  const mat = { color: teamColor, transparent: isConstructing, opacity };
  const accentMat = { color: '#444444' };

  return (
    <group>
      {/* Base platform */}
      <mesh castShadow receiveShadow>
        <cylinderGeometry args={[0.9, 1.0, 0.4, 8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Turret housing */}
      <mesh position={[0, 0.5, 0]} castShadow receiveShadow>
        <cylinderGeometry args={[0.4, 0.5, 0.6, 8]} />
        <meshStandardMaterial {...mat} />
      </mesh>
      {/* Gun barrel */}
      <mesh position={[0, 0.6, 0.5]} rotation={[Math.PI / 6, 0, 0]} castShadow>
        <cylinderGeometry args={[0.06, 0.06, 0.6, 6]} />
        <meshStandardMaterial {...accentMat} />
      </mesh>
    </group>
  );
}
```

## Actual Unit Types (Authoritative)

The phase description mentions "Reaper, SiegeTank, Medic, Ghost, Viking, Battlecruiser" but these do NOT exist in the game. The actual 8 unit types from the Rust server `UnitType` enum in `src/components/unit.rs`:

| Unit Type | Role | Armor | Speed | Key Visual Characteristic |
|-----------|------|-------|-------|---------------------------|
| Worker | Harvester/builder | Light | Medium (0.4) | Small, utilitarian |
| Marine | Standard ranged | Light | Medium (0.4) | Upright infantry with weapon |
| Marauder | Heavy ranged, slow | Armored | Slow (0.32) | Bulky, armored body |
| Tank | Siege unit | Armored | Slowest (0.25) | Vehicle with turret/barrel |
| Firebat | Short-range area | Armored | Medium (0.36) | Wide, flame weapon |
| Scout | Fast recon, cloak | Light | Fastest (0.75) | Sleek, small, rounded |
| Disruptor | High-damage AoE | Light | Slow (0.28) | Energy/tech, angular |
| Sniper | Long-range single-target | Light | Slow (0.28) | Tall, thin, rifle |

Building types from `BuildingType` enum in `src/components/building.rs`:

| Building Type | Footprint | Role | Key Visual Characteristic |
|---------------|-----------|------|---------------------------|
| TownHall | 3x3 | Base, workers | Largest, imposing, central |
| Barracks | 3x2 | Marines, Marauders | Military, boxy |
| Armory | 3x2 | Firebat, Scout | Industrial, angular |
| TechLab | 3x2 | Disruptor, Sniper | High-tech, antennas |
| Refinery | 2x2 | Gas harvesting | Cylindrical, pipes |
| Turret | 2x2 | Defense | Gun platform, barrel |
| SupplyDepot | 2x2 | Supply | Storage crates |
| Watchtower | 2x2 | Vision | Tall, thin tower |

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `mergeBufferGeometries` (three-stdlib) | `mergeGeometries` (three/examples/jsm) | three.js r143+ | Use native import, not three-stdlib name |
| Single-geometry InstancedMesh | Still current | N/A | Merged geometry is still a single BufferGeometry for InstancedMesh |
| `vertexColors: true` as boolean | `vertexColors` as prop | R3F convention | In R3F JSX, `vertexColors` without value = true |

## Open Questions

1. **Silhouette design specifics**
   - What we know: Each unit type needs a distinct recognizable shape from the RTS top-down-ish camera angle
   - What's unclear: Exact primitive compositions for each type (how many parts, exact dimensions)
   - Recommendation: Start with simple 2-3 part compositions, iterate visually. The geometry factory makes this trivial to adjust.

2. **Dead unit appearance**
   - What we know: Currently dead units get grey instanceColor. With vertex colors, grey * dark_accent = very dark
   - What's unclear: Should dead units have different geometry (flattened?) or just color change?
   - Recommendation: Keep color-only change for dead units (grey instanceColor). If vertex-colored parts become too dark, adjust the dead color to be lighter grey.

3. **Construction progress with composed buildings**
   - What we know: Current approach scales Y on a single mesh. This works for composed `<group>` too.
   - What's unclear: Whether uniform Y-scale on a group looks good for multi-part buildings (roof shrinks weirdly)
   - Recommendation: Use uniform Y-scale on the group as v1. Can upgrade to progressive part reveal later if desired.

## Sources

### Primary (HIGH confidence)
- Three.js 0.171 source code — `ShaderChunk/color_vertex.glsl.js` verified vertex color * instanceColor multiplication behavior
- Three.js 0.171 source code — `BufferGeometryUtils.js` verified `mergeGeometries` function signature and attribute compatibility requirements
- Project source code — `src/components/unit.rs` for authoritative UnitType enum (8 types)
- Project source code — `src/components/building.rs` for authoritative BuildingType enum (8 types)
- Project source code — `viewer/src/components/Units.tsx` for current InstancedMesh pattern
- Project source code — `viewer/src/components/Buildings.tsx` for current building rendering

### Secondary (MEDIUM confidence)
- Gemini 2.5 Pro consultation — confirmed merged geometry + InstancedMesh as optimal pattern for static composed silhouettes (verified against Three.js source)
- Gemini 2.5 Pro consultation — confirmed vertex color * instanceColor multiplication (independently verified in shader source)

### Tertiary (LOW confidence)
- None. All findings verified against primary sources.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All libraries already installed, APIs verified in source
- Architecture: HIGH - Verified vertex/instance color behavior in Three.js shader source; InstancedMesh + mergeGeometries is canonical pattern
- Pitfalls: HIGH - Attribute mismatch, type name mismatch, and height offset issues are well-documented Three.js behaviors verified in source

**Research date:** 2026-02-20
**Valid until:** 2026-04-20 (stable — Three.js primitives and BufferGeometryUtils are mature APIs)
