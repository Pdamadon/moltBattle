# Architecture Patterns: v4.0 Visual Overhaul, VP/CP Removal, Auto-Export

**Domain:** Three.js viewer visual overhaul, Rust server dead code removal, replay auto-export
**Researched:** 2026-02-20
**Confidence:** HIGH (verified against existing codebase + official library docs)

## Executive Summary

v4.0 touches three architectural domains that are largely independent but share data contract boundaries. The viewer visual overhaul restructures how Three.js materials, shaders, lighting, and post-processing are organized in the React Three Fiber app. The server VP/CP removal strips dead systems and components from the Bevy ECS while preserving backward compatibility for existing replay files and protocol consumers. Auto-export JSON replays hooks into the match lifecycle orchestrator to eliminate the manual CLI step.

**Key finding:** The viewer is architecturally well-structured for a visual overhaul. It already uses InstancedMesh for units (good), Zustand for state (good), and component separation for scene elements (good). The main gap is: all materials are inline `<meshStandardMaterial />` with no shared material system, no post-processing pipeline, and no custom shaders. The overhaul adds these layers without restructuring the component hierarchy.

**Key finding:** VP/CP removal is straightforward because VP is already vestigial -- `WinReason::VpThreshold` is marked as "Legacy -- no longer triggered (kept for replay compat)" in `game_state.rs`. The primary win condition is already Elimination. Removal requires careful serde handling in snapshot deserialization for old replays.

## Recommended Architecture

### Overall Architecture (After v4.0)

```
Viewer (TypeScript/React)
  Canvas (R3F)
    Lighting (dedicated component)
    Battlefield
      Terrain (custom shader material)
      MineralPatches (shared emissive material)
      Buildings (instanced, team-colored material)
      Units (instanced, custom shader material per type)
      ResourceNodes (shared material)
      HealthBars (Html overlay, unchanged)
      ProductionIndicators (Html overlay, unchanged)
    EffectComposer (post-processing)
      Bloom
      ToneMapping
    OrbitControls

Server (Rust/Bevy ECS)
  Systems: 24 -> 22 (capture_system and vp_generation_system removed)
  Components: ControlPoint removed, ResourceNode preserved
  Resources: MatchState.vp/owned_objectives zeroed but kept in struct
  Protocol: control_points/vp fields emit empty/zero (backward compat)
  Replay: snapshot deserialization uses #[serde(default)] for removed fields
  Auto-export: orchestrator.run() writes JSON alongside .mbreplay
```

### Component Boundaries

| Component | Responsibility | Communicates With |
|-----------|---------------|-------------------|
| `Viewer.tsx` | Canvas, lighting, camera, post-processing | Battlefield, EffectComposer |
| `Battlefield.tsx` | Scene graph root for game entities | All entity components |
| `Units.tsx` | Instanced rendering of all unit types | gameStore (positions), materials lib |
| `Buildings.tsx` | Per-building mesh rendering | gameStore (building state), materials lib |
| `Terrain.tsx` | Ground plane with custom shader | None (static after init) |
| `materials/` (NEW) | Shared material definitions | All renderable components |
| `shaders/` (NEW) | GLSL shader source files | materials/ |
| `MatchOrchestrator` (Rust) | Match lifecycle, auto-export trigger | ReplayRecorder, JSON exporter |
| `observation.rs` (Rust) | Protocol message construction | Reads from ECS world |
| `snapshot.rs` (Rust) | Replay snapshot serialization | WorldStateData (serde) |

### Data Flow

**Viewer rendering pipeline (current):**
```
gameStore.units -> Units.tsx -> InstancedMesh(meshStandardMaterial) -> WebGL
```

**Viewer rendering pipeline (v4.0):**
```
gameStore.units -> Units.tsx -> InstancedMesh(unitShaderMaterial) -> WebGL
                                                                      |
                                                              EffectComposer
                                                                      |
                                                            Bloom + ToneMapping
                                                                      |
                                                                   Screen
```

**Auto-export data flow:**
```
MatchOrchestrator.run()
  -> match ends
  -> ReplayRecorder.finish() -> .mbreplay file (existing)
  -> export_replay_to_json() -> .json file (NEW: automatic)
```

## Pattern 1: Material Library for Reusability

