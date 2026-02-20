# Domain Pitfalls: v4.0 Viewer Visual Overhaul, VP/Control Point Removal, Auto-Export

**Domain:** Removing game mechanics from deterministic simulation, adding visual polish to Three.js RTS viewer, auto-exporting JSON replays
**Project:** MoltBots Battleground v4.0
**Context:** SUBSEQUENT MILESTONE -- Visual polish of existing Three.js viewer, removing VP/control points from Rust server, and auto-exporting JSON replays after every match
**Researched:** 2026-02-20
**Confidence:** HIGH (based on codebase analysis + Three.js/postcard documentation research)

## Executive Summary

This milestone combines three distinct risk domains: **removing established mechanics** from a deterministic engine with backward-compatible replays, **visual polish** to a Three.js/R3F viewer rendering 100+ entities at 60fps, and **auto-export** of replay files. Each domain has unique failure modes, but they intersect dangerously:

1. **Postcard deserialization breaks on field removal** -- Postcard is not self-describing. Removing `ControlPointData` from `WorldStateData` or `final_vp` from `ReplayMetadata` will make ALL existing v1.0-v3.0 replays unloadable unless the deserialization format is version-gated. This is the single highest-risk pitfall.

2. **HTML overlay health bars kill 60fps** -- The current `HealthBars.tsx` renders one `<Html>` component per alive entity using drei's `Html` overlay. With 100+ entities this creates 100+ DOM elements updated every frame via `useState` inside `useFrame`, which is a documented anti-pattern that will destroy frame rate during visual polish work.

3. **Shadow map misconfiguration tanks performance silently** -- The current shadow frustum covers 120x120 units (`-60` to `+60`) with a 2048x2048 shadow map. Adding more shadow-casting objects (particles, new visual effects) without tightening the frustum will cause shadow acne and peter-panning that look like bugs rather than configuration issues.

These pitfalls are all **preventable with specific techniques** documented below. The key theme: **test backward compatibility before removing anything, measure frame time before adding anything visual.**

---

## Critical Pitfalls

Mistakes that cause data loss, broken replays, or require rewrites.

### Pitfall 1: Postcard Deserialization Failure on Struct Field Removal

**What goes wrong:**
Postcard is a positional (non-self-describing) binary format. It deserializes fields by position, not by name. If you remove `control_points: Vec<ControlPointData>` from `WorldStateData` in `src/replay/snapshot.rs`, the byte stream from old replays will be parsed with the wrong field offsets. Every field after the removed one will deserialize from wrong bytes, producing corrupted data or a hard crash.

```rust
// CURRENT (v3.0) -- replay bytes are serialized in this field order
pub struct WorldStateData {
    pub tick: u64,
    pub match_state: MatchStateData,
    pub units: Vec<UnitStateData>,
    pub control_points: Vec<ControlPointData>,  // <-- removing this
    pub resource_nodes: Vec<ResourceNodeData>,
}

// BROKEN: If you simply delete control_points field
// Old replay bytes: [tick][match_state][units][control_points_bytes][resource_nodes]
// New struct expects: [tick][match_state][units][resource_nodes]
// Result: resource_nodes parses control_points bytes --> CRASH or corrupt data
```

**Why it happens:**
- Developer removes the field from the struct thinking serde handles it
- Tests pass because tests use current-version data, not old replay files
- The crash only surfaces when someone loads a v1.0-v3.0 replay after deployment
- Postcard does not support `#[serde(default)]` for missing fields the way JSON does

**Consequences:**
- ALL existing replays become unloadable (v1.0 through v3.0)
- If replays are shared/stored, this is permanent data loss
- Cannot be fixed retroactively without the old code to re-export
- Recovery requires maintaining two struct versions or migrating all stored replays

**Prevention:**
1. **Version-gated deserialization** -- Keep `CURRENT_FORMAT_VERSION` and increment it. In `ReplayFile::load()`, branch on version:
   ```rust
   match version {
       1 => {
           // Deserialize with V1WorldStateData (includes control_points)
           // Then convert to current WorldStateData, dropping control_points
       }
       2 => {
           // Deserialize with current WorldStateData (no control_points)
       }
   }
   ```
2. **Keep old struct definitions** -- Create `WorldStateDataV1` in a `legacy.rs` module. Never delete it.
3. **Golden replay test files** -- Store binary `.mbreplay` files from v1.0, v2.0, v3.0 in `tests/fixtures/`. Add integration test that loads each one successfully.
4. **Bump `CURRENT_FORMAT_VERSION` to 2** when writing new replays. Old replays stay at version 1, new replays use version 2.

**Detection:**
- Add CI test: `cargo test --test replay_compat` that loads every golden replay file
- If any load fails, the test catches it before merge
- Test both `ReplayFile::load()` AND `deserialize_world_state()` paths

