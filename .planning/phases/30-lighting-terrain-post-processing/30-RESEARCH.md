# Phase 30: Lighting, Terrain & Post-Processing - Research

**Researched:** 2026-02-20
**Domain:** Three.js lighting, post-processing (Bloom/AO/ToneMapping), terrain shaders via React Three Fiber
**Confidence:** HIGH

## Summary

This phase adds three-point lighting with soft shadows, post-processing effects (Bloom, SSAO/N8AO, tone mapping), and terrain visual improvements (texture noise, elevation, edge fade, resource tints) to the existing R3F viewer. The current viewer (Viewer.tsx) already has a basic directional + ambient light setup with shadow maps, and entity materials already use emissive properties -- but they lack `toneMapped={false}` which is required for selective Bloom.

The standard stack is `@react-three/postprocessing` v3.0.4 (already approved as a dependency), which bundles `postprocessing` v6.36.6+ and `n8ao` v1.9.4+ automatically. For terrain shader customization, `three-custom-shader-material` (CSM) is the best option for extending MeshStandardMaterial with noise/fade without losing PBR lighting. Drei's `<SoftShadows />` provides PCSS soft shadows with zero config and is already available via `@react-three/drei@10.7.7`.

**Primary recommendation:** Install `@react-three/postprocessing` and `three-custom-shader-material`. Use EffectComposer with Bloom (luminanceThreshold=1, mipmapBlur), SSAO, and ToneMapping (ACES Filmic). Use CSM to extend terrain's MeshStandardMaterial with simplex noise color variation, edge fade to alpha, and resource location tinting. Use drei's `<SoftShadows />` for PCSS shadows.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `@react-three/postprocessing` | 3.0.4 | Bloom, SSAO, ToneMapping post-processing | Official pmndrs R3F postprocessing wrapper; auto-merges effects for perf; bundles n8ao |
| `three-custom-shader-material` | 7.x | Extend MeshStandardMaterial with custom GLSL (terrain noise, edge fade) | Cleanest way to inject GLSL into standard materials while keeping PBR lighting/shadows |
| `@react-three/drei` | 10.7.7 (already installed) | SoftShadows PCSS component | Already a dependency; provides `<SoftShadows />` with zero-config PCSS |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `postprocessing` | 6.36.6+ | Underlying effect library (auto-installed by @react-three/postprocessing) | Import enums like `ToneMappingMode`, `BlendFunction`, `KernelSize` |
| `n8ao` | 1.9.4+ | N8AO ambient occlusion (auto-installed by @react-three/postprocessing) | Alternative to SSAO if higher quality AO is needed |
| `glsl-noise` | (already installed as transitive dep) | GLSL noise functions | Simplex noise for terrain texture variation shader |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `three-custom-shader-material` | `onBeforeCompile` on MeshStandardMaterial | Works but fragile -- regex-based shader injection, hard to maintain, no React integration |
| SSAO effect | N8AO effect | N8AO is higher quality but requires manual disposal; SSAO is simpler for subtle AO. Both available via postprocessing. Start with SSAO, upgrade to N8AO if quality insufficient |
| drei `<SoftShadows />` | VSMShadowMap renderer setting | VSM has known issues with receiveShadow/castShadow mismatch; PCSS via drei is simpler and well-tested |
| `three-custom-shader-material` for terrain | drei `shaderMaterial` | CSM extends MeshStandardMaterial (keeps PBR), while shaderMaterial is a raw ShaderMaterial (no lighting) |

### Installation
```bash
cd viewer && npm install @react-three/postprocessing three-custom-shader-material
```

**Note:** `@react-three/postprocessing@3.0.4` peer deps are `@react-three/fiber >=9.0.0`, `react >=19.0`, `three >= 0.156.0` -- all satisfied by our stack (R3F 9.5.0, React 19, Three 0.171.0).

## Architecture Patterns

### Recommended Project Structure
```
viewer/src/
├── components/
│   ├── Viewer.tsx            # Canvas + EffectComposer + lighting (MODIFY)
│   ├── Terrain.tsx           # Custom shader terrain (REWRITE)
│   ├── Battlefield.tsx       # Scene graph (unchanged)
│   ├── MineralPatches.tsx    # Add toneMapped={false} + boost emissive (MODIFY)
│   ├── ResourceNodes.tsx     # Add toneMapped={false} + boost emissive (MODIFY)
│   ├── Buildings.tsx         # Add toneMapped={false} for construction glow (MODIFY)
│   └── ...
└── shaders/
    └── terrainShader.ts      # GLSL vertex/fragment for terrain CSM (NEW)
```