### What
Centralize material definitions into a `viewer/src/materials/` directory with shared, memoized material instances. Replace inline `<meshStandardMaterial />` declarations with imported material references.

### Why
Currently every component creates its own materials inline. This causes:
- Duplicate material objects on the GPU (8 unit types each create their own `meshStandardMaterial`)
- No consistent visual language (team colors defined in 4 different files)
- Impossible to add shader effects without touching every component
- No material reuse across component boundaries

### Structure

```
viewer/src/materials/
  index.ts           -- Re-exports all materials
  teamColors.ts      -- Canonical team color definitions
  unitMaterials.ts   -- Per-unit-type materials (MeshStandardMaterial or custom)
  buildingMaterials.ts  -- Building materials with construction state support
  terrainMaterial.ts    -- Custom shader material for terrain
  resourceMaterials.ts  -- Mineral, gas, resource node materials
```

### Implementation

```typescript
// materials/teamColors.ts
import * as THREE from 'three';

export const TEAM_COLORS = {
  0: new THREE.Color(0x3b82f6),  // Blue
  1: new THREE.Color(0xef4444),  // Red
} as const;

export const DEAD_COLOR = new THREE.Color(0x666666);

// materials/unitMaterials.ts
import * as THREE from 'three';

// Shared across all unit InstancedMesh instances
// One material per unit type allows per-type visual differentiation
export const unitMaterial = new THREE.MeshStandardMaterial({
  roughness: 0.4,
  metalness: 0.6,
  // Per-instance color set via instanceColor attribute
});

// For emissive glow on special units (Disruptor, energy units)
export const emissiveUnitMaterial = new THREE.MeshStandardMaterial({
  roughness: 0.3,
  metalness: 0.7,
  emissive: new THREE.Color(0x6366f1),
  emissiveIntensity: 0.5,
});
```

### Migration Path
1. Create `materials/teamColors.ts` -- extract team color constants from Units.tsx, Buildings.tsx, ControlPoints.tsx, ResourceNodes.tsx
2. Create `materials/unitMaterials.ts` -- replace inline `<meshStandardMaterial />` in Units.tsx
3. Create `materials/buildingMaterials.ts` -- replace inline materials in Buildings.tsx
4. Create `materials/resourceMaterials.ts` -- replace inline materials in MineralPatches.tsx, ResourceNodes.tsx
5. Each component imports from materials/ instead of defining inline

### Performance Consideration
Shared material instances mean the GPU uploads one material object that multiple meshes reference. This is already partially happening with InstancedMesh (which shares material across instances), but currently each UnitTypeGroup creates a new `meshStandardMaterial` on render. Memoized materials fix this.

## Pattern 2: Post-Processing Pipeline

### What
Add `@react-three/postprocessing` EffectComposer with Bloom and ToneMapping effects to the existing Canvas without disrupting the current render pipeline.

### Why
The viewer currently renders with flat lighting and no post-processing effects. Adding bloom creates visual feedback for:
- Emissive mineral patches (already have emissiveIntensity but no bloom to amplify it)
- Construction glow on buildings (yellow emissive during construction)
- Combat effects (damage, abilities) in future iterations
- Overall scene polish (tone mapping for better color)

### Integration Point

Post-processing wraps around existing scene content inside the Canvas. It does NOT require restructuring any existing components.

```typescript
// Viewer.tsx (modified)
import { EffectComposer, Bloom, ToneMapping } from '@react-three/postprocessing';
import { ToneMappingMode } from 'postprocessing';

export default function Viewer() {
  return (
    <Canvas camera={{ position: [48, 70, 85], fov: 50 }} shadows>
      {/* Lighting -- extracted to dedicated section */}
      <SceneLighting />

      {/* Grid overlay (unchanged) */}
      <Grid ... />

      {/* Game entities (unchanged) */}
      <Battlefield />

      {/* Post-processing (NEW) */}
      <EffectComposer>
        <Bloom
          luminanceThreshold={1}    // Only bloom materials with color > 1.0
          luminanceSmoothing={0.9}
          intensity={0.5}
          mipmapBlur
        />
        <ToneMapping mode={ToneMappingMode.ACES_FILMIC} />
      </EffectComposer>

      {/* Camera controls (unchanged) */}
      <OrbitControls ... />
    </Canvas>
  );
}
```

### How Bloom Is Selective

