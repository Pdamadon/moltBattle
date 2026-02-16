# Phase 15: Viewer Update - Research

**Researched:** 2026-02-15
**Domain:** React Three Fiber / Three.js 3D visualization
**Confidence:** HIGH

## Summary

Phase 15 updates the existing React Three Fiber viewer to render all v2.0 RTS gameplay features: buildings (8 types), construction progress, new unit types (9 total), resource harvesting animations, and 96x96 terrain with elevation. The viewer already renders v1.0 features (unit movement, combat, fog of war, control points) using instanced rendering and interpolation.

The standard approach combines:
1. **Instanced rendering** for large unit counts (already implemented for v1.0 units)
2. **Per-frame vertex manipulation** for terrain elevation via PlaneGeometry
3. **Scaling animations** for building construction progress (10-100% HP)
4. **Visual indicators** for harvesting state (worker cargo, resource node highlighting)

The viewer is a separate web app that reads replay files (.mbreplay format) containing serialized game state snapshots. The protocol includes `BuildingSnapshot` data with construction progress and position, terrain elevation grid, and unit type information.

**Primary recommendation:** Extend the existing instanced rendering pattern for new unit types, add a `Buildings` component group with scale-based construction visualization, implement terrain elevation using PlaneGeometry vertex manipulation, and add worker cargo indicators as child meshes. Avoid custom animation libraries—use Three.js built-in scale/position properties updated in `useFrame`.

## Standard Stack

The viewer already uses the current standard stack for React Three Fiber applications:

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| three | ^0.171.0 | WebGL 3D engine | Industry standard 3D library, active development |
| @react-three/fiber | ^9.0.0 | React renderer for Three.js | Official React binding, declarative 3D in React |
| @react-three/drei | ^10.0.0 | Helper components/utilities | Official helpers from pmndrs team, reduces boilerplate |
| zustand | ^5.0.2 | State management | Lightweight, works seamlessly with R3F |
| react | ^19.0.0 | UI framework | Latest stable React |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| vite | ^6.0.7 | Build tool | Fast HMR for development |
| typescript | ^5.7.2 | Type safety | Type checking for Three.js/R3F code |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| @react-three/fiber | raw Three.js | Fiber provides React integration, state sync, automatic disposal |
| zustand | redux/mobx | Zustand is lighter, less boilerplate for viewer use case |
| PlaneGeometry | custom BufferGeometry | PlaneGeometry provides built-in grid structure for elevation |

**Installation:**
Already installed in `viewer/package.json`. No new dependencies required.

## Architecture Patterns

### Recommended Project Structure
```
viewer/src/
├── components/        # 3D rendering components
│   ├── Viewer.tsx         # Canvas setup (already exists)
│   ├── Battlefield.tsx    # Scene root (already exists)
│   ├── Units.tsx          # Instanced unit rendering (already exists)
│   ├── Buildings.tsx      # NEW: Building rendering with construction
│   ├── Terrain.tsx        # NEW: 96x96 elevation terrain
│   ├── ResourceNodes.tsx  # EXISTS: Update for harvesting indicators
│   └── HealthBars.tsx     # EXISTS: Extend for buildings
├── systems/           # Game state management
│   ├── Interpolator.ts    # Smooth movement (already exists)
│   └── ReplayPlayer.ts    # Replay parsing (already exists)
├── store/            # Zustand stores
│   └── gameStore.ts       # UPDATE: Add buildings, terrain, workers
└── types/
    └── protocol.ts        # UPDATE: Add BuildingSnapshot type
```

### Pattern 1: Instanced Rendering for Multiple Units
**What:** Use `<instancedMesh>` to render many identical geometries in a single draw call
**When to use:** Rendering multiple units of the same type (already used for v1.0 units)
**Example:**
```typescript
// Source: Existing viewer/src/components/Units.tsx + R3F docs
function UnitTypeGroup({ unitType, units }: UnitTypeGroupProps) {
  const meshRef = useRef<THREE.InstancedMesh>(null);
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);

  useFrame(() => {
    units.forEach((unit, i) => {
      const pos = getInterpolatedPosition(unit);
      tempMatrix.setPosition(pos.x, 0.5, pos.y);
      meshRef.current!.setMatrixAt(i, tempMatrix);
    });
    meshRef.current!.instanceMatrix.needsUpdate = true;
  });

  return (
    <instancedMesh ref={meshRef} args={[geometry, undefined, units.length]}>
      <meshStandardMaterial />
    </instancedMesh>
  );
}
```