**Recovery cost if missed:** HIGH -- 2-3 days to implement version-gated deserialization after the fact, plus potential data loss for any replays that users tried to load with the broken version.

**Which phase should address it:** FIRST phase of VP removal -- before any struct fields are deleted, create the legacy structs, version-gating logic, and golden test files.

---

### Pitfall 2: Removing VP Fields Breaks ReplayMetadata and MatchState Serialization

**What goes wrong:**
`ReplayMetadata` contains `final_vp: [u32; 2]` and `MatchStateData` contains `vp: [u32; 2]` and `owned_objectives: [u8; 2]`. These are serialized inside the replay binary. Simply removing them has the same positional-deserialization problem as Pitfall 1, but across multiple structs simultaneously.

Additionally, `WinReason::VpThreshold` (variant 0) is already annotated as "Legacy -- no longer triggered (kept for replay compat)" in `game_state.rs`. If you remove this enum variant, the numeric encoding of all subsequent variants shifts:
```rust
// CURRENT: VpThreshold=0, TimeLimit=1, Forfeit=2, Elimination=3, Surrender=4
// If you remove VpThreshold: TimeLimit becomes 0, Forfeit=1, Elimination=2, Surrender=3
// Old replays with reason=3 (Elimination) now deserialize as Surrender --> WRONG DATA
```

**Why it happens:**
- Enum variant ordering matters in postcard (and most binary formats)
- Developer sees "Legacy" comment and removes the variant
- Old replays now have wrong win reasons, wrong VP values, or crash

**Consequences:**
- Replays show wrong win conditions (Elimination showing as Surrender)
- Match history becomes unreliable
- Subtler than a crash -- may go unnoticed for weeks

**Prevention:**
1. **Never remove enum variants from serialized enums** -- Keep `VpThreshold` forever with `#[deprecated]` annotation
2. **For struct fields being removed from new replays, use `Option<T>` wrapping:**
   ```rust
   // In new format: make VP optional so new replays can omit it
   pub final_vp: Option<[u32; 2]>,  // None in v4.0+ replays
   ```
   But this STILL breaks postcard positional encoding for old replays. The version-gated approach from Pitfall 1 is the only safe path.
3. **For the live server protocol** (WebSocket JSON messages): JSON is self-describing, so removing fields from `ObserveMessage` is safe as long as the viewer uses optional access with defaults. The viewer already does this pattern in `ReplayPlayer.ts` line 196: `buildings: snapshot.buildings || []`

**Detection:**
- Unit test that serializes `WinReason::Elimination` and deserializes it, checking the value matches
- Golden replay test that verifies `winner` and `win_reason` fields of old replays

**Recovery cost if missed:** MEDIUM -- win reasons silently wrong is hard to detect; replays might look "mostly right" but have wrong metadata.

**Which phase should address it:** Same phase as Pitfall 1 -- these must be addressed together as a single backward-compat migration.

---

### Pitfall 3: useState Inside useFrame Causes React Re-renders at 60fps

