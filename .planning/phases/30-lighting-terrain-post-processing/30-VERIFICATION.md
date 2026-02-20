---
phase: 30-lighting-terrain-post-processing
verified: 2026-02-20T22:30:00Z
status: gaps_found
score: 12/14 must-haves verified
gaps:
  - truth: "Units and buildings cast soft shadows on the terrain"
    status: partial
    reason: "Units have castShadow/receiveShadow and cast shadows. Buildings.tsx has neither castShadow nor receiveShadow — explicitly excluded from this phase per the plan (reserved for Phase 31). Shadow infrastructure is fully in place (Canvas shadows, SoftShadows, directional light castShadow), so only buildings are missing."
    artifacts:
      - path: "viewer/src/components/Buildings.tsx"
        issue: "No castShadow or receiveShadow props on mesh. emissiveIntensity correctly below Bloom threshold at 0.5."
    missing:
      - "castShadow and receiveShadow props on the Buildings mesh element"
  - truth: "Constructing buildings glow with Bloom"
    status: failed
    reason: "Buildings.tsx has emissiveIntensity={isConstructing ? 0.5 : 0}. The Bloom luminanceThreshold is 1.0, so 0.5 is below the threshold and construction glow does NOT produce Bloom. The plan explicitly noted this as a deliberate deferral to Phase 31 ('Buildings NOT modified -- construction glow emissiveIntensity=0.5 is below threshold'). The truth as stated is not achieved."
    artifacts:
      - path: "viewer/src/components/Buildings.tsx"
        issue: "emissiveIntensity=0.5 on constructing meshStandardMaterial is below Bloom luminanceThreshold=1.0. No toneMapped={false} set."
    missing:
      - "emissiveIntensity > 1.0 on constructing building material (or separate bloom-targeted mesh)"
      - "toneMapped={false} on the constructing building material"
---

# Phase 30: Lighting, Terrain & Post-Processing Verification Report

**Phase Goal:** Add three-point lighting with shadows, post-processing (Bloom, tone mapping, AO), and terrain visual improvements (texture variation, high ground elevation, boundary fade, resource ground tints) to the 3D viewer.
**Verified:** 2026-02-20T22:30:00Z
**Status:** gaps_found
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| #  | Truth | Status | Evidence |
|----|-------|--------|----------|
| 1  | Scene has three-point lighting: ambient (warm tint), directional key (high noon, warm), fill light (cool) | VERIFIED | Viewer.tsx L21-40: ambientLight #fdf4e3@0.4, directionalLight #fff5e6@1.2 from [50,80,40], directionalLight #e0e8ff@0.3 from [-30,40,-20] |
| 2  | Units and buildings cast soft shadows on the terrain | PARTIAL | Units have castShadow/receiveShadow (Units.tsx L76-77). Buildings.tsx has neither prop. Terrain has receiveShadow. Shadow infrastructure (Canvas shadows, SoftShadows, directional castShadow) fully in place. |
| 3  | Mineral patches and gas geysers glow with Bloom post-processing | VERIFIED | MineralPatches.tsx: mineral emissiveIntensity=2.0 + toneMapped={false} (L54-55); gas emissiveIntensity=2.5 + toneMapped={false} (L69-70, L81). Both exceed luminanceThreshold=1. |
| 4  | Constructing buildings glow with Bloom | FAILED | Buildings.tsx L91: emissiveIntensity=0.5 is below luminanceThreshold=1.0. No toneMapped={false}. Plan explicitly deferred this to Phase 31. |
| 5  | Non-emissive elements (terrain, regular buildings, units) do NOT bloom | VERIFIED | Terrain: no toneMapped override. Units: no emissive/toneMapped. Buildings (non-constructing): emissiveIntensity=0. All correctly excluded from Bloom. |
| 6  | Scene uses ACES Filmic tone mapping via EffectComposer | VERIFIED | Viewer.tsx L3-4, L56-60: EffectComposer with ToneMapping mode={ToneMappingMode.ACES_FILMIC} as last child |
| 7  | Subtle ambient occlusion darkens crevices and ground contacts | VERIFIED | Viewer.tsx L58: SSAO blendFunction={BlendFunction.MULTIPLY} samples={16} radius={5} intensity={1.5} |
| 8  | Grid overlay is removed from the scene | VERIFIED | Full grep of viewer/src shows zero Grid usage in 3D components. Only CartesianGrid in EloChart (chart lib, unrelated). |
| 9  | Terrain ground has subtle color variation (noise texture), not flat uniform color | VERIFIED | Terrain.tsx L43-64: hash-based GLSL noise at 0.5 scale, ~4% amplitude applied via csm_DiffuseColor.rgb |
| 10 | High ground is physically elevated above low ground with visible cliff edges | VERIFIED | Terrain.tsx L118-242: useEffect sets vertex Y positions via position.setY(vertexIndex, elev * 0.5) for high ground regions. computeVertexNormals() called for correct lighting. |
| 11 | Map edges fade to transparent/dark void instead of hard cutoff | VERIFIED | Terrain.tsx L66-72: smoothstep edge fade from 44 to 48 units from center applied to csm_DiffuseColor.a. transparent={true} on CustomShaderMaterial. |
| 12 | Mineral patch and gas geyser locations have subtle ground tinting | VERIFIED | Terrain.tsx L74-99: blue #3b82f6 at 10% blend within 2.5 units of mineral positions; green #10b981 at 10% blend near gas positions. Uniforms passed via useMemo. |
| 13 | Terrain palette is muted neutral (gray/tan) so team colors pop | VERIFIED | Terrain.tsx L216-218: lowGround=#8b8578 (warm gray/tan), highGround=#a09888 (lighter warm gray), obstacle=#5c564e (dark brown-gray). |
| 14 | Obstacles (cliff walls, rock walls) are visually distinct from walkable ground | VERIFIED | Terrain.tsx L226-231: walkable[idx]===0 uses obstacleColor #5c564e, distinct from both lowGround and highGround. Cliff wall/center rock wall cells set as non-walkable. |

