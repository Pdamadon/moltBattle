# Phase 38: Fog of War Visuals - Research

**Researched:** 2026-02-23
**Domain:** Three.js terrain shader overlay + unit visibility filtering (viewer-only)
**Confidence:** HIGH

## Summary

Phase 38 is a **viewer-only** feature. The server-side fog-of-war infrastructure is fully in place from Phase 36: `visibility_grid` is a flat `Vec<u8>` (96x96, row-major, 0=hidden/1=visible) included in every `Observe` message for team perspectives, and empty for full-view (team=255). Enemy units/buildings are already server-filtered before reaching the viewer. The viewer TypeScript type `ObserveMessage.visibility_grid?: number[]` is already declared in `protocol.ts`.

This phase has two concrete deliverables:
1. **Terrain fog overlay** -- darken terrain tiles outside the team's visibility grid using a `THREE.DataTexture` fed into the existing CSM fragment shader on `Terrain.tsx`
2. **Unit filtering by visibility** -- when the viewer has a visibility grid (team perspective), additionally filter out enemy units whose grid cell is hidden (currently handled server-side for live, but needs client handling for correctness with interpolation edge cases)

The established approach is: create a 96x96 single-channel `DataTexture` from the `visibility_grid` array, pass it as a `sampler2D` uniform to the terrain's CustomShaderMaterial fragment shader, sample it using world-position UVs, and multiply `csm_DiffuseColor.rgb` by a darkening factor. For unit hiding, the server already fog-filters entities, so the viewer's responsibility is limited to: (a) storing the grid in gameStore, (b) using it for any client-side edge-case filtering, and (c) ensuring full-view perspective shows everything.

**Primary recommendation:** Use `THREE.RedFormat` + `THREE.UnsignedByteType` for the DataTexture (single channel, 1 byte per cell). Use `NearestFilter` for crisp tile boundaries (no soft edges -- two-tier fog MVP). Extend `gameStore` with a `visibilityGrid: number[]` field. Modify the existing terrain fragment shader to sample the fog texture and darken hidden cells. No new libraries needed.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| three | ^0.171.0 | DataTexture, RedFormat, UnsignedByteType, NearestFilter | Already in project. DataTexture is the standard way to pass grid data to shaders |
| three-custom-shader-material | ^6.4.0 | CSM extending MeshStandardMaterial with fog uniform | Already used by Terrain.tsx. Supports arbitrary uniforms including sampler2D |
| zustand | ^5.0.2 | State management for visibility_grid | Already used for all viewer state |

### Supporting
No additional libraries needed. This phase uses only what's already installed.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| DataTexture (server grid) | Client-side grid reconstruction from unit positions + vision radii | Would require vision radius data in snapshots, more complex, could diverge from server fog. Server grid is authoritative and simpler. |
| RedFormat DataTexture | RGBAFormat DataTexture | RGBA wastes 3 bytes per cell (4x bandwidth). RedFormat is sufficient for 0/1 visibility data. |
| NearestFilter | LinearFilter | LinearFilter gives soft edges between visible/hidden cells. Nice visually but not MVP (two-tier fog). Could be a quick follow-up. |
| Separate fog mesh overlay | Shader uniform on existing terrain | Separate mesh adds z-fighting risk and doubles draw calls. Shader uniform is cleaner. |

**Installation:**
```bash
# No new packages needed
```

## Architecture Patterns

### Recommended Data Flow
```
Server (observation.rs)
  |
  | visibility_grid: Vec<u8> (flat 96x96, row-major: index = y * 96 + x)
  v
WebSocket / Replay
  |
  | ObserveMessage.visibility_grid?: number[]
  v
gameStore.updateFromObservation()
  |
  | stores: visibilityGrid: number[]
  v
Terrain.tsx (reads gameStore.visibilityGrid)
  |
  | creates/updates DataTexture(Uint8Array, 96, 96, RedFormat, UnsignedByteType)
  | passes as uniform { uFogTexture: { value: dataTexture } }
  v
CSM Fragment Shader
  |
  | samples: float vis = texture2D(uFogTexture, worldUV).r;
  | applies: csm_DiffuseColor.rgb *= mix(fogDarkness, 1.0, vis);
  v
Darkened terrain where visibility_grid[cell] == 0
```