Bloom with `luminanceThreshold={1}` is selective by default. Only materials with color values exceeding 1.0 (HDR range) will glow. This is controlled per-material by setting `emissiveIntensity > 1` on materials that should bloom:

```typescript
// Mineral patches glow
<meshStandardMaterial
  color="#60a5fa"
  emissive="#3b82f6"
  emissiveIntensity={2.0}   // > 1.0 = will bloom
/>

// Buildings during construction glow
<meshStandardMaterial
  emissive="#fbbf24"
  emissiveIntensity={isConstructing ? 2.0 : 0}
/>

// Normal units do NOT glow
<meshStandardMaterial
  roughness={0.4}
  metalness={0.6}
  // No emissive or emissiveIntensity < 1 = no bloom
/>
```

### Package Requirements

```bash
npm install @react-three/postprocessing postprocessing
```

Current Three.js version is `^0.171.0`. `@react-three/postprocessing` v3.x is compatible with Three.js r150+. Version pinning recommended:

```json
"@react-three/postprocessing": "^3.0.0",
"postprocessing": "^6.37.0"
```

### Performance Impact
EffectComposer adds one additional render pass. With Bloom using `mipmapBlur`, the performance cost is approximately 1-2ms per frame at 1080p. For a scene with ~100 entities (most instanced), this is negligible. The `flat` prop on Canvas should be removed when adding tone mapping (they conflict).

## Pattern 3: Lighting Architecture

### What
Extract lighting into a dedicated component and enhance from the current basic setup (ambient + single directional) to a more polished configuration.

### Current State

```typescript
// Viewer.tsx (current)
<ambientLight intensity={0.6} />
<directionalLight
  position={[60, 80, 60]}
  intensity={0.8}
  castShadow
  shadow-mapSize-width={2048}
  shadow-mapSize-height={2048}
/>
```

### Recommended Architecture

```typescript
// components/SceneLighting.tsx (NEW)
export default function SceneLighting() {
  return (
    <>
      {/* Ambient fill -- slightly blue for depth */}
      <ambientLight intensity={0.3} color="#b4c6e7" />

      {/* Primary directional -- warm sun */}
      <directionalLight
        position={[60, 80, 40]}
        intensity={1.2}
        color="#fff5e6"
        castShadow
        shadow-mapSize-width={2048}
        shadow-mapSize-height={2048}
        shadow-camera-left={-60}
        shadow-camera-right={60}
        shadow-camera-top={60}
        shadow-camera-bottom={-60}
        shadow-bias={-0.001}
      />

      {/* Fill light from opposite side -- cool blue */}
      <directionalLight
        position={[-40, 40, -30]}
        intensity={0.3}
        color="#7aa2d6"
      />

      {/* Rim/back light for unit silhouettes */}
      <directionalLight
        position={[0, 20, -60]}
        intensity={0.2}
        color="#ffffff"
      />
    </>
  );
}
```

### Rationale
- Three-point lighting (key, fill, rim) creates depth and visual separation between units and terrain
- Warm key + cool fill creates natural color contrast
- Shadow bias prevents shadow acne on terrain plane
- Ambient reduced from 0.6 to 0.3 (post-processing tone mapping compensates)
- `flat` prop removed from Canvas to enable proper tone mapping

## Pattern 4: Scene Graph for 100+ Entity Performance

### What
Maintain the existing instanced rendering pattern for units while ensuring new visual features do not create per-entity draw calls.

### Current Performance Profile

The viewer already uses good patterns:
- **Units:** InstancedMesh per unit type (8 instances max, ~22 units total = 8 draw calls)
- **Buildings:** Individual meshes per building (up to ~20 buildings = 20 draw calls)
- **Terrain:** Single PlaneGeometry (1 draw call)
- **Mineral patches:** Individual meshes (36 = 36 draw calls)
- **Health bars:** Html overlay via drei (DOM, not WebGL)

**Total draw calls estimate:** ~70 (well under the 200-300 performance budget for 60fps)

### Optimization Opportunities for v4.0

**Buildings -- switch to InstancedMesh:**
Currently Buildings.tsx renders each building as an individual `<mesh>`. With 8 building types and up to 20+ buildings per team, this could reach 40+ draw calls. Switch to instanced rendering grouped by building type (same pattern as Units.tsx):