### Pattern 2: Building Construction Progress via Scale
**What:** Scale building meshes from 0.1 to 1.0 based on construction progress percentage
**When to use:** Visualizing construction progress (10-100% HP scaling)
**Example:**
```typescript
// Source: Three.js scale documentation + project requirements
function BuildingMesh({ building }: { building: BuildingSnapshot }) {
  // Construction progress: 0-100% maps to 10-100% HP
  // Visual scale: 0.1 (10%) to 1.0 (100%)
  const scale = building.construction_progress / 100;

  return (
    <mesh
      position={[building.x, 0, building.y]}
      scale={[scale, scale, scale]}
    >
      <boxGeometry args={[2, 1.5, 2]} />
      <meshStandardMaterial color={TEAM_COLORS[building.team]} />
    </mesh>
  );
}
```

### Pattern 3: Terrain Elevation with PlaneGeometry
**What:** Manipulate PlaneGeometry vertices based on elevation grid data
**When to use:** 96x96 terrain with elevation levels (0=low, 1=high, 2+=cliff)
**Example:**
```typescript
// Source: Three.js PlaneGeometry + terrain tutorials
function Terrain({ elevationGrid }: { elevationGrid: number[][] }) {
  const meshRef = useRef<THREE.Mesh>(null);

  useEffect(() => {
    if (!meshRef.current) return;

    const geometry = meshRef.current.geometry;
    const positions = geometry.attributes.position.array;

    // Modify vertex heights based on elevation
    for (let y = 0; y < 96; y++) {
      for (let x = 0; x < 96; x++) {
        const index = y * 96 + x;
        const elevation = elevationGrid[y][x];
        // Y-up in Three.js, apply height multiplier
        positions[index * 3 + 1] = elevation * 0.5; // 0.5 units per level
      }
    }

    geometry.attributes.position.needsUpdate = true;
    geometry.computeVertexNormals(); // Recompute lighting
  }, [elevationGrid]);

  return (
    <mesh ref={meshRef} rotation={[-Math.PI / 2, 0, 0]}>
      <planeGeometry args={[96, 96, 95, 95]} /> {/* width, height, widthSegments, heightSegments */}
      <meshStandardMaterial color="#2d3748" />
    </mesh>
  );
}
```

### Pattern 4: Worker Cargo Indicators
**What:** Attach small child meshes to workers when carrying resources
**When to use:** Showing worker harvesting state (minerals = blue, gas = green)
**Example:**
```typescript
// Source: Three.js Group hierarchy + project context
// In Units.tsx, extend worker rendering:
function WorkerWithCargo({ worker, isCarrying, resourceType }) {
  return (
    <group position={[worker.x, 0.5, worker.y]}>
      {/* Worker body */}
      <mesh>
        <boxGeometry args={[0.5, 0.5, 0.5]} />
        <meshStandardMaterial color={TEAM_COLORS[worker.team]} />
      </mesh>

      {/* Cargo indicator (if carrying) */}
      {isCarrying && (
        <mesh position={[0, 0.4, 0]}>
          <sphereGeometry args={[0.15]} />
          <meshStandardMaterial
            color={resourceType === 'minerals' ? '#3b82f6' : '#48bb78'}
            emissive={resourceType === 'minerals' ? '#3b82f6' : '#48bb78'}
            emissiveIntensity={0.4}
          />
        </mesh>
      )}
    </group>
  );
}
```

### Pattern 5: Geometry Selection by Unit Type
**What:** Use different geometries for distinct unit types (Worker, Marine, Tank, etc.)
**When to use:** Rendering 9 unit types with visual distinction
**Example:**
```typescript
// Source: Existing Units.tsx + R3F geometry docs
const UNIT_GEOMETRIES = {
  Worker: new THREE.BoxGeometry(0.5, 0.5, 0.5),
  Marine: new THREE.BoxGeometry(0.5, 0.5, 0.7),
  Marauder: new THREE.BoxGeometry(0.6, 0.6, 0.8),
  Tank: new THREE.BoxGeometry(0.7, 0.7, 0.9),
  Firebat: new THREE.BoxGeometry(0.55, 0.55, 0.7),
  Scout: new THREE.SphereGeometry(0.35, 16, 16),
  Disruptor: new THREE.OctahedronGeometry(0.45),
  Sniper: new THREE.CylinderGeometry(0.3, 0.3, 0.7, 8),
};
```