### Pattern 1: DataTexture from Visibility Grid
**What:** Create a single-channel GPU texture from the flat visibility array
**When to use:** Every time a new observation arrives with a non-empty visibility_grid
**Example:**
```typescript
// In Terrain.tsx or a dedicated fog manager
import * as THREE from 'three';

// Create once (useMemo or useRef)
const fogData = new Uint8Array(96 * 96); // initialized to 255 (all visible)
fogData.fill(255);
const fogTexture = new THREE.DataTexture(
  fogData,
  96, 96,
  THREE.RedFormat,
  THREE.UnsignedByteType
);
fogTexture.minFilter = THREE.NearestFilter;
fogTexture.magFilter = THREE.NearestFilter;
fogTexture.wrapS = THREE.ClampToEdgeWrapping;
fogTexture.wrapT = THREE.ClampToEdgeWrapping;
fogTexture.needsUpdate = true;

// Update each tick (in useEffect or useFrame reacting to visibilityGrid change)
function updateFogTexture(visibilityGrid: number[]) {
  if (visibilityGrid.length === 0) {
    // Full view -- all visible
    fogData.fill(255);
  } else {
    for (let i = 0; i < visibilityGrid.length; i++) {
      fogData[i] = visibilityGrid[i] * 255; // 0 -> 0 (black), 1 -> 255 (white)
    }
  }
  fogTexture.needsUpdate = true;
}
```

### Pattern 2: CSM Fragment Shader Fog Sampling
**What:** Sample the fog DataTexture in the existing terrain fragment shader
**When to use:** Applied to every terrain fragment
**Example:**
```glsl
// Add to existing terrainFragmentShader in Terrain.tsx
uniform sampler2D uFogTexture;

void main() {
  // ... existing noise, edge fade, resource tint code ...

  // Fog of war darkening
  // vWorldPos is in world coordinates [0, 96] range
  // DataTexture UV needs [0, 1] range
  vec2 fogUV = vWorldPos / 96.0;
  float visibility = texture2D(uFogTexture, fogUV).r;

  // Darken hidden cells: 0.0 = fully dark, 1.0 = fully visible
  // Mix toward a dark color for hidden areas
  float fogDarkness = 0.15; // hidden areas at 15% brightness
  float fogFactor = mix(fogDarkness, 1.0, visibility);
  csm_DiffuseColor.rgb *= fogFactor;
}
```

### Pattern 3: Store Visibility Grid in gameStore
**What:** Extend gameStore to capture and expose the visibility_grid from observations
**When to use:** Added to the existing updateFromObservation flow
**Example:**
```typescript
// In gameStore.ts
interface GameState {
  // ... existing fields ...
  visibilityGrid: number[]; // flat 96x96, empty = all visible
}

// In updateFromObservation:
set({
  // ... existing state updates ...
  visibilityGrid: obs.visibility_grid || [],
});
```

### Pattern 4: Empty Grid = Full View Convention
**What:** When visibility_grid is empty (length 0), treat everything as visible
**When to use:** Observer/spectator perspective (team=255) and backward compat
**Example:**
```typescript
// Consuming code should always check:
const isFullView = visibilityGrid.length === 0;
// If isFullView: skip fog overlay, show all units
// If !isFullView: apply fog texture, filter units by grid
```