```typescript
// Buildings.tsx (v4.0 pattern)
function BuildingTypeGroup({ buildingType, buildings }) {
  const meshRef = useRef<THREE.InstancedMesh>(null);
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);

  useFrame(() => {
    buildings.forEach((building, i) => {
      tempMatrix.makeScale(1, building.construction_progress / 100, 1);
      tempMatrix.setPosition(centerX, heightOffset, centerY);
      meshRef.current.setMatrixAt(i, tempMatrix);
      meshRef.current.setColorAt(i, teamColor);
    });
    meshRef.current.instanceMatrix.needsUpdate = true;
  });

  return (
    <instancedMesh ref={meshRef} args={[geometry, material, buildings.length]}>
      {/* material from materials/ library */}
    </instancedMesh>
  );
}
```

**Mineral patches -- switch to InstancedMesh:**
36 identical cone meshes can be one instanced draw call. Static positions mean instance matrix only needs to be set once on mount, not per frame.

### Draw Call Budget (v4.0)

| Entity Type | Current | v4.0 | Draw Calls |
|-------------|---------|------|-----------|
| Terrain | Mesh | Mesh | 1 |
| Grid | Mesh | Mesh | 1 |
| Units (8 types) | Instanced | Instanced | 8 |
| Buildings (8 types) | Individual | Instanced | 8 |
| Mineral patches | Individual | Instanced | 1 |
| Gas geysers | Individual | Instanced | 1 |
| Resource nodes | Individual | Individual | ~4 |
| Health bars | DOM overlay | DOM overlay | 0 |
| Post-processing | n/a | EffectComposer | +1 pass |
| **Total** | **~70** | **~25** | **Significant reduction** |

## Pattern 5: Removing VP/ControlPoints from Bevy ECS

### What
Remove the capture_system, vp_generation_system, ControlPoint component, and related event types from the server while maintaining backward compatibility for:
1. Existing `.mbreplay` files (binary, postcard-serialized)
2. Existing JSON replay exports
3. Protocol messages consumed by viewer and agents

### Removal Scope

**Files to delete entirely:**
- `src/systems/objectives.rs` -- capture_system, vp_generation_system, spawn_control_points

**Components to remove:**
- `src/components/objective.rs` -- Remove `ControlPoint` struct (keep `ResourceNode`, `Channeling`)

**Types to remove from active use (keep for serde compat):**
- `src/types/event.rs` -- Keep `ObjectiveCaptured`, `ObjectiveNeutralized`, `CaptureProgressChanged` enum variants but they will never be emitted
- `src/resources/game_state.rs` -- Keep `WinReason::VpThreshold` variant (already marked legacy)

### Serde Backward Compatibility Strategy

**The critical constraint:** `WorldStateData` in `snapshot.rs` includes `control_points: Vec<ControlPointData>`. Old replays have serialized control point data. If we remove `ControlPointData` from the struct, deserialization of old replays will fail.

**Pattern: Keep struct, emit empty:**

```rust
// snapshot.rs -- KEEP the struct for deserialization
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ControlPointData {
    pub id: u8,
    pub position: (usize, usize),
    pub owner: Option<u8>,
    pub capture_progress: i32,
    pub vp_accumulator: u32,
}

// WorldStateData -- KEEP the field
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldStateData {
    pub tick: u64,
    pub match_state: MatchStateData,
    pub units: Vec<UnitStateData>,
    pub control_points: Vec<ControlPointData>,  // Always empty in v4.0+
    pub resource_nodes: Vec<ResourceNodeData>,
}

// serialize_world_state -- CHANGE: skip the ControlPoint query
pub fn serialize_world_state(world: &mut World) -> WorldStateData {
    // ... units, match_state, resource_nodes as before ...

    WorldStateData {
        tick,
        match_state,
        units,
        control_points: vec![],  // Always empty now
        resource_nodes,
    }
}
```

**Why this works:**
- Old replays with `control_points: [...]` deserialize fine (struct still exists)
- New replays with `control_points: []` serialize fine (empty vec is valid)
- postcard handles Vec length naturally (0-length = no bytes for elements)
- No version flag needed in the replay format

### MatchState Backward Compatibility