**What goes wrong:**
The current `HealthBars.tsx` (line 21-62) calls `setInterpolatedUnits(updated)` inside `useFrame()`. This triggers a React re-render 60 times per second, which is a [documented anti-pattern](https://r3f.docs.pmnd.rs/advanced/pitfalls) in react-three-fiber. During visual overhaul work, adding more `<Html>` overlays (damage numbers, status effects, unit labels) will compound this problem exponentially.

```tsx
// CURRENT ANTI-PATTERN in HealthBars.tsx
useFrame(() => {
    // ...builds updated array...
    setInterpolatedUnits(updated);  // <-- triggers React re-render at 60fps
});
```

With 100+ entities, this means:
- 60 React re-renders per second
- Each re-render diffs 100+ `<Html>` DOM elements
- Each `<Html>` component does `updateWorldMatrix()` calls
- Result: 15-25fps instead of 60fps

**Why it happens:**
- Initial implementation with 10-20 entities worked fine
- Performance degrades gradually as entity count increases
- Developer adding visual effects copies the pattern from existing code
- The Three.js render loop and React's reconciler fight each other

**Consequences:**
- Viewer drops below 60fps during intense battles (many alive units)
- Adding ANY new visual overlay makes it worse
- Users with lower-end hardware see stuttering
- Fix requires restructuring the health bar system

**Prevention:**
1. **Use refs, not state, for per-frame updates** -- Store positions in a `useRef` and update DOM elements directly:
   ```tsx
   const containerRef = useRef<HTMLDivElement>(null);
   useFrame(() => {
       // Directly mutate DOM elements via refs, zero React re-renders
       containerRef.current?.children.forEach(...)
   });
   ```
2. **Pool HTML elements** -- Pre-allocate a fixed pool of DOM elements (e.g., 30 health bars) and bind them to the closest/most important entities. Not every entity needs a health bar visible at all times.
3. **Replace Html with billboard sprites** -- For simple elements like health bars, use a `Sprite` with a `CanvasTexture` instead of DOM elements. Draw the health bar on a 2D canvas, update the texture. Zero DOM overhead.
4. **Use drei's `Billboard` + `Text` sparingly** -- For text labels, drei's `Text` component renders via SDF in WebGL, avoiding DOM entirely.
5. **Distance-based culling** -- Only show health bars for entities within N units of camera center. At zoom levels showing the full map, individual health bars are illegible anyway.

**Detection:**
- Performance monitor (drei's `<Stats />` or `<Perf />`) showing >16ms frame time
- React DevTools Profiler showing `HealthBars` re-rendering every frame
- Chrome Performance tab showing "Recalculate Style" and "Layout" events at 60Hz

**Recovery cost if missed:** MEDIUM -- 1-2 days to restructure health bar rendering, but touches every visual overlay component.

**Which phase should address it:** BEFORE adding new visual effects. Fix the health bar anti-pattern first, then add particles/effects on a solid foundation.

---

## Moderate Pitfalls

Mistakes that cause performance regression, technical debt, or delayed timelines.

### Pitfall 4: Shadow Map Resolution vs Frustum Size Mismatch

**What goes wrong:**
The current `Viewer.tsx` configures a directional light with shadow frustum spanning 120 world units (-60 to +60) with a 2048x2048 shadow map. This gives ~17 pixels per world unit for shadows. Adding shadow-casting particles, effect meshes, or additional geometry without adjusting the shadow configuration causes:
- **Shadow acne** (self-shadowing artifacts) because shadow map texels are too large
- **Peter-panning** (shadows detached from objects) if bias is increased to fix acne
- **Performance regression** if shadow map is simply increased to 4096x4096 (4x GPU memory, 4x rendering cost)

```tsx
// CURRENT in Viewer.tsx
<directionalLight
    shadow-mapSize-width={2048}
    shadow-mapSize-height={2048}
    shadow-camera-left={-60}
    shadow-camera-right={60}     // 120 unit span
    shadow-camera-top={60}
    shadow-camera-bottom={-60}   // 120 unit span
/>
// Shadow texel density: 2048/120 = ~17 pixels per world unit
// A 0.5-unit-wide marine gets ~8.5 shadow pixels --> blocky shadows
```

**Why it happens:**
- Developer adds visual effects and notices shadows look bad on small objects
- Increases shadow map to 4096x4096 as "quick fix" without measuring GPU cost
- Or adjusts shadow bias, which fixes acne but causes peter-panning
- Neither addresses the root cause: frustum is too large for the shadow map resolution

**Prevention:**
1. **Use Cascaded Shadow Maps (CSM)** -- drei provides `<AccumulativeShadows>` or use `three-csm` for cascaded shadows that give high resolution near camera, lower resolution far away. Perfect for RTS top-down views.
2. **Tighten shadow frustum to visible area** -- The map is 96x96 but the camera view usually covers ~60x60. Dynamically adjust shadow camera bounds to match the camera's view frustum.
3. **Selective shadow casting** -- Not everything needs `castShadow`. Buildings and terrain: yes. Particles, health bars, small debris: no. Current code already does this well for units (`castShadow` on `instancedMesh`), but new visual additions must follow the same discipline.
4. **Shadow map budget** -- Set a hard rule: shadow map stays at 2048x2048. If shadows look bad, fix the frustum, not the resolution.
5. **Use `renderer.shadowMap.autoUpdate = false`** -- For an RTS where the light direction is fixed, only update shadow maps when entities move significantly (every 3-5 frames instead of every frame). This cuts shadow rendering cost by 60-80%.

**Detection:**
- Visual inspection: blocky shadows on unit edges, shadows floating above ground
- GPU profiler: shadow pass taking >4ms per frame
- `renderer.info.render.calls` increasing unexpectedly

**Recovery cost if missed:** LOW-MEDIUM -- Shadow configuration changes are localized, but visual artifacts may have been shipped to users.

**Which phase should address it:** During visual polish phase, before adding new visual effects. Establish the shadow strategy first.

---

### Pitfall 5: Particle Systems Cause Overdraw and Transparency Sorting Artifacts

**What goes wrong:**
Adding particle effects (explosions, projectile trails, death effects, capture auras) to the RTS viewer introduces transparency overdraw. Transparent particles cannot be depth-sorted correctly by Three.js's built-in sorting, causing visual artifacts where particles render in wrong order (background particles appearing in front of foreground ones).

Additionally, each transparent particle increases GPU fill rate usage. With 20+ simultaneous combat events producing particles, overdraw can exceed 10x (each pixel rendered 10+ times), dropping frame rate from 60fps to 20fps.

**Why it happens:**
- Developer adds particle effects that look great in isolation (1 explosion)
- In real gameplay, 20+ units fighting simultaneously creates 20+ particle emitters
- Three.js sorts transparent objects by distance to camera, but particles within a system are not individually sorted
- Additive blending hides sorting issues but doubles GPU fill rate
- No performance budget was set for particle count

**Prevention:**
1. **Set a hard particle budget** -- Maximum 500 active particles at any time. Use an object pool, oldest particles get recycled when budget is exceeded.
2. **Use additive blending for small particles** -- Additive blending (`THREE.AdditiveBlending`) is order-independent, eliminating sorting artifacts. Works well for glows, sparks, trails.
3. **Use instanced particles, not individual meshes** -- One `InstancedMesh` with a quad geometry and a particle texture. Update instance matrices per frame. This is what the current `Units.tsx` does correctly for unit rendering.
4. **Limit particle emitters per frame** -- Process max 5 new particle effects per frame. Queue excess effects for next frame. Users won't notice 16ms delay on explosion particles.
5. **Distance-based particle LOD** -- Full particles within 30 units of camera, reduced count at 30-60, none beyond 60. At full map zoom, individual particles are sub-pixel anyway.
6. **Avoid `depthWrite: false` + `depthTest: true` on large particles** -- This combination causes large transparent quads to overdraw everything behind them without being culled by depth buffer.

**Detection:**
- FPS counter drops during combat with many simultaneous engagements
- Visual artifacts: particles flickering or appearing in wrong order
- `renderer.info.render.triangles` spiking during combat

**Recovery cost if missed:** MEDIUM -- Particle system needs budget limits added retroactively, possible visual rework.

**Which phase should address it:** During particle effect implementation. Set budget before writing the first particle emitter.

---

### Pitfall 6: Viewer Component Restructuring Breaks Interpolation Pipeline

**What goes wrong:**
The current interpolation system (`Interpolator.ts`) is a singleton that expects `addSnapshot()` to be called from the WebSocket client, and `getInterpolatedPositions()` to be called from `useFrame()` in `Units.tsx` and `HealthBars.tsx`. During visual overhaul, restructuring components (splitting `Battlefield.tsx`, adding new entity layers, changing component hierarchy) can break the interpolation pipeline in subtle ways:

- New components calling `getInterpolatedPositions()` at different points in the frame cause stale data
- Removing/renaming the `Units` component breaks the interpolation consumer
- Adding a new rendering layer that needs interpolation but uses raw store data instead creates "jitter" where some entities interpolate smoothly and others snap between ticks

**Why it happens:**
- Interpolation is a cross-cutting concern consumed by multiple components
- The singleton pattern (`export const interpolationBuffer = new InterpolationBuffer()`) makes it invisible in the component tree
- New developers (or refactoring sessions) don't realize which components depend on interpolation vs direct store access
- The 150ms render delay is non-obvious and causes debugging confusion

**Prevention:**
1. **Document the interpolation contract** -- Add a comment block to `Interpolator.ts` listing all consumers. When adding a new entity rendering component, check if it needs interpolation.
2. **Create a `useInterpolatedPosition(entityKey)` hook** -- Centralize interpolation access into a custom hook that components call. This makes the dependency explicit:
   ```tsx
   function useInterpolatedPosition(key: string) {
       const posRef = useRef({ x: 0, y: 0 });
       useFrame(() => {
           const pos = interpolationBuffer.getInterpolatedPositions().get(key);
           if (pos) { posRef.current = pos; }
       });
       return posRef;
   }
   ```
3. **Never mix interpolated and non-interpolated rendering for the same entity type** -- If units use interpolation, ALL unit-related visuals (health bars, status effects, selection rings) must also use interpolation. Otherwise they lag behind by 150ms.
4. **Add a visual debugging mode** -- Toggle that shows interpolation state: raw position (red dot) vs interpolated position (green dot). Makes desync immediately visible during development.

**Detection:**
- Entities "snapping" between positions instead of smooth movement
- Health bars or labels offset from their units during movement
- 150ms lag between unit position and associated visual effects

**Recovery cost if missed:** LOW -- Once identified, fixing is straightforward (wire up interpolation), but the jitter bug can be hard to diagnose.

**Which phase should address it:** Before restructuring any components. Extract the `useInterpolatedPosition` hook first, then refactor components to use it.

---

### Pitfall 7: ControlPoints.tsx Removal Breaks Battlefield Component Tree

**What goes wrong:**
`ControlPoints.tsx` is imported and rendered in `Battlefield.tsx` (line 5, line 17). Simply deleting the file causes a build error. But the subtler issue is that the game store still has `controlPoints` state, the protocol still has `ControlPointSnapshot`, and the replay format still includes control point data. A partial removal that deletes the viewer component but leaves stale types/state creates confusion about whether control points still exist in the system.

Additionally, the `Scoreboard.tsx` component likely references VP display. The `ObserveMessage` protocol still sends `control_points` and `vp` fields from the server. The `gameStore.ts` maintains `controlPoints` and `vp` state. This is a distributed removal across 10+ files in two languages.

**Why it happens:**
- Developer removes the visible component but forgets the state, types, and protocol fields
- OR developer removes everything and breaks backward compatibility with old replays/spectators
- The removal touches Rust server, TypeScript viewer, protocol types, store state, and replay export

**Prevention:**
1. **Create a removal checklist** before deleting anything:
   - [ ] `viewer/src/components/ControlPoints.tsx` -- delete
   - [ ] `viewer/src/components/Battlefield.tsx` -- remove import and `<ControlPoints />`
   - [ ] `viewer/src/store/gameStore.ts` -- keep `controlPoints` and `vp` state (needed for replay compat)
   - [ ] `viewer/src/types/protocol.ts` -- keep `ControlPointSnapshot` type (needed for replay compat)
   - [ ] `src/systems/objectives.rs` -- remove `capture_system`, `vp_generation_system`, `spawn_control_points`
   - [ ] `src/simulation/tick.rs` -- remove objective systems from schedule
   - [ ] `src/components/objective.rs` -- keep `ControlPoint` struct for replay deserialization
   - [ ] `src/replay/snapshot.rs` -- keep `ControlPointData` in legacy struct
   - [ ] `src/resources/game_state.rs` -- keep `vp` and `owned_objectives` fields for replay compat
   - [ ] `src/cli/export.rs` -- keep `ExportControlPoint` for old replay export
   - [ ] `src/server/observation.rs` -- stop sending control point data for new matches
   - [ ] `src/server/protocol.rs` -- keep `control_points` in protocol (can be empty array)
2. **Phase the removal:**
   - Phase A: Stop spawning control points in new matches, send empty array
   - Phase B: Remove viewer rendering component
   - Phase C: Remove simulation systems from tick schedule
   - Phase D: Clean up dead code, keeping only backward-compat structs

**Detection:**
- Compilation errors (obvious)
- Old replay loading fails (test catches this)
- Viewer shows stale control point data or crashes on missing component

**Recovery cost if missed:** LOW if caught at compile time, HIGH if backward compat is broken.

**Which phase should address it:** VP removal phase. Use the checklist approach.

---

### Pitfall 8: Auto-Export Disk Space Exhaustion

**What goes wrong:**
Auto-exporting a JSON replay after every match can consume significant disk space. The current binary replay format uses zstd compression (level 3). A typical match (12000 ticks, 22 units, 100 snapshots) produces a compressed `.mbreplay` file of roughly 50-200KB. The JSON export (`export.rs`) produces uncompressed JSON with `serde_json::to_writer_pretty`, which is 10-50x larger (2-10MB per replay).

If the server runs continuous automated matches (e.g., ladder games, AI training), auto-exporting produces:
- 100 matches/day * 5MB = 500MB/day
- 3000 matches/month = 15GB/month
- No cleanup mechanism = disk fills up

**Why it happens:**
- Auto-export is enabled by default with no size limit or rotation
- JSON pretty-printing adds whitespace (2-3x overhead vs compact JSON)
- No compression on JSON output
- No maximum file count or age-based cleanup

**Prevention:**
1. **Use compact JSON** -- `serde_json::to_writer()` instead of `to_writer_pretty()`. Saves 40-60% size.
2. **Optional gzip compression** -- `.json.gz` output reduces size by 90%+. Viewer can load gzipped JSON natively via `fetch()` with `Content-Encoding: gzip`.
3. **Replay retention policy** -- Configure max replay count (e.g., keep last 100) or max age (e.g., keep 7 days). Implement as a cleanup pass after each export.
4. **Export only binary, not JSON** -- Auto-export the `.mbreplay` binary (already compressed). JSON export stays a manual CLI command (`moltbots replay-export`). The viewer can be taught to load binary format directly via WASM or a server-side conversion endpoint.
5. **Configurable auto-export** -- CLI flag `--auto-export=none|binary|json` with default `binary`. Let users opt into JSON only when needed.
6. **Size monitoring** -- Log file sizes after export. Alert if single file exceeds 10MB or replay directory exceeds 1GB.

**Detection:**
- Disk usage growing linearly with match count
- `du -sh replays/` showing unexpected size
- Server failing with "no space left on device" after extended operation

**Recovery cost if missed:** LOW -- Add cleanup logic retroactively, delete old files. No data corruption risk.

**Which phase should address it:** Auto-export implementation phase. Include retention policy from day 1.

---

### Pitfall 9: Instanced Mesh Shadow Rendering Artifacts

**What goes wrong:**
The current `Units.tsx` uses `InstancedMesh` with `castShadow` and `receiveShadow` (line 77-78). Three.js has a [known issue](https://github.com/mrdoob/three.js/issues/17656) where InstancedMesh shadows render incorrectly -- sometimes only showing shadows for the first instance, or shadows appearing at the origin instead of at each instance's position.

During visual polish, if the developer adds custom materials (e.g., team-colored shaders, outline effects, glow materials), the shadow rendering requires `customDepthMaterial` and `customDistanceMaterial` to be set on the InstancedMesh. Missing these causes shadows to disappear or render incorrectly.

**Why it happens:**
- Three.js shadow system uses depth/distance materials internally
- Custom materials override the defaults but don't automatically include instancing support
- The shadow looks correct for regular `Mesh` but breaks for `InstancedMesh`
- Testing shadows requires specific camera angles; bugs may not be visible from default camera position

**Prevention:**
1. **Test shadows from multiple camera angles** -- Add a "shadow debug" camera position that looks along the ground plane where shadow artifacts are most visible.
2. **When adding custom materials to InstancedMesh, always set custom depth/distance materials:**
   ```tsx
   const customDepthMaterial = new THREE.MeshDepthMaterial({
       depthPacking: THREE.RGBADepthPacking,
   });
   customDepthMaterial.onBeforeCompile = (shader) => {
       // Add instancing support to depth material
   };
   meshRef.current.customDepthMaterial = customDepthMaterial;
   ```
3. **Use `meshStandardMaterial` for shadow-casting objects** -- The built-in standard material has instancing support for shadows. Custom shaders need explicit instancing support.
4. **Consider disabling shadows on InstancedMesh for small units** -- At RTS zoom levels, individual unit shadows are barely visible. Building shadows (regular Mesh) provide sufficient grounding.

**Detection:**
- Shadows appearing only for first instance in group
- Shadow "blob" at world origin instead of at entity positions
- Shadows disappearing when custom materials are applied

**Recovery cost if missed:** LOW -- Material configuration fix, but debugging the root cause can take hours if unfamiliar with Three.js shadow internals.

**Which phase should address it:** Visual polish phase, when adding custom materials or effects to units.

---

## Minor Pitfalls

Mistakes that cause annoyance or cosmetic issues but are fixable without major rework.

### Pitfall 10: Export Unit Type Mapping Out of Sync

**What goes wrong:**
The current `export.rs` (lines 133-139) has a hardcoded unit type mapping that is already out of date:
```rust
let unit_type = match u.unit_type {
    0 => "tank",
    1 => "skirmisher",   // <-- v1.0 name, should be "marine" for v2.0+
    2 => "disruptor",
    3 => "scout",
    _ => "unknown",      // <-- misses Worker(0), Marauder(2), Firebat(4), Sniper(7)
};
```

The `UnitStateData.unit_type` field uses numeric IDs: Worker=0, Marine=1, Marauder=2, Tank=3, Firebat=4, Scout=5, Disruptor=6, Sniper=7. But the export maps `0` to "tank" and `1` to "skirmisher", which are v1.0 names. This means auto-exported JSON replays show wrong unit types.

**Prevention:**
1. **Fix the mapping to match current `snapshot.rs` line 134-143:**
   ```rust
   let unit_type = match u.unit_type {
       0 => "Worker", 1 => "Marine", 2 => "Marauder", 3 => "Tank",
       4 => "Firebat", 5 => "Scout", 6 => "Disruptor", 7 => "Sniper",
       _ => "Unknown",
   };
   ```
2. **Share the mapping** -- Define unit type names as constants in `components/unit.rs` and use them in both `snapshot.rs` and `export.rs`.
3. **Add a test** that exports a replay and checks that all unit types in the JSON match the known set.

**Detection:** Viewer shows wrong unit types when playing exported replay. Units appear as generic boxes instead of type-specific geometry because the type string doesn't match `UNIT_GEOMETRIES` keys.

**Recovery cost if missed:** LOW -- Single mapping fix.

**Which phase should address it:** Auto-export implementation phase.

---

### Pitfall 11: Grid Overlay Z-Fighting with Terrain

**What goes wrong:**
The current `Viewer.tsx` places the grid at `y=0.02` and terrain at `y=0`. During visual polish, adjusting terrain elevation, adding ground decals, or modifying terrain materials can cause z-fighting (flickering) between the grid and terrain surface. The 0.02 offset is barely sufficient and may not survive material changes.

**Prevention:**
1. **Use `polygonOffset` on the grid material** instead of y-offset. This is the GPU-native solution to coplanar rendering.
2. **Increase grid offset to 0.05** if using y-offset approach.
3. **Make grid rendering order explicit** -- Set `renderOrder` on the grid mesh to ensure it always renders after terrain.
4. **Test at different zoom levels** -- Z-fighting is often zoom-dependent due to depth buffer precision.

**Detection:** Flickering stripes on the terrain at certain camera angles or zoom levels.

**Recovery cost if missed:** LOW -- Material property adjustment.

**Which phase should address it:** Visual polish phase.

---

### Pitfall 12: Interpolation Buffer Starvation During Replay Seek

**What goes wrong:**
The `InterpolationBuffer` (Interpolator.ts) requires 2+ snapshots to interpolate. When the user seeks to a new position in replay playback (`replayPlayer.seekToTick()`), the buffer is not cleared -- it still contains snapshots from the pre-seek position. This causes a brief "warp" animation where entities interpolate from their old position to the new one instead of snapping instantly.

Additionally, the current `ReplayPlayer.ts` feeds snapshots through the interpolation buffer (line 202: `interpolationBuffer.addSnapshot(observeMsg)`). After a seek, only one snapshot is added, so the buffer has < 2 snapshots at the new position and falls back to returning raw positions (line 47-52) instead of interpolating.

**Prevention:**
1. **Clear interpolation buffer on seek:**
   ```typescript
   seekToTick(targetTick: number): void {
       interpolationBuffer.clear();  // <-- add this
       // ... existing seek logic ...
       this.feedSnapshot(idx);
       // Feed TWO snapshots so interpolation can resume
       if (idx + 1 < this.data.snapshots.length) {
           this.feedSnapshot(idx + 1);
       }
   }
   ```
2. **Add a "snap" mode to interpolation** -- When buffer is cleared, first frame should use exact positions (no interpolation), then resume interpolation from second frame onward.

**Detection:** Entities briefly flying across the map when seeking in replay. Most visible when seeking from end of match back to beginning.

**Recovery cost if missed:** LOW -- Small code fix in seek handler.

**Which phase should address it:** If replay controls are being polished in this milestone, address during that phase.

---

### Pitfall 13: Event System References to Removed Mechanics

**What goes wrong:**
The `GameEvent` enum in `src/types/event.rs` contains multiple control-point-related events:
- `CaptureProgressChanged { objective_id, team, progress }`
- `ObjectiveCaptured { objective_id, team }`
- `ObjectiveNeutralized { objective_id }`
- `VpMilestone { team, vp }`

These events are serialized with serde and have LOD classifications. Removing them from the enum changes the serialization encoding of all subsequent variants (same problem as `WinReason::VpThreshold` in Pitfall 2).

**Prevention:**
1. **Never remove variants from serialized enums** -- Keep all existing variants. They simply won't be emitted in new matches.
2. **Add `#[deprecated]` attributes** to clarify they are legacy:
   ```rust
   #[deprecated(note = "Control points removed in v4.0, kept for replay compat")]
   ObjectiveCaptured { objective_id: u8, team: u8 },
   ```
3. **Remove from the `lod_level()` match only if certain no old events exist** -- If event log is streamed (not stored), removal is safe. If events are in replay files, keep classification.

**Detection:** Compiler warnings from `#[deprecated]` help audit usage. Deserialization failures in replay event playback.

**Recovery cost if missed:** LOW if events aren't stored in replays (they aren't in current format). MEDIUM if event streaming to viewer breaks.

**Which phase should address it:** VP/control point removal phase.

---

## Phase-Specific Warnings

| Phase Topic | Likely Pitfall | Mitigation | Severity |
|---|---|---|---|
| VP/Control Point Removal | Postcard struct field deletion breaks old replays | Version-gated deserialization with legacy structs (Pitfalls 1, 2) | CRITICAL |
| VP/Control Point Removal | Enum variant removal shifts serialization IDs | Never remove variants from serialized enums (Pitfall 2, 13) | CRITICAL |
| VP/Control Point Removal | Partial removal across Rust + TypeScript | Use removal checklist, phase the work (Pitfall 7) | MODERATE |
| Visual Polish - Shadows | Shadow frustum too large for shadow map resolution | Budget shadow texel density, consider CSM (Pitfall 4) | MODERATE |
| Visual Polish - Shadows | InstancedMesh shadow artifacts with custom materials | Set customDepthMaterial, test from multiple angles (Pitfall 9) | MODERATE |
| Visual Polish - Health Bars | useState in useFrame causes 60fps React re-renders | Use refs/mutation, pool DOM elements, or use sprites (Pitfall 3) | CRITICAL for perf |
| Visual Polish - Particles | Transparency overdraw tanks frame rate | Particle budget, additive blending, instanced particles (Pitfall 5) | MODERATE |
| Visual Polish - Restructuring | Breaking interpolation pipeline when moving components | Extract useInterpolatedPosition hook first (Pitfall 6) | MODERATE |
| Visual Polish - Terrain | Grid z-fighting with terrain modifications | Use polygonOffset or explicit renderOrder (Pitfall 11) | MINOR |
| Auto-Export | Disk space exhaustion from uncompressed JSON | Compact JSON, gzip, retention policy (Pitfall 8) | MODERATE |
| Auto-Export | Unit type mapping out of date in export.rs | Fix mapping to match v2.0+ types (Pitfall 10) | MINOR |
| Replay Controls | Interpolation artifacts when seeking | Clear buffer on seek, feed 2 snapshots (Pitfall 12) | MINOR |

---

## Recommended Testing Strategy

### Before Any Code Changes
1. **Create golden replay test files** -- Save `.mbreplay` files from current version in `tests/fixtures/replays/v3.0/`
2. **Write backward compat test** -- `cargo test replay_backward_compat` loads every golden file and verifies metadata, frame count, snapshot deserialization
3. **Capture baseline performance** -- Record frame time for current viewer with 100-entity replay at 1x speed. Store as benchmark.

### During VP Removal
4. **Run backward compat test after every struct change** -- This catches positional deserialization failures immediately
5. **Test with v1.0 replays** that use "skirmisher" unit type and VP-threshold win conditions

### During Visual Polish
6. **Monitor frame time continuously** -- drei `<Stats />` component in dev mode. Any sustained drop below 55fps is a regression.
7. **Test with worst-case scenario** -- 100 alive units, 30 buildings, all in camera view, max zoom out. This is when shadows, health bars, and overdraw hit hardest.

### During Auto-Export
8. **Run 10 consecutive exports** -- Check directory size, file sizes, and that all files load correctly in the viewer
9. **Test export of old replays** -- Ensure v1.0-v3.0 replays export to valid JSON with correct unit types

---

## Sources

### Codebase (PRIMARY -- HIGH confidence)
- `src/replay/format.rs` -- Replay format, postcard serialization, `ReplayFile` structure
- `src/replay/snapshot.rs` -- `WorldStateData`, `ControlPointData`, `UnitStateData` structs
- `src/replay/recorder.rs` -- Replay recording pipeline
- `src/resources/game_state.rs` -- `MatchState`, `WinReason` enum, VP handling
- `src/types/event.rs` -- `GameEvent` enum with LOD levels
- `src/systems/objectives.rs` -- Control point capture and VP generation systems
- `src/simulation/tick.rs` -- System schedule with explicit ordering
- `src/cli/export.rs` -- JSON export with hardcoded unit type mapping
- `viewer/src/components/Units.tsx` -- InstancedMesh rendering
- `viewer/src/components/HealthBars.tsx` -- HTML overlay health bars (anti-pattern)
- `viewer/src/components/Viewer.tsx` -- Shadow configuration
- `viewer/src/systems/Interpolator.ts` -- Interpolation buffer singleton
- `viewer/src/systems/ReplayPlayer.ts` -- Replay loading and seek

### Official Documentation (HIGH confidence)
- [React Three Fiber Performance Pitfalls](https://r3f.docs.pmnd.rs/advanced/pitfalls) -- useFrame/setState anti-pattern
- [Three.js InstancedMesh Shadow Issue #17656](https://github.com/mrdoob/three.js/issues/17656) -- Shadow rendering artifacts
- [Postcard Documentation](https://docs.rs/postcard/latest/postcard/) -- Non-self-describing format limitations
- [Drei Html Component Discussion #3130](https://github.com/pmndrs/react-three-fiber/discussions/3130) -- HTML overlay performance limits

### Web Research (MEDIUM confidence)
- [Building Efficient Three.js Scenes (Codrops 2025)](https://tympanus.net/codrops/2025/02/11/building-efficient-three-js-scenes-optimize-performance-while-maintaining-quality/) -- General Three.js optimization
- [Overdraw Issues in Three.js (Moldstud)](https://moldstud.com/articles/p-essential-tips-and-tricks-for-addressing-overdraw-issues-in-threejs-rendering) -- Particle overdraw strategies
- [Deterministic Replay Backward Compatibility (GameDev.net)](https://www.gamedev.net/forums/topic/567626-deterministic-physics-replay/) -- Game replay versioning challenges
- [Postbag (Postcard Fork)](https://github.com/surban/postbag) -- Forward/backward compatible binary serialization