### Pattern 1: EffectComposer with Selective Bloom
**What:** EffectComposer wraps all post-processing effects; Bloom uses luminanceThreshold to only glow materials with HDR values.
**When to use:** Always -- this is the standard R3F postprocessing pattern.
**Critical detail:** EffectComposer automatically disables the renderer's built-in tone mapping. You MUST add a `<ToneMapping />` effect as the LAST child to restore it.

```tsx
// Source: react-postprocessing.docs.pmnd.rs/effects/bloom + postprocessing docs
import { EffectComposer, Bloom, SSAO, ToneMapping } from '@react-three/postprocessing'
import { ToneMappingMode, BlendFunction } from 'postprocessing'

// Inside Canvas, after scene content:
<EffectComposer>
  <Bloom
    intensity={0.5}
    luminanceThreshold={1}
    luminanceSmoothing={0.025}
    mipmapBlur
  />
  <SSAO
    blendFunction={BlendFunction.MULTIPLY}
    samples={16}
    radius={5}
    intensity={1.5}
  />
  <ToneMapping mode={ToneMappingMode.ACES_FILMIC} />
</EffectComposer>
```

### Pattern 2: Selective Bloom via Material Properties
**What:** Materials that should glow need `toneMapped={false}` and emissiveIntensity > 1. Materials without these stay dark.
**When to use:** For resource nodes (minerals, gas) and future combat effects.

```tsx
// Source: react-postprocessing.docs.pmnd.rs/effects/bloom
// WILL glow (emissive lifted above 1.0, tone mapping disabled on material):
<meshStandardMaterial
  color="#60a5fa"
  emissive="#3b82f6"
  emissiveIntensity={2.0}   // > 1.0 pushes value above luminanceThreshold
  toneMapped={false}         // REQUIRED: prevents clamping to [0,1]
/>

// Will NOT glow (standard material, values clamped):
<meshStandardMaterial color="#3b82f6" />
```

### Pattern 3: Three-Point Lighting with PCSS Soft Shadows
**What:** Ambient (base fill) + directional (key/sun) + hemisphere or second directional (fill). SoftShadows from drei for PCSS.
**When to use:** Scene-level lighting setup in Viewer.tsx.

```tsx
// Source: drei.docs.pmnd.rs/shaders/soft-shadows
import { SoftShadows } from '@react-three/drei'

// Inside Canvas:
<SoftShadows size={15} samples={10} focus={0} />

<ambientLight intensity={0.4} color="#fdf4e3" />
<directionalLight
  position={[50, 80, 40]}
  intensity={1.2}
  color="#fff5e6"              // Slightly warm
  castShadow
  shadow-mapSize-width={2048}
  shadow-mapSize-height={2048}
  shadow-camera-left={-55}
  shadow-camera-right={55}
  shadow-camera-top={55}
  shadow-camera-bottom={-55}
  shadow-bias={-0.0001}
  shadow-normalBias={0.02}
/>
<directionalLight
  position={[-30, 40, -20]}
  intensity={0.3}
  color="#e0e8ff"              // Cool fill
/>
```

### Pattern 4: CustomShaderMaterial for Terrain
**What:** Extend MeshStandardMaterial with custom GLSL for noise variation, edge fade, and resource tints.
**When to use:** Terrain.tsx rewrite -- replaces vertex-colored MeshStandardMaterial.

```tsx
// Source: github.com/FarazzShaikh/THREE-CustomShaderMaterial
import CustomShaderMaterial from 'three-custom-shader-material/react'
import * as THREE from 'three'

<mesh position={[48, 0, 48]} rotation={[-Math.PI / 2, 0, 0]} receiveShadow>
  <planeGeometry args={[96, 96, 95, 95]} />
  <CustomShaderMaterial
    baseMaterial={THREE.MeshStandardMaterial}
    vertexShader={terrainVertexShader}
    fragmentShader={terrainFragmentShader}
    uniforms={terrainUniforms}
    // Base material props still work:
    vertexColors
  />
</mesh>
```