### Anti-Patterns to Avoid
- **Reconstructing visibility client-side from unit positions + vision radii:** The server grid is authoritative. Client reconstruction will diverge (different rounding, missing building vision, smoke effects, etc). Always use the server-provided grid.
- **Creating a new DataTexture every frame:** DataTexture creation allocates GPU memory. Create once, update the underlying `Uint8Array` and set `needsUpdate = true`.
- **Using LuminanceFormat for DataTexture:** Deprecated in recent Three.js versions (r136+). Use `THREE.RedFormat` instead. In GLSL, sample with `.r` component.
- **Putting fog logic in a separate overlay mesh:** Z-fighting with the terrain. Instead, extend the existing terrain CSM shader with a fog uniform.
- **Storing DataTexture in React state:** Causes re-renders on every tick. Store the texture in `useRef` and update it imperatively.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Grid-to-texture conversion | Custom WebGL texture upload | THREE.DataTexture + needsUpdate | Three.js handles format conversion, GPU upload, and mipmap generation |
| World-to-UV mapping | Complex coordinate math | `vWorldPos / 96.0` in GLSL | The terrain mesh is positioned at (48, 0, 48) with 96x96 world units. The vertex shader already computes `vWorldPos` in world space. Division by 96 gives normalized UV. |
| Texture filtering/smoothing | Manual kernel blur in shader | THREE.LinearFilter on DataTexture | GPU hardware bilinear filtering does this for free. Use NearestFilter for crisp MVP, switch to LinearFilter for soft edges later. |
| Enemy unit fog filtering | Client-side position-vs-grid checks for unit hiding | Server-side fog filtering (already implemented) | The server's `build_observation()` already excludes enemy units outside fog. The viewer just needs to not add extra ones. |

**Key insight:** The server already does the hard work (fog computation, entity filtering). The viewer's job is purely cosmetic: darken terrain and trust the server's entity list.

## Common Pitfalls

### Pitfall 1: DataTexture UV Orientation Mismatch
**What goes wrong:** The fog overlay appears flipped or rotated relative to the actual visibility
**Why it happens:** The visibility_grid uses row-major order (`index = y * 96 + x`) but the terrain mesh is rotated `-PI/2` around X. The vertex shader computes `vWorldPos = worldPos.xz` which maps to `(worldX, worldZ)` in Three.js coordinates. The DataTexture UV must match this mapping exactly.
**How to avoid:** Use `fogUV = vWorldPos / 96.0` in the fragment shader. The `vWorldPos` already accounts for the mesh rotation. Test with a known visibility pattern (e.g., reveal only one quadrant) to verify orientation.
**Warning signs:** Fog appears where units can see, or visible areas are fogged.

### Pitfall 2: DataTexture Not Updating on GPU
**What goes wrong:** Fog overlay doesn't change when visibility changes
**Why it happens:** Forgetting to set `fogTexture.needsUpdate = true` after modifying the underlying `Uint8Array`. Three.js only uploads texture data to GPU when needsUpdate is true.
**How to avoid:** Always set `needsUpdate = true` after writing to the data array. Use a pattern like `useEffect(() => { updateData(); texture.needsUpdate = true; }, [visibilityGrid])`.
**Warning signs:** Fog stays static even when units move and visibility changes.

### Pitfall 3: Full-View Shows Fog
**What goes wrong:** When viewing as observer (perspective='full'), terrain is still darkened
**Why it happens:** Full-view observations have empty visibility_grid. If the shader defaults to "all hidden" instead of "all visible", the terrain goes black.
**How to avoid:** Initialize the fog DataTexture data to 255 (all visible). When `visibilityGrid.length === 0`, fill with 255. The convention is: empty grid = everything visible.
**Warning signs:** Observer mode shows a black/dark map.

### Pitfall 4: React State Triggers Re-renders on Every Tick
**What goes wrong:** Performance degrades because the fog texture update causes component re-renders
**Why it happens:** Storing the DataTexture or visibility grid in React state triggers reconciliation on every observation update (10Hz).
**How to avoid:** Store the `THREE.DataTexture` in a `useRef`, not React state. Update the underlying `Uint8Array` imperatively. Use `useGameStore` subscription with a selector that only triggers re-render when the grid reference changes, or better, use `useFrame` to read the store directly without React subscription.
**Warning signs:** Frame rate drops when fog is enabled.