```rust
// game_state.rs
#[derive(Resource, Debug, Clone)]
pub struct MatchState {
    pub phase: MatchPhase,
    pub vp: [u32; 2],                    // KEEP: zeroed, used for TimeLimit tiebreaker display
    pub winner: Option<u8>,
    pub win_reason: Option<WinReason>,
    pub owned_objectives: [u8; 2],       // KEEP: always [0, 0], serde compat
}
```

**vp field**: Keep but always `[0, 0]`. The `check_time_limit_with_tiebreaker` function uses resource value tiebreaker, not VP. The VP field is still sent in protocol `MatchEnd.final_vp` and replay metadata. Changing it to `[0, 0]` is correct behavior since no VP is generated.

**owned_objectives field**: Keep but always `[0, 0]`. Same rationale.

### Protocol Backward Compatibility

```rust
// protocol.rs ServerMessage::Observe
Observe {
    // ...existing fields...
    control_points: Vec<ControlPointSnapshot>,  // KEEP: always empty vec
    vp: [u32; 2],                               // KEEP: always [0, 0]
    // ...
}
```

**Viewer impact:**
- `gameStore.ts` still has `controlPoints` and `vp` fields -- they receive empty/zero values
- `ControlPoints.tsx` renders nothing when `controlPoints` is empty (already handles this)
- `Scoreboard.tsx` shows `vp: [0, 0]` -- remove VP display in v4.0 viewer update

**Agent impact:**
- Agents receive `control_points: []` and `vp: [0, 0]` -- benign
- No agent code change required (empty arrays are valid)

### System Ordering After Removal

**Current (24 systems, 2 add_systems blocks):**
```rust
schedule.add_systems((
    fog_system,
    chase_target_system.after(fog_system),
    movement_system.after(chase_target_system),
    combat_system.after(movement_system),
    unit_vs_building_combat_system.after(combat_system),
    death_system.after(unit_vs_building_combat_system),
    capture_system.after(death_system),              // REMOVE
    vp_generation_system.after(capture_system),      // REMOVE
    channeling_system.after(vp_generation_system),   // FIX: .after(death_system)
    resource_respawn_system.after(channeling_system),
    buff_tick_system.after(resource_respawn_system),
    cooldown_tick_system.after(buff_tick_system),
));
```

**After removal (22 systems):**
```rust
schedule.add_systems((
    fog_system,
    chase_target_system.after(fog_system),
    movement_system.after(chase_target_system),
    combat_system.after(movement_system),
    unit_vs_building_combat_system.after(combat_system),
    death_system.after(unit_vs_building_combat_system),
    channeling_system.after(death_system),           // Chain reconnected
    resource_respawn_system.after(channeling_system),
    buff_tick_system.after(resource_respawn_system),
    cooldown_tick_system.after(buff_tick_system),
));
```

**Critical:** The `.after()` chain must be reconnected. `channeling_system` currently depends on `vp_generation_system` which depends on `capture_system` which depends on `death_system`. After removal, `channeling_system.after(death_system)` closes the gap.

### Event Type Cleanup

In `src/types/event.rs`, the following variants reference objectives:
- `CaptureProgressChanged` (LOD0)
- `ObjectiveCaptured` (LOD1)
- `ObjectiveNeutralized` (LOD1)
- `VpMilestone` (LOD2)

**Keep all variants in the enum.** They are `#[derive(Serialize, Deserialize)]` and removing them would break deserialization of old event logs. They simply will never be emitted by new code.

In `observation.rs`, remove the match arms that handle `ObjectiveCaptured` and `ObjectiveNeutralized` in the event filtering, or leave them as unreachable dead code (compiler will warn but not error since match is non-exhaustive via `_ => false`).

### Observation Builder Cleanup

In `src/server/observation.rs`, the control point query block:

```rust
// Query control points -- SIMPLIFY
let control_points: Vec<ControlPointSnapshot> = vec![];
// Remove the entire cp_query block
```

Remove the `use crate::components::objective::ControlPoint` import (keep ResourceNode, Channeling).

### CLI Export Cleanup

In `src/cli/export.rs`, the `ExportControlPoint` struct and conversion logic should produce empty arrays for new replays but still handle old replay data that contains control point snapshots. The existing code already handles this correctly since it reads from `world_data.control_points` which will be empty for new replays.

## Pattern 6: Auto-Export JSON Replays

### What
After a match completes and the `.mbreplay` binary is saved, automatically run the JSON export and save the `.json` file alongside it.