### Pattern 5: Canvas Configuration for Postprocessing
**What:** When using EffectComposer, remove `flat` from Canvas (EffectComposer handles tone mapping). Keep `shadows` prop.
**When to use:** Viewer.tsx Canvas setup.

```tsx
// BEFORE (current):
<Canvas camera={...} shadows flat>

// AFTER:
<Canvas camera={...} shadows>
  {/* EffectComposer disables renderer tone mapping automatically */}
  {/* ToneMapping effect at end of EffectComposer restores it */}
```

### Anti-Patterns to Avoid
- **Double tone mapping:** Do NOT keep `flat={false}` (default ACESFilmic) AND add ToneMapping in EffectComposer. EffectComposer disables renderer tone mapping, so `flat` is irrelevant, but removing it is cleaner.
- **Bloom on everything:** Do NOT set luminanceThreshold below 1.0. At threshold < 1.0, standard lit surfaces may bloom. Keep at 1.0 and lift only target materials.
- **Raw ShaderMaterial for terrain:** Do NOT use drei's `shaderMaterial` for terrain -- it creates a raw ShaderMaterial without PBR lighting, so shadows and ambient light won't work.
- **N8AO without cleanup:** N8AO requires manual disposal. If switching between AO implementations, always clean up. For this phase, standard SSAO is simpler and sufficient for subtle crevice darkening.
- **Unstable uniforms in React:** Do NOT pass `uniforms={{...}}` inline to CSM -- it recreates the object every render, triggering shader recompilation. Always `useMemo` the uniforms object.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Soft shadows | Custom shadow blur shader | `<SoftShadows />` from drei | PCSS is well-tested, 3 lines of code, handles shader injection automatically |
| Post-processing pipeline | Manual render targets + passes | `<EffectComposer>` from @react-three/postprocessing | Auto-merges effects for minimal draw calls, handles buffer management |
| Selective bloom | Layer-based bloom separation | `luminanceThreshold={1}` + `toneMapped={false}` on materials | Built-in to Bloom effect, no need for render layers or SelectiveBloom component |
| Terrain noise | Hand-written simplex noise GLSL | `glsl-noise` package (already available) or inline simplex3D | Battle-tested noise functions, avoid subtle math bugs |
| Tone mapping | Manual color space conversion | `<ToneMapping mode={ToneMappingMode.ACES_FILMIC} />` | Handles HDR-to-LDR conversion correctly with proper gamma |

**Key insight:** The postprocessing library auto-merges effects into minimal passes. Adding Bloom + SSAO + ToneMapping as separate `<Effect>` children costs almost the same as a single pass, whereas hand-rolling would require 3 separate render passes.

## Common Pitfalls

### Pitfall 1: Bloom Doesn't Work / Everything Glows
**What goes wrong:** Either nothing glows, or all lit surfaces glow.
**Why it happens:** Missing `toneMapped={false}` on target materials (nothing glows), or luminanceThreshold set too low (everything glows).
**How to avoid:**
1. Set `luminanceThreshold={1}` on Bloom (only HDR values bloom)
2. On materials that should glow: set `toneMapped={false}` AND `emissiveIntensity` > 1.0
3. On materials that should NOT glow: leave `toneMapped` at default (true)
**Warning signs:** Screenshots look washed out = threshold too low. No glow visible = missing toneMapped={false}.

### Pitfall 2: Scene Goes Dark After Adding EffectComposer
**What goes wrong:** The scene becomes very dark or colors look wrong after adding EffectComposer.
**Why it happens:** EffectComposer automatically disables the renderer's tone mapping. Without a ToneMapping effect, the scene renders in linear color space (appears dark).
**How to avoid:** Always add `<ToneMapping mode={ToneMappingMode.ACES_FILMIC} />` as the LAST child of EffectComposer.
**Warning signs:** Scene looks darker than before adding post-processing.

### Pitfall 3: Shadow Acne / Peter Panning
**What goes wrong:** Striped artifacts on surfaces (shadow acne) or shadows detached from objects (peter panning).
**Why it happens:** Shadow bias too low (acne) or too high (panning). Shadow camera frustum too large for scene.
**How to avoid:**
1. Set `shadow-bias={-0.0001}` and `shadow-normalBias={0.02}` as starting values
2. Size shadow camera frustum tightly to the 96x96 map (left/right/top/bottom ~55)
3. Use `shadow-mapSize` of 2048x2048 (current value is already correct)
**Warning signs:** Visible stripes on terrain or buildings = bias issue. Shadows float above ground = normalBias too high.

