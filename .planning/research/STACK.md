# Technology Stack -- v4.0 Viewer Visual Overhaul

**Project:** MoltBots Battleground v4.0 Visual Polish + Cleanup
**Researched:** 2026-02-20
**Confidence:** HIGH (R3F/Three.js ecosystem), MEDIUM (particle library choice)

## Executive Summary

The existing viewer stack (Three.js 0.171 + React-Three-Fiber 9.5 + Drei 10.7) is solid and current. The visual overhaul does NOT require a framework change or major dependency shift. It requires targeted additions for post-processing, particle effects, and better animation -- all within the pmndrs ecosystem that the project already uses.

**Key insight from codebase analysis:** The viewer already uses R3F's declarative model correctly (instanced meshes for units, R3F Canvas with shadows enabled, Zustand state, useFrame for interpolation). The visual polish is additive: better materials, post-processing pipeline, particle effects for combat, and smoother animations. No architectural rewrite needed.

**Performance context:** This is a replay viewer for an RTS game with ~200 units, ~40 buildings, and static terrain on a 96x96 grid. Draw calls are already low thanks to instanced rendering. The 60fps target is achievable with the proposed additions because the scene complexity is modest.

---

## Existing Stack (Validated -- DO NOT Change)

Already installed and working. These versions are confirmed from `node_modules`.

| Technology | Installed Version | Purpose | Status |
|------------|-------------------|---------|--------|
| **three** | 0.171.0 | Core 3D engine | Keep |
| **@react-three/fiber** | 9.5.0 | React renderer for Three.js | Keep |
| **@react-three/drei** | 10.7.7 | Helpers (OrbitControls, Grid, Html, etc.) | Keep |
| **react** | 19.x | UI framework | Keep |
| **zustand** | 5.0.2 | State management for game/viewer stores | Keep |
| **@tweenjs/tween.js** | 23.1.3 | Already in node_modules (drei dependency) | Available for use |
| **vite** | 6.x | Build tool | Keep |
| **typescript** | 5.7.x | Type system | Keep |

**Important:** `@tweenjs/tween.js` 23.1.3 is already installed as a transitive dependency of drei. It is available for import without adding it to package.json, though making it explicit is cleaner.

---

## Required Additions for Visual Overhaul

### 1. Post-Processing Pipeline: @react-three/postprocessing

**Problem:** The viewer has zero post-processing. No bloom, no ambient occlusion, no vignette. The scene looks flat and "developer art."

**Solution:** Add `@react-three/postprocessing` (the pmndrs wrapper around the `postprocessing` library).

| Library | Version | Purpose | Integration |
|---------|---------|---------|-------------|
| **@react-three/postprocessing** | ^3.0.4 | Declarative post-processing for R3F | Wraps EffectComposer, auto-merges passes for performance |

**Why this specific library:**
- Built by the same team (pmndrs) as R3F and drei -- guaranteed compatibility
- Automatically merges shader passes (critical for performance -- merging 4 effects into 1 pass vs 4 separate passes)
- Declarative React API matches the existing codebase style
- Already supports Three.js 0.171

**Effects to use (ordered by visual impact per performance cost):**

| Effect | Purpose | Performance Cost | Priority |
|--------|---------|-----------------|----------|
| **Bloom** | Glowing emissive materials (projectiles, resource nodes, building construction) | LOW (single pass) | P0 -- biggest visual bang |
| **Vignette** | Darkened edges, cinematic framing | NEGLIGIBLE | P0 -- trivial to add |
| **N8AO** | Ambient occlusion (depth between buildings/terrain) | MEDIUM (half-res mode available) | P1 -- adds depth to scene |
| **ToneMapping** | Better color response than default | NEGLIGIBLE | P0 -- already in postprocessing |
| **SMAA** | Anti-aliasing (smoother edges on geometric units) | LOW | P1 -- replaces default AA |

**Effects to explicitly SKIP:**

| Effect | Why Skip |
|--------|----------|
| **Depth of Field** | RTS viewers need everything sharp -- tilt-shift is wrong for this genre |
| **Motion Blur** | Replay playback at variable speed makes motion blur disorienting |
| **Chromatic Aberration** | Purely cosmetic, adds visual noise to an info-dense RTS display |
| **God Rays** | No sky/sun in the scene; the camera looks down at a grid |