### Pitfall 5: Fog Uniform Not Declared in CSM Shader
**What goes wrong:** Shader compilation error or fog has no effect
**Why it happens:** CSM requires uniforms to be declared both in the JavaScript `uniforms` object AND in the GLSL shader code. Missing either side silently fails.
**How to avoid:** Add `uniform sampler2D uFogTexture;` to the fragment shader string, and add `uFogTexture: { value: fogTexture }` to the uniforms object.
**Warning signs:** Console WebGL errors about undeclared uniforms, or shader compiles but fog has no visual effect.

### Pitfall 6: LuminanceFormat Deprecated in Modern Three.js
**What goes wrong:** WebGL warnings in console, texture may not render correctly
**Why it happens:** Three.js r136+ deprecated LuminanceFormat for WebGL2. The format still exists but produces console warnings and may fail on some drivers.
**How to avoid:** Use `THREE.RedFormat` with `THREE.UnsignedByteType`. In GLSL, sample with `.r` (not `.a` or `.rgb`). The green and blue channels will be 0, alpha will be 1.
**Warning signs:** Console warning "THREE.WebGLRenderer: ... LuminanceFormat is no longer supported" or black/missing texture.

## Code Examples

### Complete Terrain.tsx Fog Integration
```typescript
// Source: Verified against existing Terrain.tsx and Three.js DataTexture docs

// 1. Create fog texture (once, at module level or in useMemo)
const fogData = new Uint8Array(96 * 96);
fogData.fill(255); // Default: all visible

const fogTexture = new THREE.DataTexture(
  fogData,
  96, 96,
  THREE.RedFormat,
  THREE.UnsignedByteType
);
fogTexture.minFilter = THREE.NearestFilter;
fogTexture.magFilter = THREE.NearestFilter;
fogTexture.needsUpdate = true;

// 2. Add to uniforms (merge with existing terrainUniforms)
const fogUniforms = {
  uFogTexture: { value: fogTexture },
};

// 3. Fragment shader addition (append to existing terrainFragmentShader)
const fogGLSL = /* glsl */ `
  uniform sampler2D uFogTexture;

  // In main(), after existing noise/edge/resource code:
  vec2 fogUV = vWorldPos / 96.0;
  float visibility = texture2D(uFogTexture, fogUV).r;
  float fogFactor = mix(0.15, 1.0, visibility);
  csm_DiffuseColor.rgb *= fogFactor;
`;

// 4. Update fog data when visibilityGrid changes (in useEffect or useFrame)
function syncFogTexture(visibilityGrid: number[]) {
  if (visibilityGrid.length === 0) {
    fogData.fill(255); // Full view: all visible
  } else {
    for (let i = 0; i < Math.min(visibilityGrid.length, fogData.length); i++) {
      fogData[i] = visibilityGrid[i] * 255;
    }
  }
  fogTexture.needsUpdate = true;
}
```

### gameStore Extension
```typescript
// Source: Existing gameStore.ts pattern

// Add to GameState interface:
visibilityGrid: number[]; // flat 96x96 array from server, empty = all visible

// Add to initialState:
visibilityGrid: [],

// Add to updateFromObservation:
set({
  // ... existing fields ...
  visibilityGrid: obs.visibility_grid || [],
});
```