### Pitfall 4: Terrain CSM Shader Recompilation Loops
**What goes wrong:** Constant frame drops from shader recompilation.
**Why it happens:** Passing new uniforms/shader objects every render to CustomShaderMaterial.
**How to avoid:**
1. Define shader strings as module-level constants (outside component)
2. `useMemo` the uniforms object, only update individual uniform `.value` properties
3. Never pass `uniforms={{...}}` inline
**Warning signs:** DevTools shows frequent "Program compiled" warnings.

### Pitfall 5: Elevation Geometry Misalignment
**What goes wrong:** Units float above high ground or sink into terrain at elevation transitions.
**Why it happens:** The current Terrain.tsx modifies PlaneGeometry Y positions for elevation, but the vertex shader in CSM also needs to account for this. Also, elevation is set via `position.setY` but the plane is rotated -PI/2, so "Y" in geometry space is actually "up" before rotation.
**How to avoid:**
1. Keep the current elevation logic (useEffect modifying geometry positions)
2. CSM fragment shader handles ONLY color/alpha -- don't move vertices in CSM vertex shader
3. Or: move elevation to CSM vertex shader using `csm_Position` and remove the useEffect approach
**Warning signs:** Visual gaps between terrain levels, units hovering.

### Pitfall 6: Canvas `flat` Prop Conflict
**What goes wrong:** Colors look doubly tone-mapped or washed out.
**Why it happens:** Canvas `flat` prop disables renderer tone mapping. Without it, R3F defaults to ACESFilmic. But EffectComposer also disables renderer tone mapping. Leaving `flat` when using EffectComposer is harmless but confusing.
**How to avoid:** Remove `flat` from Canvas when using EffectComposer + ToneMapping effect. The EffectComposer handles everything.

## Code Examples

### Complete Viewer.tsx Lighting + PostProcessing Setup
```tsx
// Source: Verified pattern from official docs
import { Canvas } from '@react-three/fiber'
import { OrbitControls, SoftShadows } from '@react-three/drei'
import { EffectComposer, Bloom, SSAO, ToneMapping } from '@react-three/postprocessing'
import { ToneMappingMode, BlendFunction } from 'postprocessing'
import Battlefield from './Battlefield'

export default function Viewer() {
  return (
    <Canvas
      camera={{ position: [48, 70, 85], fov: 50 }}
      shadows
      // Note: 'flat' removed -- EffectComposer manages tone mapping
      style={{ width: '100vw', height: '100vh' }}
    >
      {/* PCSS soft shadows */}
      <SoftShadows size={15} samples={10} focus={0} />

      {/* Three-point lighting */}
      <ambientLight intensity={0.4} color="#fdf4e3" />
      <directionalLight
        position={[50, 80, 40]}
        intensity={1.2}
        color="#fff5e6"
        castShadow
        shadow-mapSize-width={2048}
        shadow-mapSize-height={2048}
        shadow-camera-left={-55}
        shadow-camera-right={55}
        shadow-camera-top={55}
        shadow-camera-bottom={-55}
        shadow-bias={-0.0001}
        shadow-normalBias={0.02}
      />
      <directionalLight
        position={[-30, 40, -20]}
        intensity={0.3}
        color="#e0e8ff"
      />

      {/* Scene content */}
      <Battlefield />

      {/* Camera controls */}
      <OrbitControls
        target={[48, 0, 48]}
        minDistance={15}
        maxDistance={160}
        maxPolarAngle={Math.PI / 2.1}
        enableDamping
        dampingFactor={0.05}
      />

      {/* Post-processing pipeline */}
      <EffectComposer>
        <Bloom
          intensity={0.5}
          luminanceThreshold={1}
          luminanceSmoothing={0.025}
          mipmapBlur
        />
        <SSAO
          blendFunction={BlendFunction.MULTIPLY}
          samples={16}
          radius={5}
          intensity={1.5}
        />
        <ToneMapping mode={ToneMappingMode.ACES_FILMIC} />
      </EffectComposer>
    </Canvas>
  )
}
```