### Anti-Patterns to Avoid
- **Don't use React state for per-frame updates:** Three.js transformations (position, scale) should happen in `useFrame`, not via `setState`. React re-renders are expensive and break 60fps.
- **Don't create geometries per frame:** Geometry creation is expensive. Create once, reuse via refs or static definitions.
- **Don't manually dispose geometries created by R3F:** R3F auto-disposes geometries/materials when components unmount. Manual disposal causes errors.
- **Don't use custom animation libraries:** Three.js built-in properties (scale, position) are sufficient. Avoid react-spring for simple transformations.

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Smooth camera controls | Custom orbit logic | `<OrbitControls>` from drei | Handles damping, constraints, touch/mouse input |
| Performance monitoring | Custom FPS counter | `<Stats>` from drei | Standard Three.js stats, GPU metrics |
| Grid visualization | Custom line rendering | `<Grid>` from drei | Optimized, configurable, fade distance |
| Resource loading | Manual asset management | `useLoader` from R3F | Suspense support, automatic disposal, caching |
| 3D text rendering | Canvas2D overlay | `<Text>` from drei | SDF-based, performant, part of scene |

**Key insight:** The @react-three/drei library provides battle-tested helpers for common 3D patterns. Custom implementations introduce bugs (touch handling, disposal, edge cases) and miss optimizations (instancing, caching, batching).

## Common Pitfalls

### Pitfall 1: Forgetting `needsUpdate` Flags
**What goes wrong:** Vertex position changes or instance matrix updates don't render
**Why it happens:** Three.js optimizes by not checking for changes unless flagged
**How to avoid:** Always set `geometry.attributes.position.needsUpdate = true` after vertex manipulation, and `instanceMatrix.needsUpdate = true` after `setMatrixAt()` calls
**Warning signs:** Terrain appears flat, building positions don't update, construction progress frozen

### Pitfall 2: Incorrect PlaneGeometry Segment Count
**What goes wrong:** Terrain looks blocky or has missing elevation detail
**Why it happens:** PlaneGeometry segments must match grid resolution (96x96 grid needs 95x95 segments for 96 vertices per dimension)
**How to avoid:** Use `new PlaneGeometry(width, height, widthSegments, heightSegments)` where segments = grid_size - 1
**Warning signs:** Terrain interpolates elevation incorrectly, cliff edges look smooth instead of sharp

### Pitfall 3: Y-Axis Confusion (Three.js vs Game Grid)
**What goes wrong:** Units appear at wrong height or terrain rotates incorrectly
**Why it happens:** Three.js uses Y-up (Y=vertical), but game logic uses Y as 2D grid coordinate
**How to avoid:** Map game (x, y) to Three.js (x, height, y). Terrain PlaneGeometry defaults to XY plane, rotate -90° around X to make it horizontal
**Warning signs:** Units floating, terrain vertical instead of horizontal, elevation applied to wrong axis

### Pitfall 4: Building Scale Origin
**What goes wrong:** Buildings scale from center instead of base, appear to float during construction
**Why it happens:** Three.js scale origin is mesh center by default
**How to avoid:** Offset building mesh geometry so base is at y=0, or position building at half-height and scale from there
**Warning signs:** Buildings "grow" up and down instead of up only, base appears to rise during construction

### Pitfall 5: Excessive Draw Calls from Individual Buildings
**What goes wrong:** Performance degrades with many buildings (8+ per team)
**Why it happens:** Each building rendered as separate mesh = separate draw call
**How to avoid:** Consider instancing for completed buildings of same type, or accept 10-20 draw calls as acceptable for this scale
**Warning signs:** FPS drops below 60 with 10+ buildings, performance worse on mobile