### Perspective-Aware Fog Toggle
```typescript
// Source: Existing FogOfWar.tsx and viewerStore.ts patterns

// When perspective is 'full', fog should be disabled regardless of grid data.
// When perspective is 'team_0' or 'team_1', fog should be active.
// The server handles this: full perspective sends empty grid.
// But for replay mode (which may not have grid data), viewer should also check:

const perspective = useViewerStore((s) => s.perspective);
const visibilityGrid = useGameStore((s) => s.visibilityGrid);

const fogActive = perspective !== 'full' && visibilityGrid.length > 0;
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| LuminanceFormat for single-channel textures | RedFormat (THREE.RedFormat) | Three.js r136 (2022) | LuminanceFormat deprecated. Use RedFormat + sample .r in GLSL |
| Separate fog overlay mesh | Shader uniform on existing material | N/A (always better) | Avoids z-fighting, fewer draw calls |
| Client-reconstructed visibility | Server-provided visibility_grid | Phase 36 (this project) | Authoritative, simpler, accounts for smoke/abilities |

**Deprecated/outdated:**
- `THREE.LuminanceFormat`: Produces WebGL warnings in Three.js r136+. Use `THREE.RedFormat` instead.
- Custom overlay plane approach: Z-fighting issues. Use shader uniform instead.

## Key Codebase Facts

### Already Implemented (Phase 36)
- `ObserveMessage` in Rust includes `visibility_grid: Vec<u8>` with `#[serde(default)]` (empty default)
- `build_observation()` in `observation.rs` computes the grid: `team_grid.as_u8_vec()` for team views, `vec![]` for full-view
- TypeScript `ObserveMessage` type has `visibility_grid?: number[]`
- Server already fog-filters units and buildings in `build_observation()`
- Grid format: row-major, `index = y * width + x`, values 0 (hidden) or 1 (visible), size = 96 * 96 = 9,216 elements