### Bloom-Ready Material (Mineral Patches Example)
```tsx
// Source: react-postprocessing.docs.pmnd.rs/effects/bloom
// Existing emissive values need boosting + toneMapped={false}

// BEFORE (current MineralPatches.tsx):
<meshStandardMaterial
  color="#60a5fa"
  emissive="#3b82f6"
  emissiveIntensity={0.3}
/>

// AFTER (bloom-ready):
<meshStandardMaterial
  color="#60a5fa"
  emissive="#3b82f6"
  emissiveIntensity={2.0}      // Boosted above 1.0 for HDR bloom
  toneMapped={false}            // Prevents clamping to [0,1]
/>
```

### Terrain CustomShaderMaterial Skeleton
```ts
// viewer/src/shaders/terrainShader.ts
// Source: github.com/FarazzShaikh/THREE-CustomShaderMaterial + glsl-noise

export const terrainVertexShader = /* glsl */ `
  varying vec2 vWorldPos;

  void main() {
    // Pass world XZ position to fragment shader for noise + edge fade
    vec4 worldPosition = modelMatrix * vec4(position, 1.0);
    vWorldPos = worldPosition.xz;
  }
`;

export const terrainFragmentShader = /* glsl */ `
  uniform vec3 uLowGroundColor;
  uniform vec3 uHighGroundColor;
  uniform vec3 uObstacleColor;
  uniform float uMapSize;
  uniform float uEdgeFadeStart;    // Distance from edge where fade begins
  uniform sampler2D uResourceTintMap; // Optional: baked texture for resource tints

  varying vec2 vWorldPos;

  // Simplex noise function (inline or from glsl-noise import)
  // ... (simplex3D implementation)

  void main() {
    // 1. Base color from vertex colors (elevation/walkability)
    vec3 baseColor = csm_DiffuseColor.rgb;

    // 2. Add subtle noise variation
    float noise = snoise(vec3(vWorldPos * 0.15, 0.0)) * 0.08;
    baseColor += noise;

    // 3. Edge fade to void
    float distFromCenter = max(
      abs(vWorldPos.x - uMapSize * 0.5),
      abs(vWorldPos.y - uMapSize * 0.5)
    );
    float edgeFade = 1.0 - smoothstep(uEdgeFadeStart, uMapSize * 0.5, distFromCenter);

    csm_DiffuseColor = vec4(baseColor, edgeFade);
  }
`;
```