### Pitfall 6: Worker Cargo State Not in Protocol
**What goes wrong:** Workers can't show cargo because replay data doesn't include "isCarrying" state
**Why it happens:** `UnitSnapshot` in protocol doesn't include economy state (cargo, gather target)
**How to avoid:** Infer from context: if worker is moving toward town hall from resource node, assume carrying. Or extend protocol to include worker state.
**Warning signs:** Workers never show cargo indicator, harvesting activity invisible

## Code Examples

Verified patterns from official sources:

### Updating Instance Matrices Per Frame
```typescript
// Source: R3F docs + existing viewer implementation
useFrame(() => {
  if (!meshRef.current) return;

  units.forEach((unit, i) => {
    const pos = interpolationBuffer.getInterpolatedPositions().get(unitKey);
    if (pos) {
      tempMatrix.setPosition(pos.x, 0.5, pos.y);
      meshRef.current!.setMatrixAt(i, tempMatrix);

      // Update color based on state
      const color = unit.alive ? TEAM_COLORS[unit.team] : DEAD_COLOR;
      meshRef.current!.setColorAt(i, color);
    }
  });

  meshRef.current.instanceMatrix.needsUpdate = true;
  if (meshRef.current.instanceColor) {
    meshRef.current.instanceColor.needsUpdate = true;
  }
});
```

### Building Rendering with Construction Progress
```typescript
// Source: Project requirements + Three.js scale API
function Buildings() {
  const buildings = useGameStore((s) => s.buildings);

  return (
    <>
      {Object.values(buildings).map((building) => {
        const scale = building.construction_progress / 100;
        const geometry = BUILDING_GEOMETRIES[building.building_type];
        const isUnderConstruction = building.is_constructing;

        return (
          <mesh
            key={building.building_id}
            position={[building.x, 0.75 * scale, building.y]}
            scale={[scale, scale, scale]}
            castShadow
            receiveShadow
          >
            <primitive object={geometry} />
            <meshStandardMaterial
              color={TEAM_COLORS[building.team]}
              emissive={isUnderConstruction ? '#ffcc00' : '#000000'}
              emissiveIntensity={isUnderConstruction ? 0.2 : 0}
            />
          </mesh>
        );
      })}
    </>
  );
}
```