**Score:** 12/14 truths verified (2 gaps: 1 partial, 1 failed)

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `viewer/src/components/Viewer.tsx` | Three-point lighting, SoftShadows, EffectComposer pipeline | VERIFIED | 63 lines. Imports and renders all required elements. Contains EffectComposer with Bloom, SSAO, ToneMapping. |
| `viewer/src/components/MineralPatches.tsx` | HDR emissive materials for Bloom targeting | VERIFIED | 88 lines. toneMapped={false} + emissiveIntensity=2.0/2.5 on all resource meshes. |
| `viewer/src/components/ResourceNodes.tsx` | HDR emissive materials for Bloom targeting | VERIFIED | 59 lines. toneMapped={!node.active} (false for active), emissiveIntensity=2.0 for active nodes. |
| `viewer/src/components/Terrain.tsx` | CSM terrain with noise, elevation, edge fade, resource tints | VERIFIED | 262 lines. Full CustomShaderMaterial implementation with GLSL shaders, useMemo uniforms. |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| Viewer.tsx | @react-three/postprocessing | EffectComposer with Bloom, SSAO, ToneMapping | WIRED | Imported L3-4, rendered L56-60 as last child in Canvas |
| MineralPatches.tsx | Bloom effect | toneMapped={false} + emissiveIntensity > 1 | WIRED | toneMapped={false} L55/70/81, emissiveIntensity=2.0/2.5 exceed luminanceThreshold=1 |
| ResourceNodes.tsx | Bloom effect | toneMapped={false} + emissiveIntensity > 1 | WIRED | toneMapped={!node.active} evaluates to false for active nodes; emissiveIntensity=2.0 |
| Terrain.tsx | three-custom-shader-material | CSM extending MeshStandardMaterial with custom GLSL | WIRED | Import L3, CustomShaderMaterial JSX L252-259 with vertexShader, fragmentShader, uniforms |
| Terrain.tsx fragment shader | noise variation | hash-based GLSL noise at 0.5 scale | WIRED | GLSL noise() fn L48-57, sampled at L61-64 |
| Terrain.tsx fragment shader | edge fade | smoothstep on distance from map center | WIRED | L66-72, csm_DiffuseColor.a *= edgeFade |
| Terrain.tsx fragment shader | resource tints | uMineralPositions/uGasPositions uniforms | WIRED | Uniforms defined useMemo L107-116, consumed in GLSL L74-99 |
| Buildings.tsx | Shadow system | castShadow/receiveShadow | NOT WIRED | No shadow props on building mesh. Deliberate deferral per plan. |