### Resource Ground Tint Approach
```tsx
// Option A: Vertex color overlay (simpler, already using vertex colors)
// In Terrain.tsx setup, add subtle color tint to vertices near resource positions

// Option B: Uniform array approach in CSM shader
// Pass mineral/gas positions as uniform vec2 array, compute distance in fragment shader
// and blend a subtle tint color when within radius

// Recommended: Option A for simplicity -- modify the vertex color generation
// loop in Terrain.tsx to add tints near known resource positions.
// MineralPatches.tsx already has hardcoded positions that can be imported.
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| SelectiveBloom with refs | luminanceThreshold + toneMapped={false} | postprocessing v6.30+ | No need for SelectiveBloom component or mesh refs; threshold-based is simpler and more performant |
| SSAO only | N8AO available as alternative | 2023+ (n8ao v1.x) | N8AO has better temporal stability; bundled in @react-three/postprocessing |
| onBeforeCompile for material extension | three-custom-shader-material | CSM v5+ (2022) | Clean API, React component, no regex injection |
| THREE.LinearToneMapping / Reinhard | ACES Filmic or AgX | Three.js r152+ | ACES Filmic is industry standard; AgX (newer) is more neutral |
| PCFShadowMap | PCFSoftShadowMap + PCSS (drei SoftShadows) | drei v9+ | PCSS produces realistic contact-hardening shadows |

**Deprecated/outdated:**
- `SelectiveBloom` component: Mostly unnecessary -- use luminanceThreshold + toneMapped={false} instead. SelectiveBloom still exists but is overkill for this use case.
- `unpackRGBAToDepth` in PCSS shaders: Removed in Three.js r182. Not relevant to us (r171) but a future upgrade concern.

## Open Questions

1. **SSAO vs N8AO for subtle AO**
   - What we know: SSAO is simpler, N8AO is higher quality with manual disposal. Both available.
   - What's unclear: For "subtle crevice darkening" (the decision), is SSAO sufficient or does N8AO's temporal stability matter?
   - Recommendation: Start with SSAO. It's simpler and sufficient for subtle AO. Switch to N8AO only if visual quality is insufficient. (Claude's discretion area)

2. **Terrain shader: CSM vertex shader vs useEffect for elevation**
   - What we know: Current Terrain.tsx uses useEffect to modify PlaneGeometry vertex Y positions. CSM could handle this in vertex shader via `csm_Position`.
   - What's unclear: Whether moving elevation to CSM vertex shader simplifies or complicates the code.
   - Recommendation: Keep elevation in useEffect (already working), use CSM fragment shader only for color noise + edge fade + tints. Simpler, fewer variables.

3. **Resource ground tint implementation**
   - What we know: Need subtle color tinting on ground near mineral/gas positions.
   - What's unclear: Whether to bake tints into vertex colors or compute in CSM fragment shader.
   - Recommendation: Bake into vertex colors alongside existing elevation coloring (Option A). The positions are static and known. Avoids extra uniforms and shader complexity.

4. **Exact SSAO radius for 96x96 map**
   - What we know: N8AO docs say radius should be 1-2 magnitudes less than scene scale. Scene is ~96 units across.
   - What's unclear: Exact optimal value.
   - Recommendation: Start with radius=5 (roughly 5% of scene), intensity=1.5. Tune visually. (Claude's discretion area)

## Sources

### Primary (HIGH confidence)
- [react-postprocessing.docs.pmnd.rs/effects/bloom](https://react-postprocessing.docs.pmnd.rs/effects/bloom) - Bloom API, selective bloom via luminanceThreshold + toneMapped
- [react-postprocessing.docs.pmnd.rs/effects/ssao](https://react-postprocessing.docs.pmnd.rs/effects/ssao) - SSAO API, dual-radius recommendation
- [react-postprocessing.docs.pmnd.rs/effects/tone-mapping](https://react-postprocessing.docs.pmnd.rs/effects/tone-mapping) - ToneMapping API, ToneMappingMode enum
- [react-postprocessing.docs.pmnd.rs/introduction](https://react-postprocessing.docs.pmnd.rs/) - EffectComposer setup, effect merging
- [drei.docs.pmnd.rs/shaders/soft-shadows](https://drei.docs.pmnd.rs/shaders/soft-shadows) - SoftShadows PCSS component API
- [github.com/FarazzShaikh/THREE-CustomShaderMaterial](https://github.com/FarazzShaikh/THREE-CustomShaderMaterial) - CSM API, csm_Position/csm_DiffuseColor variables
- npm info: `@react-three/postprocessing@3.0.4` peer deps verified (R3F >=9.0.0, React >=19, Three >= 0.156.0)
- npm info: `@react-three/postprocessing@3.0.4` dependencies include `n8ao@^1.9.4`, `postprocessing@^6.36.6`

### Secondary (MEDIUM confidence)
- [deepwiki.com/pmndrs/react-postprocessing/5.2-advanced-rendering-effects](https://deepwiki.com/pmndrs/react-postprocessing/5.2-advanced-rendering-effects) - N8AO quality presets, disposal requirements
- [github.com/pmndrs/react-three-fiber/issues/1547](https://github.com/pmndrs/react-three-fiber/issues/1547) - Canvas `flat` prop + tone mapping interaction
- [github.com/N8python/n8ao](https://github.com/N8python/n8ao) - N8AO aoRadius/intensity guidance
- [github.com/pmndrs/drei/issues/2583](https://github.com/pmndrs/drei/issues/2583) - SoftShadows broken in Three.js r182+ (NOT our version, r171 is safe)

### Tertiary (LOW confidence)
- Web search results for terrain noise patterns -- general GLSL knowledge, not library-specific
- Web search results for shadow bias tuning -- general Three.js knowledge

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - Verified via npm info, official docs, peer dep compatibility confirmed
- Architecture patterns: HIGH - EffectComposer + Bloom + SSAO + ToneMapping is the documented standard pattern
- Pitfalls: HIGH - Bloom/toneMapped gotcha verified in official docs; EffectComposer tone mapping behavior confirmed across multiple sources
- Terrain shader approach: MEDIUM - CSM is well-documented but the specific terrain noise + edge fade integration is custom work requiring implementation judgment

**Research date:** 2026-02-20
**Valid until:** 2026-03-20 (stable ecosystem, 30-day window)