### Integration Point

The match lifecycle in `orchestrator.rs` already has the exact hook point:

```rust
// orchestrator.rs, MatchOrchestrator::run(), lines 164-178
// Finish recording and save replay file
if let Some(recorder) = self.recorder.take() {
    match recorder.finish(self.sim.world_mut()) {
        Ok(Some(path)) => {
            tracing::info!("Replay saved to {:?}", path);
            // NEW: Auto-export JSON
            let json_path = path.with_extension("json");
            match crate::cli::export::export_replay_to_json_file(&path, &json_path) {
                Ok(()) => tracing::info!("JSON replay exported to {:?}", json_path),
                Err(e) => tracing::error!("Failed to export JSON replay: {}", e),
            }
        }
        Ok(None) => { /* no path, no auto-export */ }
        Err(e) => tracing::error!("Failed to save replay: {}", e);
    }
}
```

### Required Change to export.rs

Currently `export_replay_to_json` writes to stdout. Add a file-output variant:

```rust
// cli/export.rs
/// Export replay file to JSON file on disk
pub fn export_replay_to_json_file(
    replay_path: &Path,
    output_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let replay = ReplayFile::load(replay_path)?;
    let export = build_export(&replay)?;
    let file = std::fs::File::create(output_path)?;
    serde_json::to_writer(file, &export)?;
    Ok(())
}

/// Export replay file to JSON on stdout (existing behavior)
pub fn export_replay_to_json(path: &Path) -> Result<(), Box<dyn Error>> {
    let replay = ReplayFile::load(path)?;
    let export = build_export(&replay)?;
    serde_json::to_writer_pretty(std::io::stdout(), &export)?;
    println!();
    Ok(())
}

/// Build export structure from replay (shared logic)
fn build_export(replay: &ReplayFile) -> Result<ReplayExport, Box<dyn Error>> {
    // ... existing conversion logic extracted here ...
}
```

### Export Format Update

The current export in `export.rs` has a bug in unit type mapping (maps to old v1.0 types):

```rust
// CURRENT (wrong for v2.0+)
let unit_type = match u.unit_type {
    0 => "tank",
    1 => "skirmisher",  // Wrong: should be "marine"
    2 => "disruptor",   // Wrong: should be "marauder"
    3 => "scout",       // Wrong: should be "tank"
    _ => "unknown",
};
```

The correct mapping matches `UnitStateData.unit_type` to the v2.0 unit type enum:

```rust
// CORRECT (v2.0+)
let unit_type = match u.unit_type {
    0 => "worker",
    1 => "marine",
    2 => "marauder",
    3 => "tank",
    4 => "firebat",
    5 => "scout",
    6 => "disruptor",
    7 => "sniper",
    _ => "unknown",
};
```

This must be fixed as part of auto-export, otherwise the viewer receives wrong unit types from exported JSON.

### Export Snapshot Enhancement for Buildings