### NOT Yet Implemented (Phase 38 Scope)
- `gameStore.ts` does NOT store `visibility_grid` from observations (it's received but discarded)
- `Terrain.tsx` has no fog uniform or fog shader code
- No DataTexture exists in the viewer
- No fog darkening visual effect
- Minimap does not show fog (out of scope per requirements, but easy follow-up)

### Terrain Shader Architecture
- `Terrain.tsx` uses `CustomShaderMaterial` (CSM) extending `MeshStandardMaterial`
- Vertex shader computes `vWorldPos = worldPos.xz` (world X and Z coordinates)
- Fragment shader modifies `csm_DiffuseColor.rgb` for noise, edge fade, and resource tints
- Uniforms passed via `uniforms` prop as `{ name: { value: x } }` objects
- Mesh is at position `[48, 0, 48]`, rotated `-PI/2` on X, `PlaneGeometry(96, 96, 95, 95)`
- Vertex colors define terrain type (green for grass, brown for walls, lighter green for high ground)

### Viewer Perspective System
- `viewerStore.perspective`: `'full' | 'team_0' | 'team_1'`
- Live mode: perspective change triggers WebSocket reconnect with new team parameter
- Replay mode: currently shows full view only (no per-team replay data)
- `FogOfWar.tsx` is currently just a toggle button (no 3D visual component)
- `SelectionCircles.tsx` already filters by perspective (pattern to follow)

### Unit Visibility
- Units in `ObserveMessage.units` are already server-filtered by fog
- The viewer renders all units it receives (no client-side fog check needed for units in live mode)
- For team perspective: server sends only own-team units + fog-visible enemy units
- For full perspective: server sends all units, empty visibility_grid
- `Units.tsx` uses `useGameStore(s => s.units)` -- units already filtered at source

## Open Questions

1. **Replay fog support**
   - What we know: Replays currently use team=255 (full view). Replay snapshots don't include per-team visibility_grid.
   - What's unclear: Whether Phase 38 should add replay fog support or explicitly defer it.
   - Recommendation: **Defer.** Requirements say "out of scope: Replay fog support." The viewer should show fog only when `visibilityGrid.length > 0`, which naturally excludes replays.

2. **Minimap fog overlay**
   - What we know: The Minimap component (`Minimap.tsx`) renders on a 2D canvas. It could draw a semi-transparent dark overlay for hidden cells.
   - What's unclear: Whether this is in Phase 38 scope.
   - Recommendation: **Not required** by VIS-06/VIS-07 success criteria. Easy follow-up: use the same `visibilityGrid` data to draw dark rectangles on the minimap canvas.

3. **Soft edges vs crisp boundaries**
   - What we know: NearestFilter gives crisp tile boundaries. LinearFilter gives soft gradients.
   - What's unclear: Which looks better for this game's art style.
   - Recommendation: Start with `NearestFilter` (crisp, matches the tile-based map). The switch to `LinearFilter` is a one-line change if soft edges are preferred later.

4. **Fog color/tint**
   - What we know: Requirements say "visually darkened." The prior research suggested ~20% brightness + slight blue tint.
   - What's unclear: Exact aesthetic.
   - Recommendation: Start with simple multiplicative darkening to 15% brightness (no tint). Easy to adjust the float constant and optionally add a blue tint later:
     ```glsl
     csm_DiffuseColor.rgb = mix(vec3(0.02, 0.03, 0.06), csm_DiffuseColor.rgb, visibility);
     ```

5. **Interpolation edge cases for unit visibility**
   - What we know: STATE.md mentions "Viewer interpolation needs max-distance threshold for fog-filtered observations."
   - What's unclear: The exact scenario this refers to.
   - Recommendation: This likely means: when a unit teleports into view (was fog-hidden, now visible), the interpolator shouldn't lerp from its old hidden position. The existing interpolation code already handles new units appearing by snapping to target position (no `fromData` = use `toData` directly). **No additional work needed** for Phase 38 MVP. The server's entity filtering already handles the hard part.

## Sources

### Primary (HIGH confidence)
- `viewer/src/components/Terrain.tsx` -- existing CSM shader architecture, vertex shader providing `vWorldPos`, fragment shader using `csm_DiffuseColor`
- `viewer/src/store/gameStore.ts` -- existing state management pattern, `updateFromObservation()` function
- `viewer/src/types/protocol.ts` -- `ObserveMessage.visibility_grid?: number[]` already declared
- `src/server/observation.rs` -- `build_observation()` with `visibility_grid` computation, `team_grid.as_u8_vec()`
- `src/resources/visibility.rs` -- `VisibilityGrid.as_u8_vec()` returns flat `Vec<u8>` row-major
- `src/server/protocol.rs` -- `visibility_grid: Vec<u8>` with `#[serde(default)]` in Observe variant
- Three.js DataTexture docs -- constructor, RedFormat, UnsignedByteType
- [THREE-CustomShaderMaterial GitHub](https://github.com/FarazzShaikh/THREE-CustomShaderMaterial) -- uniform passing, CSM output variables

### Secondary (MEDIUM confidence)
- [Three.js Forum: DataTexture in shader materials](https://discourse.threejs.org/t/using-datatextures-in-shader-materials/23171) -- DataTexture creation patterns, format selection
- [Three.js Forum: DataTexture for world data](https://discourse.threejs.org/t/using-datatexture-to-pass-world-data-into-a-shader/83114) -- world-to-UV mapping pattern
- [Three.js Forum: Fog of War for games](https://discourse.threejs.org/t/fog-of-war-for-games/7988) -- general fog-of-war approach validation

### Tertiary (LOW confidence)
- [LuminanceFormat deprecation issue #23824](https://github.com/mrdoob/three.js/issues/23824) -- confirms LuminanceFormat is broken in r136+, RedFormat is the replacement

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- no new libraries, all pieces already in place
- Architecture: HIGH -- pattern is well-understood (DataTexture + CSM uniform + shader sampling), validated against existing Terrain.tsx shader
- Pitfalls: HIGH -- identified from real Three.js issues (LuminanceFormat deprecation, UV orientation, needsUpdate)
- Code examples: HIGH -- derived from existing codebase patterns and verified Three.js API

**Research date:** 2026-02-23
**Valid until:** 2026-04-23 (stable domain, no fast-moving dependencies)