**Implementation pattern:**
```tsx
import { EffectComposer, Bloom, Vignette, N8AO, SMAA } from '@react-three/postprocessing'

// Inside Canvas, after scene elements
<EffectComposer multisampling={0}> {/* disable MSAA, use SMAA instead */}
  <SMAA />
  <N8AO halfRes intensity={0.5} />
  <Bloom luminanceThreshold={1.0} intensity={0.4} />
  <Vignette offset={0.3} darkness={0.4} />
</EffectComposer>
```

**Key performance detail:** Bloom with `luminanceThreshold={1.0}` means only materials with color values >1.0 bloom. This is selective-by-default -- set emissive intensity above 1.0 on projectiles and effects, and they glow automatically without expensive per-object selection.

**Confidence:** HIGH -- pmndrs ecosystem, well-documented, widely used with R3F 9.x.

**Sources:**
- [React Postprocessing Docs](https://react-postprocessing.docs.pmnd.rs/)
- [pmndrs/react-postprocessing GitHub](https://github.com/pmndrs/react-postprocessing)
- [N8AO GitHub (half-res mode)](https://github.com/N8python/n8ao)

---

### 2. Particle/VFX System: wawa-vfx

**Problem:** The viewer has zero combat effects. Units attack but nothing visually happens. No explosions, no muzzle flashes, no projectile trails, no death effects.

**Solution:** Add `wawa-vfx` for GPU-accelerated particle effects.

| Library | Version | Purpose | Integration |
|---------|---------|---------|-------------|
| **wawa-vfx** | ^1.0.14 | GPU particle system for R3F | VFXParticles + VFXEmitter declarative components |

**Why wawa-vfx over alternatives:**

| Library | Pros | Cons | Verdict |
|---------|------|------|---------|
| **wawa-vfx** | R3F-native, GPU instanced rendering, active development (published today), 42 easing functions, stretchBillboard mode for trails, custom GLSL hooks | Relatively new (v1.0) | **USE THIS** |
| **R3FPointsFX** | High-performance Points-based | Focused on morphing particles, not game VFX; limited emitter control | Skip |
| **drei Sparkles/Trail** | Already installed | Too simple for combat effects (Sparkles is ambient sparkle only, Trail needs attached mesh) | Use for ambient only |
| **three-nebula** | Feature-rich particle engine | Not R3F-native, older architecture, poor TypeScript support, CPU-based | Skip |
| **Custom GPGPU** | Maximum control | Massive implementation effort for an RTS viewer (not a AAA game); overkill | Skip |
| **Raw Points + useFrame** | No dependency | Must manually manage particle pools, lifecycle, easing -- wawa-vfx does this for you | Skip |

**Why wawa-vfx wins:**
1. GPU instanced rendering -- handles thousands of particles in a single draw call
2. Declarative R3F integration -- `<VFXParticles>` and `<VFXEmitter>` are React components
3. Built-in particle lifecycle management (spawn, update, die with easing)
4. StretchBillboard mode for projectile trails without custom shader work
5. Custom GLSL hooks for advanced effects if needed later
6. Active maintenance (v1.0.14 published Feb 2026)

**Planned VFX per game event:**

| Event | VFX | Particle Count | Approach |
|-------|-----|---------------|----------|
| Unit attack (ranged) | Muzzle flash + projectile trail | 5-10 per shot | Burst emit at attacker, trail to target |
| Unit attack (melee) | Impact spark | 3-5 per hit | Burst at target position |
| Firebat cone attack | Flame cone | 20-30 per attack | Cone-shaped emit with orange-red gradient |
| Tank splash | Explosion ring | 15-20 | Ring burst at impact, upward scatter |
| Building destruction | Debris + smoke | 30-50 | Large burst, gravity-affected, fade out |
| Unit death | Small poof | 5-10 | Upward scatter, team-colored |
| Construction complete | Shimmer | 10-15 | Upward sparkle, gold color |

**Total simultaneous particles (worst case):** ~200-500 during heavy combat. Well within GPU instanced rendering budget.

**Fallback plan:** If wawa-vfx proves problematic (it is v1.0), the fallback is custom `THREE.Points` with `useFrame` updates. The particle system is isolated per-component, so swapping the underlying implementation does not require architectural changes.

**Confidence:** MEDIUM -- library is new (v1.0) but architecture is sound (GPU instanced, R3F-native). Has fallback path.

**Sources:**
- [wawa-vfx npm](https://www.npmjs.com/package/wawa-vfx)
- [wawa-vfx GitHub](https://github.com/wass08/wawa-vfx)
- [wawa-vfx announcement blog](https://wawasensei.dev/blog/wawa-vfx-open-source-particle-system-for-react-three-fiber-projects)

---

### 3. Custom Shader Material: three-custom-shader-material (Optional)

**Problem:** Unit meshes are plain `meshStandardMaterial` with flat team colors. Buildings are the same. Everything looks identical except for shape. Need visual differentiation: rim lighting for selected units, team-color glow, construction hologram effects.

**Solution:** Consider `three-custom-shader-material` for extending standard materials with custom shader logic.

| Library | Version | Purpose | Integration |
|---------|---------|---------|-------------|
| **three-custom-shader-material** | ^6.4.0 | Extend MeshStandardMaterial with custom vertex/fragment shaders | Drop-in replacement, keeps lighting/shadows while adding custom effects |

**Why this approach:**
- Extends `MeshStandardMaterial` rather than replacing it -- keeps all PBR lighting, shadow receiving, and Three.js material features
- Only adds the custom bits (rim lighting, team glow, hologram wireframe)
- Works with `InstancedMesh` (critical -- units use instanced rendering)
- R3F compatible (used as `<CustomShaderMaterial>`)

**Use cases:**
1. **Team color rim lighting on units** -- Fresnel-based rim glow in team color, makes units readable from any angle
2. **Construction hologram** -- Wireframe overlay + scan line effect during building construction (replacing current opacity hack)
3. **Damage flash** -- Brief white flash on hit (currently invisible when units take damage)

**Alternative:** Use `onBeforeCompile` to patch the built-in material shaders. This works but is fragile (breaks when Three.js updates shader chunks) and harder to maintain. `three-custom-shader-material` abstracts this properly.

**RECOMMENDATION:** Add this only if the basic material improvements (better emissive values, roughness/metalness tuning) are insufficient. Try the simple approach first:
1. Tune `roughness`, `metalness`, `emissive`, `emissiveIntensity` on existing materials
2. Use Bloom post-processing for glow effects (materials with emissive >1.0 bloom automatically)
3. If that is not enough visual differentiation, THEN add three-custom-shader-material

**Confidence:** HIGH for the library itself (mature, v6.4, well-maintained). MEDIUM for whether it is needed -- basic material tuning + Bloom may suffice.

**Sources:**
- [three-custom-shader-material GitHub](https://github.com/FarazzShaikh/THREE-CustomShaderMaterial)
- [three-custom-shader-material npm](https://www.npmjs.com/package/three-custom-shader-material)

---

## Existing Drei Features to Leverage (Already Installed)

These are already available in `@react-three/drei` 10.7.7 and should be used before adding new dependencies.

| Drei Feature | Current Usage | v4.0 Usage |
|--------------|--------------|------------|
| **OrbitControls** | Camera control | Keep, add smooth damping tuning |
| **Grid** | Ground plane grid | May replace with custom terrain shader |
| **Html** | Health bars, production indicators | Keep for HUD overlays |
| **Billboard** | Not used | Use for floating damage numbers, unit labels |
| **Sparkles** | Not used | Use for ambient resource node sparkle effects |
| **Trail** | Not used | Evaluate for projectile trails (alternative to wawa-vfx trails) |
| **Instances** | Not used (using raw InstancedMesh) | Consider for buildings (simpler API than raw InstancedMesh) |
| **ContactShadows** | Not used | Use for soft ground-contact shadows under units (cheaper than shadow maps for small objects) |
| **SoftShadows** | Not used | Use for soft directional light shadows via PCSS |
| **Environment** | Not used | Use for subtle environment map reflections on metallic materials |
| **Lightformer** | Not used | Use for shaped area lights on buildings |
| **Float** | Not used | Use for gentle floating animation on resource nodes |

**Key recommendation:** Exhaust drei helpers before adding external libraries. Drei is already installed and its helpers are optimized for R3F.

---

## Animation Strategy

**Current state:** Units use a custom `InterpolationBuffer` that lerps positions between server ticks (10Hz) at 60fps. This is the correct approach for replay playback and should NOT be replaced.

**What needs animation:**

| Animation | Approach | Library |
|-----------|----------|---------|
| Unit position interpolation | Existing InterpolationBuffer | None (keep as-is) |
| Building construction rise | Scale Y tween over construction time | `@tweenjs/tween.js` (already installed) or useFrame lerp |
| Unit death fade | Opacity + scale tween over 0.5s | useFrame with custom lerp |
| Camera transitions | Smooth camera moves to points of interest | drei `CameraControls` or gsap |
| Floating UI elements | Gentle bob/pulse | drei `Float` component |
| Combat flash effects | Quick color/emissive pulse | useFrame with timer |

**Animation library decision:**

| Option | Recommendation | Rationale |
|--------|---------------|-----------|
| **useFrame + manual lerp** | USE for per-frame game animations | Already the pattern in this codebase; zero dependency; game animations need frame-precise control |
| **@tweenjs/tween.js** | USE for one-shot tweens | Already installed (drei dependency); good for "animate this value from A to B over 500ms" |
| **GSAP** | DO NOT ADD | Overkill for this use case; license concerns for commercial use; fights React's declarative model; adds ~30KB |
| **react-spring / @react-spring/three** | DO NOT ADD | Spring physics is wrong for game animations (units should move linearly, not bounce); adds complexity |

**Rationale for "no new animation library":** The existing codebase uses `useFrame` for all game-state-driven animation (unit movement, health bar updates). This is correct for a replay viewer where animation is driven by game ticks, not user interaction. One-shot effects (construction complete shimmer, death poof) are best handled by `useFrame` timers or the already-installed tween.js. There is no animation gap that requires a new dependency.

---

## Shadow Strategy

**Current state:** The viewer already has shadow infrastructure:
- `<Canvas shadows>` enables shadow maps
- DirectionalLight has `castShadow` with 2048x2048 shadow map
- Shadow camera frustum is configured (-60 to 60 units)
- Units have `castShadow receiveShadow`

**Problems with current shadows:**
1. Hard-edged shadow maps (no softness)
2. Single directional light = single shadow perspective
3. Shadow map covers entire 96x96 area at 2048px = ~21 pixels per grid cell (low resolution)

**Recommended improvements:**

| Technique | Implementation | Library |
|-----------|---------------|---------|
| **Soft shadows (PCSS)** | `<SoftShadows>` from drei -- patches Three.js shadow shaders for Percentage Closer Soft Shadows | drei (installed) |
| **ContactShadows for units** | `<ContactShadows>` under unit groups -- soft, round ground shadows that look better than shadow maps for small objects | drei (installed) |
| **Shadow map resolution** | Increase to 4096x4096 for the directional light | Three.js config |
| **Shadow bias tuning** | Adjust `shadow-bias` to eliminate shadow acne on terrain | Three.js config |

**What NOT to do:**
- **Cascaded Shadow Maps (CSM):** Overkill for a 96x96 flat grid viewed from above. CSM shines for open-world games with long view distances. Our camera is constrained to `maxDistance={160}`.
- **AccumulativeShadows:** Designed for static scenes with baked shadows. Our units move every frame -- accumulative shadows would need constant re-rendering, defeating the purpose.

**Confidence:** HIGH -- drei SoftShadows and ContactShadows are well-documented, low-risk additions.

---

## Mesh Quality Strategy

**Current state:** All units are primitive geometries (BoxGeometry, SphereGeometry, OctahedronGeometry, CylinderGeometry). Buildings are the same. Everything looks like programmer art.

**Recommended approach: Improved procedural meshes, NOT imported 3D models.**

**Why NOT 3D models (GLTF):**
- Would require sourcing/creating 8 unit types + 8 building types = 16 models
- Model loading adds complexity (async loading, Suspense boundaries, Draco compression)
- InstancedMesh with GLTF requires geometry extraction, adding code complexity
- For a small RTS with a top-down/isometric camera, detailed models are barely visible
- Maintenance burden: every new unit type requires a new model

**Why improved procedural meshes:**
- Keep the current instanced rendering architecture (zero architectural change)
- Compose primitives into recognizable silhouettes (tank = flat box + small turret box, sniper = thin cylinder + box head)
- Use `BufferGeometryUtils.mergeGeometries()` to combine primitives into single geometries
- Better materials (roughness/metalness tuning, team-colored emissive accents) do most of the visual work
- Fast iteration: adjust dimensions in code, see results immediately

**Implementation approach:**
```typescript
// Before: single box
const TANK = new THREE.BoxGeometry(0.7, 0.5, 0.9);

// After: composed silhouette (merged into single geometry for instancing)
function createTankGeometry(): THREE.BufferGeometry {
  const body = new THREE.BoxGeometry(0.7, 0.3, 0.9);
  const turret = new THREE.BoxGeometry(0.35, 0.25, 0.35);
  turret.translate(0, 0.275, -0.1);
  const barrel = new THREE.CylinderGeometry(0.05, 0.05, 0.4, 6);
  barrel.rotateX(Math.PI / 2);
  barrel.translate(0, 0.3, -0.45);
  return BufferGeometryUtils.mergeGeometries([body, turret, barrel]);
}
```

**Material improvements per entity type:**

| Entity | Current Material | Improved Material |
|--------|-----------------|-------------------|
| Units | `meshStandardMaterial` (default roughness) | `meshStandardMaterial` with roughness=0.6, metalness=0.3, emissive=teamColor, emissiveIntensity=0.15 |
| Buildings | `meshStandardMaterial` with team color | Add roughness=0.8 (concrete look), subtle emissive window spots |
| Mineral patches | Blue cone with emissive | Increase emissiveIntensity to >1.0 (triggers Bloom), add Sparkles |
| Gas geysers | Green cylinder with emissive | Increase emissiveIntensity to >1.0 (triggers Bloom), add particle steam |
| Terrain | PlaneGeometry with vertex colors | Add normal-map-like height shading, better color palette |

**Confidence:** HIGH -- this is standard Three.js geometry composition.

---

## Lighting Improvements

**Current state:** Single ambient light (0.6) + single directional light (0.8). Flat, uniform lighting.

**Recommended improvements:**

| Change | Implementation | Effect |
|--------|---------------|--------|
| **Reduce ambient light** | `intensity={0.3}` | More contrast, shadows are more visible |
| **Add hemisphere light** | `<hemisphereLight skyColor="#87ceeb" groundColor="#362f2a" intensity={0.4} />` | Natural sky/ground color variation |
| **Warm directional light** | `color="#fff5e6"` on existing directional | Subtle warm sunlight tone |
| **Environment map** | `<Environment preset="sunset" />` from drei | Subtle reflections on metallic unit surfaces |

**What NOT to do:**
- Point lights per building (too many draw calls for shadow maps)
- Real-time dynamic lighting changes (unnecessary complexity for a replay viewer)
- HDR environment maps (the camera looks down; environment reflections are minimal)

---

## Complete Recommended Stack Addition

### package.json additions

```json
{
  "dependencies": {
    "@react-three/postprocessing": "^3.0.4"
  },
  "optionalDependencies": {
    "wawa-vfx": "^1.0.14",
    "three-custom-shader-material": "^6.4.0"
  }
}
```

**Installation command:**
```bash
npm install @react-three/postprocessing wawa-vfx
```

**Deferred (add only if needed):**
```bash
npm install three-custom-shader-material
```

### Why only 1-2 new dependencies

The existing stack (drei 10.7 + Three.js 0.171) already provides most of what is needed:
- Shadows: drei `SoftShadows`, `ContactShadows`
- Animation: `useFrame` + `@tweenjs/tween.js` (already installed)
- Instancing: `InstancedMesh` (already used correctly)
- UI overlays: drei `Html`, `Billboard` (already used)
- Sparkle effects: drei `Sparkles`, `Float`

The only genuine gaps are:
1. **Post-processing pipeline** (bloom, AO, vignette) -> `@react-three/postprocessing`
2. **Combat particle effects** (explosions, projectiles, death effects) -> `wawa-vfx`

Everything else is configuration and material tuning of existing libraries.

---

## What NOT to Add (and Why)

| Library | Why Not | What to Do Instead |
|---------|---------|-------------------|
| **GSAP** (animation) | License concerns for commercial use; fights React declarative model; overkill for game tick-driven animation | Use `useFrame` + existing `@tweenjs/tween.js` |
| **react-spring / @react-spring/three** | Spring physics (bouncy) is wrong for game animations; units should move linearly between positions, not overshoot | Use linear interpolation in `useFrame` (already implemented) |
| **three-nebula** (particles) | CPU-based particle engine, poor TypeScript support, not R3F-native, unmaintained | Use `wawa-vfx` (GPU instanced, R3F-native) |
| **three-csm** (cascaded shadows) | Overkill for 96x96 grid viewed from above with constrained camera | Use drei `SoftShadows` + increase shadow map to 4096 |
| **cannon-es / rapier** (physics) | No physics needed; this is a replay viewer, not a physics simulation; unit movement is server-authoritative | Keep current interpolation approach |
| **three/webgpu** (WebGPU renderer) | Immature ecosystem for R3F; post-processing library does not support WebGPU yet; viewer runs fine on WebGL 2 | Stay on WebGL 2 renderer; revisit when R3F ecosystem catches up |
| **GLTF models / Blender pipeline** | Adds model creation, loading, compression toolchain for 16+ assets; diminishing returns for top-down RTS viewer | Improved procedural meshes with composed primitives |
| **leva** (debug GUI) | Nice for development but should not ship in production | Add as devDependency only if needed for tuning during development |

---

## Performance Budget

**Current draw calls (estimated from codebase):**
- Terrain: 1 (single PlaneGeometry mesh)
- Units: 8 (one InstancedMesh per unit type)
- Buildings: ~20-40 (individual meshes, not instanced)
- Minerals: ~36 (individual meshes)
- Gas geysers: ~6 (individual meshes)
- Control points: ~5 (individual meshes)
- Health bars: ~50 (Html overlays, not draw calls)
- **Total: ~75-95 draw calls**

**After v4.0 additions:**
- Post-processing: +1-3 full-screen passes (merged by EffectComposer)
- Particle effects: +1-5 InstancedMesh draw calls (wawa-vfx uses instanced rendering)
- ContactShadows: +1 shadow pass
- **Estimated total: ~80-105 draw calls**

This is well under the 100-200 draw call budget for 60fps on modern hardware. The scene is small.

**Optimization opportunities if needed:**
1. Batch static buildings into `BatchedMesh` (saves ~30 draw calls)
2. Batch mineral patches into single InstancedMesh (saves ~30 draw calls)
3. Reduce N8AO to `halfRes` mode (2-4x AO performance improvement)
4. Disable post-processing during replay scrubbing (re-enable on pause)
5. Use `<PerformanceMonitor>` from drei to auto-degrade effects when FPS drops

---

## Version Compatibility Matrix

| Package | Version | Three.js Compat | R3F Compat | React Compat |
|---------|---------|-----------------|------------|-------------|
| three | 0.171.0 (installed) | -- | R3F 9.x | -- |
| @react-three/fiber | 9.5.0 (installed) | 0.171 | -- | React 19 |
| @react-three/drei | 10.7.7 (installed) | 0.171 | R3F 9.x | React 19 |
| @react-three/postprocessing | 3.0.4 (add) | 0.171 (uses postprocessing lib) | R3F 9.x | React 19 |
| wawa-vfx | 1.0.14 (add) | 0.171 | R3F 9.x | React 19 |
| three-custom-shader-material | 6.4.0 (optional) | 0.171 | Compatible | -- |

All additions are within the pmndrs ecosystem (same maintainers as R3F/drei) or explicitly support Three.js 0.171+.

---

## Integration Checklist (Phase-ordered)

**Phase 1: Foundation (Lighting + Shadows + Post-Processing)**
- [ ] Add `@react-three/postprocessing` dependency
- [ ] Add `<EffectComposer>` with Bloom, Vignette, SMAA to Viewer
- [ ] Add `<SoftShadows>` from drei for PCSS soft shadows
- [ ] Increase shadow map to 4096x4096
- [ ] Adjust lighting: reduce ambient, add hemisphere light, warm directional
- [ ] Add `<Environment preset="sunset">` for metallic reflections
- [ ] Add N8AO ambient occlusion (halfRes for performance)

**Phase 2: Mesh + Material Quality**
- [ ] Create composed unit geometries (merged primitives per unit type)
- [ ] Tune material properties: roughness, metalness, emissive per entity type
- [ ] Increase emissiveIntensity >1.0 on resource nodes to trigger Bloom
- [ ] Add `<ContactShadows>` under unit layer for soft ground shadows
- [ ] Improve terrain color palette and height-based shading
- [ ] Add `<Float>` to resource nodes for gentle ambient animation

**Phase 3: Combat VFX**
- [ ] Add `wawa-vfx` dependency
- [ ] Implement attack effect emitters (muzzle flash, projectile trail)
- [ ] Implement impact effects (hit spark, splash explosion)
- [ ] Implement death effects (unit poof, building collapse debris)
- [ ] Implement construction complete shimmer
- [ ] Performance test with max combat scenario (~500 simultaneous particles)

**Phase 4: Polish + HUD**
- [ ] Add damage flash to units on hit (useFrame emissive pulse)
- [ ] Improve health bars (3D billboard bars instead of Html)
- [ ] Add floating damage/event numbers
- [ ] Tune all effect parameters for visual coherence
- [ ] Add `<PerformanceMonitor>` for auto-degradation
- [ ] Profile and optimize (target: 60fps, <100 draw calls)

---

## Confidence Assessment

| Area | Confidence | Source | Notes |
|------|------------|--------|-------|
| Post-processing (@react-three/postprocessing) | HIGH | npm, pmndrs docs, widespread R3F usage | Same ecosystem as existing stack; version 3.0.4 stable |
| Particle system (wawa-vfx) | MEDIUM | npm, GitHub, blog announcement | v1.0 library; architecture is sound (GPU instanced) but limited battle-testing; fallback path exists |
| Shadow improvements (drei) | HIGH | drei docs, Three.js docs | SoftShadows and ContactShadows are well-established drei features |
| Mesh improvements (procedural) | HIGH | Standard Three.js API | BufferGeometryUtils.mergeGeometries is core Three.js; no library risk |
| Material tuning | HIGH | Three.js material docs | Adjusting roughness/metalness/emissive is basic Three.js API |
| Animation (useFrame + tween.js) | HIGH | Already in use in codebase | No new dependency; extending existing pattern |
| Custom shaders (three-custom-shader-material) | MEDIUM | npm, GitHub | May not be needed; listed as optional; evaluate after basic material tuning |

---

## Sources

**Post-Processing:**
- [React Postprocessing Documentation](https://react-postprocessing.docs.pmnd.rs/)
- [pmndrs/react-postprocessing GitHub](https://github.com/pmndrs/react-postprocessing)
- [N8AO GitHub](https://github.com/N8python/n8ao)
- [Bloom Effect Docs](https://react-postprocessing.docs.pmnd.rs/effects/bloom)

**Particle Systems:**
- [wawa-vfx npm](https://www.npmjs.com/package/wawa-vfx)
- [wawa-vfx GitHub](https://github.com/wass08/wawa-vfx)
- [wawa-vfx blog announcement](https://wawasensei.dev/blog/wawa-vfx-open-source-particle-system-for-react-three-fiber-projects)
- [R3FPointsFX](https://pointsfx.vercel.app/)

**Shadows:**
- [AccumulativeShadows - Drei](https://drei.docs.pmnd.rs/staging/accumulative-shadows)
- [ContactShadows - Drei](https://drei.docs.pmnd.rs/staging/contact-shadows)
- [three-csm (considered, rejected)](https://github.com/StrandedKitty/three-csm)

**Three.js Performance:**
- [100 Three.js Tips (2026)](https://www.utsubo.com/blog/threejs-best-practices-100-tips)
- [Building Efficient Three.js Scenes (Codrops)](https://tympanus.net/codrops/2025/02/11/building-efficient-three-js-scenes-optimize-performance-while-maintaining-quality/)
- [R3F Scaling Performance](https://r3f.docs.pmnd.rs/advanced/scaling-performance)

**Custom Shaders:**
- [three-custom-shader-material GitHub](https://github.com/FarazzShaikh/THREE-CustomShaderMaterial)
- [Maxime Heckel: Shaders with R3F](https://blog.maximeheckel.com/posts/the-study-of-shaders-with-react-three-fiber/)

**Three.js / R3F Core:**
- [Three.js r171 Release](https://github.com/mrdoob/three.js/releases/tag/r171)
- [R3F v9 Migration Guide](https://r3f.docs.pmnd.rs/tutorials/v9-migration-guide)
- [Drei docs](https://drei.docs.pmnd.rs/)

**Animation:**
- [R3F Basic Animations](https://docs.pmnd.rs/react-three-fiber/tutorials/basic-animations)
- [@tweenjs/tween.js](https://www.npmjs.com/package/@tweenjs/tween.js)