The current `ExportSnapshot` struct does not include buildings. The viewer's `ReplayPlayer.ts` already handles `snapshot.buildings` as optional (`snapshot.buildings || []`). Add building export:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportSnapshot {
    tick: u64,
    units: Vec<ExportUnit>,
    control_points: Vec<ExportControlPoint>,  // Empty for v4.0+
    resource_nodes: Vec<ExportResourceNode>,
    vp: [u32; 2],                             // [0, 0] for v4.0+
    buildings: Vec<ExportBuilding>,           // NEW
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportBuilding {
    building_id: u16,
    building_type: String,
    x: usize,
    y: usize,
    hp: i32,
    max_hp: i32,
    team: u8,
    is_constructing: bool,
    construction_progress: u8,
}
```

**Note:** The snapshot `WorldStateData` does not currently include building data. This is a known limitation -- the snapshot system was designed pre-RTS expansion. For v4.0, building data could be added to `WorldStateData` (requires replay format version bump) OR building state could be reconstructed by replaying actions from the initial snapshot (complex). Recommend: add building data to `WorldStateData` and bump `CURRENT_FORMAT_VERSION` to 2, with loader supporting both v1 and v2.

## Anti-Patterns to Avoid

### Anti-Pattern 1: Shader Per Entity
**What:** Creating a custom ShaderMaterial instance for each unit/building
**Why bad:** Defeats instancing, causes hundreds of material compilations, kills performance
**Instead:** Use one shared material per entity type. Set per-instance variation via instanceColor or instanced buffer attributes. For custom shaders, use `drei`'s `shaderMaterial` helper which creates a single material class.

### Anti-Pattern 2: React State for Frame-Rate Updates
**What:** Using `useState` or Zustand state updates inside `useFrame` callbacks
**Why bad:** React re-renders are expensive (~16ms) and should not happen every frame. The current `HealthBars.tsx` already has this problem (calls `setInterpolatedUnits` inside `useFrame`).
**Instead:** Use `useRef` for per-frame mutable data. Only trigger React re-renders when game state changes (new Observe message), not every frame. Interpolation data should live in refs, not state.

### Anti-Pattern 3: Removing Serde Fields from Serialized Structs
**What:** Deleting fields from `ControlPointData`, `ControlPointSnapshot`, or `WorldStateData` to "clean up"
**Why bad:** Breaks deserialization of all existing replays. postcard is not self-describing -- it relies on field order and count matching exactly.
**Instead:** Keep fields in structs, emit empty/default values. Mark with comments as deprecated. Only remove after a replay format version bump with explicit migration.

### Anti-Pattern 4: Removing Enum Variants from Serde Enums
**What:** Removing `WinReason::VpThreshold`, `GameEvent::ObjectiveCaptured` etc. from enums
**Why bad:** serde(rename_all) and serde(tag) encode variant names/indices. Removing variants changes the deserialization mapping for all variants after the removed one (in tag-based enums, variant order matters for some formats).
**Instead:** Keep variants, add `#[allow(dead_code)]` if needed. They are never constructed but must remain for deserialization of old data.

### Anti-Pattern 5: Post-Processing Without Tone Mapping
**What:** Adding Bloom without ToneMapping
**Why bad:** HDR values above 1.0 (used to control bloom) will clip to white without tone mapping. Scene looks washed out.
**Instead:** Always pair Bloom with ToneMapping (ACES_FILMIC recommended). Remove `flat` prop from Canvas which forces linear color space and conflicts with tone mapping.

## Scalability Considerations

| Concern | Current (100 entities) | Future (200+ entities) |
|---------|----------------------|----------------------|
| Draw calls | ~70 (adequate) | ~25 with instancing (excellent) |
| GPU materials | ~20 duplicates | ~10 shared (material library) |
| DOM health bars | ~50 Html overlays | Performance risk at 200+; consider WebGL billboards |
| Shadow map | 2048x2048 (adequate) | May need 4096x4096 or CSM for larger maps |
| Post-processing | ~2ms (negligible) | ~3ms with more effects (still acceptable) |
| State updates | Every tick (10Hz) | Every tick (10Hz) -- Zustand batch updates help |

**Performance threshold to watch:** Html-based health bars (via drei `<Html>`) create DOM elements per entity. At 100 entities this is fine. At 200+ entities, consider switching to WebGL billboards rendered as textured quads in a single instanced draw call. This is a v5.0+ concern, not v4.0.

## Viewer Component Removal: ControlPoints.tsx

### What
Remove `ControlPoints.tsx` from the scene and clean up related state.

### Changes Required

1. **Delete** `viewer/src/components/ControlPoints.tsx`
2. **Modify** `viewer/src/components/Battlefield.tsx` -- Remove ControlPoints import and `<ControlPoints />`
3. **Modify** `viewer/src/store/gameStore.ts` -- Keep `controlPoints` field in state (protocol still sends it as empty), but it can be removed from the interface if we want to be aggressive. Safer: keep field, remove from UI.
4. **Modify** `viewer/src/types/protocol.ts` -- Keep `ControlPointSnapshot` interface (protocol backward compat), but mark deprecated
5. **Modify** `viewer/src/components/Scoreboard.tsx` -- Remove VP display. Show tick and winner only. The VP numbers will always be 0.
6. **Modify** `viewer/src/systems/ReplayPlayer.ts` -- Keep `control_points` handling for old replay compat (already handles `|| []`)

### Scoreboard Redesign

Replace VP-centric scoreboard with army/economy summary:

```typescript
// Current: "Team A: 150 VP | Tick 5432 | 230 VP: Team B"
// v4.0:   "Team A | Tick 5432 | Team B"
//         (VP display removed since it's always 0)
```