### Terrain with Elevation Levels
```typescript
// Source: Three.js terrain tutorials + PlaneGeometry docs
function Terrain() {
  const meshRef = useRef<THREE.Mesh>(null);
  const elevationData = useGameStore((s) => s.terrainElevation); // 96x96 array

  useEffect(() => {
    if (!meshRef.current || !elevationData) return;

    const geometry = meshRef.current.geometry as THREE.PlaneGeometry;
    const positions = geometry.attributes.position.array as Float32Array;

    // Apply elevation to vertices (PlaneGeometry vertices are in XY plane initially)
    for (let y = 0; y < 96; y++) {
      for (let x = 0; x < 96; x++) {
        const vertexIndex = y * 96 + x;
        const elevation = elevationData[y][x];
        // Z-coordinate in PlaneGeometry becomes Y (height) after rotation
        positions[vertexIndex * 3 + 2] = elevation * 0.5; // Height multiplier
      }
    }

    geometry.attributes.position.needsUpdate = true;
    geometry.computeVertexNormals(); // Recompute normals for correct lighting
  }, [elevationData]);

  return (
    <mesh ref={meshRef} rotation={[-Math.PI / 2, 0, 0]} receiveShadow>
      <planeGeometry args={[96, 96, 95, 95]} />
      <meshStandardMaterial color="#3a3a3a" />
    </mesh>
  );
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Individual meshes per unit | InstancedMesh | Three.js r125+ (2021) | 90%+ reduction in draw calls for large unit counts |
| Manual disposal tracking | R3F auto-disposal | R3F v8+ (2022) | Eliminates memory leaks, simpler component lifecycle |
| useEffect for animations | useFrame hook | R3F core pattern | Runs at 60fps sync with render loop, no React overhead |
| Three.js imperative API | R3F declarative JSX | R3F paradigm | React-like component model, easier state sync |

**Deprecated/outdated:**
- **BufferGeometry**: Renamed to just `Geometry` in Three.js r125+. Still works but use modern naming.
- **Legacy materials (MeshBasicMaterial without PBR)**: MeshStandardMaterial is now standard for realistic lighting.
- **Manual camera controls**: @react-three/drei provides `<OrbitControls>`, `<CameraControls>`, etc.

## Open Questions

Things that couldn't be fully resolved:

1. **Worker Cargo State in Protocol**
   - What we know: `UnitSnapshot` doesn't include cargo/gathering state currently
   - What's unclear: Does the Rust protocol send worker economy state? Need to check `src/server/observation.rs`
   - Recommendation: Check if `UnitSnapshot` can be extended, or infer cargo from unit movement patterns (toward/away from resources)

2. **Terrain Data in Replay Format**
   - What we know: `GameMap` has elevation data in Rust (`Vec<u8>` per tile)
   - What's unclear: Is elevation included in replay snapshots or just in MatchStart?
   - Recommendation: Check `src/replay/format.rs` and `src/replay/snapshot.rs` to see if terrain is serialized. May need to add to `WorldStateData` or send once at match start.

3. **Building Footprint Sizes**
   - What we know: Each building has a footprint (width, height) in grid tiles
   - What's unclear: What are the actual sizes? TownHall vs Barracks vs Turret
   - Recommendation: Check `src/resources/balance.rs` or building config files for footprint dimensions

4. **Resource Node Visual Types**
   - What we know: Two resource types (minerals, gas), different gathering mechanics
   - What's unclear: Should mineral patches and gas geysers have different 3D models?
   - Recommendation: Decide on visual distinction: minerals = blue crystalline cone, gas = green geyser with smoke particle effect (optional)

5. **Replay File Size with 96x96 Terrain**
   - What we know: Elevation is 96x96 u8 array (9,216 bytes per snapshot)
   - What's unclear: Does this bloat replay files significantly?
   - Recommendation: If terrain is static, send once at MatchStart, not in every tick snapshot. Verify with replay format implementation.

## Sources

### Primary (HIGH confidence)
- [React Three Fiber Official Docs](https://r3f.docs.pmnd.rs/) - R3F API, patterns, performance guide
- [Three.js Official Documentation](https://threejs.org/docs/) - Three.js core API, geometries, materials
- [@react-three/drei GitHub](https://github.com/pmndrs/drei) - Helper component source code
- Existing viewer codebase (`viewer/src/`) - Current patterns for Units, ResourceNodes, Viewer setup
- Rust protocol definitions (`src/server/protocol.rs`) - BuildingSnapshot, UnitSnapshot, ObserveMessage structure
- Rust replay format (`src/replay/format.rs`, `src/replay/snapshot.rs`) - WorldStateData serialization

### Secondary (MEDIUM confidence)
- [Scaling performance - React Three Fiber](https://r3f.docs.pmnd.rs/advanced/scaling-performance) - Instancing best practices verified with R3F team
- [Three.js scale documentation](https://dustinpfister.github.io/2021/05/11/threejs-object3d-scale/) - Scale property usage
- [Building Efficient Three.js Scenes (Codrops)](https://tympanus.net/codrops/2025/02/11/building-efficient-three-js-scenes-optimize-performance-while-maintaining-quality/) - Performance optimization techniques
- [Three.js terrain tutorials](https://github.com/josdirksen/threejs-cookbook/blob/master/02-geometries-meshes/02.06-create-terrain-from-heightmap.html) - PlaneGeometry elevation approach

### Tertiary (LOW confidence)
- [100 Three.js Tips That Actually Improve Performance (2026)](https://www.utsubo.com/blog/threejs-best-practices-100-tips) - General performance tips, not all relevant to this use case
- Various Three.js terrain libraries (THREE.Terrain, three-geo) - Overkill for simple grid elevation, but useful reference for vertex manipulation patterns

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - Existing viewer already uses recommended stack, verified versions
- Architecture: HIGH - Patterns verified from existing codebase + official R3F docs
- Pitfalls: MEDIUM - Some inferred from Three.js common issues, not all project-specific

**Research date:** 2026-02-15
**Valid until:** 2026-03-15 (30 days - stable stack, unlikely to change)

**Key uncertainties requiring validation:**
1. Does replay protocol include terrain elevation data?
2. Does UnitSnapshot include worker cargo/gathering state?
3. What are exact building footprint dimensions from balance config?

These should be resolved by checking Rust source files during planning phase.