### Requirements Coverage

No explicit REQUIREMENTS.md phase mapping was checked — verification done against plan must_haves directly.

### Anti-Patterns Found

| File | Pattern | Severity | Impact |
|------|---------|----------|--------|
| None found | — | — | — |

No TODO, FIXME, placeholder, stub patterns, or empty returns found in any of the four key files.

### Human Verification Required

#### 1. Bloom Glow Visible on Resources

**Test:** Run `cd viewer && npm run dev`, open the viewer in a browser with a live game. Observe mineral patch cones (blue) and gas geyser cylinders (green).
**Expected:** Blue and green glowing halos visible around resource meshes. Terrain and unit meshes have no glow.
**Why human:** Visual bloom effect requires rendered output; cannot verify from shader code alone.

#### 2. Soft Shadows Under Entities

**Test:** In the running viewer, observe units and mineral/gas patches on the terrain.
**Expected:** Soft shadow penumbra visible under entities on terrain. Shadow edges are soft/blurred, not sharp.
**Why human:** PCSS softness is a visual quality that requires rendered output to confirm.

#### 3. Terrain Noise Variation Visible

**Test:** In the running viewer, zoom out to see full terrain. Compare walkable ground areas.
**Expected:** Subtle irregular color variation visible across ground tiles — not a perfectly uniform flat color.
**Why human:** Noise amplitude is ~4%, which is intentionally subtle. Must visually confirm it's perceptible.

#### 4. Edge Fade at Map Boundaries

**Test:** In the running viewer, look at map corners and edges.
**Expected:** Terrain gradually fades to transparent at the map perimeter (approximately 4 units from edge). No hard cutoff.
**Why human:** Alpha transparency fade requires visual confirmation of smooth gradient.

#### 5. Resource Ground Tints Perceptible

**Test:** In the running viewer, zoom into a mineral cluster or gas geyser location.
**Expected:** Very faint blue tint on terrain within ~2.5 units of minerals; faint green tint near gas. Subtle but present.
**Why human:** 10% tint blend is intentionally minimal. Must visually confirm it's noticeable.

#### 6. ACES Filmic Tone Mapping Applied

**Test:** Compare overall scene warm/color appearance. Observe that very bright areas (emissive resources) do not blow out to pure white.
**Expected:** Warm, filmic look with preserved detail in highlights. Scene does not appear washed out.
**Why human:** Tone mapping is a subtle overall scene quality that requires visual evaluation.

### Gaps Summary

Two truths fail verification:

**Gap 1 (Partial): "Units and buildings cast soft shadows"** — The shadow system infrastructure is fully in place and working for units and resource meshes. Buildings.tsx was deliberately excluded from modification in this phase per the plan's explicit decision to leave it for Phase 31. Buildings mesh has no `castShadow` or `receiveShadow` props, so buildings do not cast or receive shadows. This is a known deliberate gap, not an implementation error.

**Gap 2 (Failed): "Constructing buildings glow with Bloom"** — This truth was listed in the plan must_haves but was contradicted by the plan's own implementation decision. The plan explicitly said "Buildings NOT modified -- construction glow emissiveIntensity=0.5 is below threshold, correctly excluded from Bloom." The emissiveIntensity of 0.5 in Buildings.tsx is below the Bloom luminanceThreshold of 1.0, so constructing buildings produce a visible yellow glow but do NOT produce Bloom post-processing glow. This was intentionally deferred to Phase 31 but the must_have truth was not updated to reflect the decision.

Both gaps are rooted in the same root cause: Buildings.tsx was intentionally not modified in Phase 30, pending Phase 31 VFX work.

---

_Verified: 2026-02-20T22:30:00Z_
_Verifier: Claude (gsd-verifier)_