## Suggested Build Order

Based on dependency analysis:

```
Phase 1: Server VP/CP Removal (Rust)
  - Remove capture_system, vp_generation_system from tick.rs schedule
  - Delete systems/objectives.rs
  - Remove ControlPoint from components/objective.rs (keep ResourceNode)
  - Remove spawn_control_points call from setup
  - Fix system ordering chain (channeling_system.after(death_system))
  - Zero out vp/owned_objectives in MatchState
  - Empty control_points in observation builder
  - Keep all serde structs for backward compat
  - Run existing tests (fix expectations for empty CP data)
  Dependencies: None (standalone server change)
  Risk: LOW (VP already vestigial)

Phase 2: Auto-Export JSON Replays (Rust)
  - Refactor export.rs: extract build_export(), add export_replay_to_json_file()
  - Fix unit type mapping bug in export.rs
  - Hook auto-export into orchestrator.run() after replay save
  - Add building data to exports (from WorldStateData if available)
  Dependencies: Phase 1 (exports should reflect removed CP data)
  Risk: LOW (additive change to existing flow)

Phase 3: Viewer Dead Code Removal (TypeScript)
  - Delete ControlPoints.tsx
  - Remove from Battlefield.tsx
  - Update Scoreboard.tsx (remove VP display)
  - Clean up gameStore types (mark deprecated)
  Dependencies: Phase 1 (server sends empty CP data)
  Risk: LOW (removing unused UI)

Phase 4: Material Library (TypeScript)
  - Create materials/ directory with shared materials
  - Extract team colors, unit materials, building materials
  - Refactor Units.tsx to use shared materials
  - Refactor Buildings.tsx to use shared materials
  - Refactor MineralPatches.tsx, ResourceNodes.tsx
  Dependencies: None (refactor, no behavior change)
  Risk: LOW (pure refactor)

Phase 5: Lighting and Post-Processing (TypeScript)
  - Install @react-three/postprocessing
  - Extract SceneLighting component
  - Add EffectComposer with Bloom + ToneMapping
  - Remove `flat` prop from Canvas
  - Tune emissive values on materials for bloom
  Dependencies: Phase 4 (materials exist to tune emissive on)
  Risk: MEDIUM (visual changes, needs manual QA)

Phase 6: Instanced Buildings and Resources (TypeScript)
  - Refactor Buildings.tsx to use InstancedMesh pattern
  - Refactor MineralPatches.tsx to use InstancedMesh
  - Performance testing with full match replay
  Dependencies: Phase 4 (shared materials), Phase 5 (post-processing doesn't break instancing)
  Risk: MEDIUM (InstancedMesh + construction progress animation requires per-instance matrix updates)
```

**Phase ordering rationale:**
- Server changes (1-2) first because they are independent and unblock viewer cleanup
- Viewer dead code removal (3) before visual work to reduce surface area
- Material library (4) before post-processing (5) because bloom tuning requires materials to exist
- Instanced refactors (6) last because they are optimization, not visual change

## Research Sources

- [React Postprocessing Docs](https://docs.pmnd.rs/react-postprocessing) -- EffectComposer, Bloom, ToneMapping setup (HIGH confidence)
- [React Postprocessing Bloom](https://react-postprocessing.docs.pmnd.rs/effects/bloom) -- Selective bloom via material emissive (HIGH confidence)
- [React Three Fiber Performance](https://docs.pmnd.rs/react-three-fiber/advanced/scaling-performance) -- Instancing, useFrame patterns (HIGH confidence)
- [THREE-CustomShaderMaterial](https://github.com/FarazzShaikh/THREE-CustomShaderMaterial) -- Extending standard materials with custom shaders (MEDIUM confidence)
- [drei ShaderMaterial](https://drei.docs.pmnd.rs/shaders/shader-material) -- shaderMaterial helper for R3F (HIGH confidence)
- [Serde Field Attributes](https://serde.rs/field-attrs.html) -- #[serde(default)] for backward compat (HIGH confidence)
- [pmndrs/react-postprocessing GitHub](https://github.com/pmndrs/react-postprocessing) -- Package compatibility info (HIGH confidence)

---

*Architecture research completed: 2026-02-20*
*Verified against existing codebase at commit 5589af7*
*All file paths and code references verified against actual source*
