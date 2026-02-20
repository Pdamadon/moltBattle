---
phase: 30-lighting-terrain-post-processing
plan: 01
subsystem: ui
tags: [three.js, postprocessing, bloom, ssao, tonemapping, lighting, shadows, react-three-fiber]

# Dependency graph
requires:
  - phase: 29-viewer-cleanup-win-condition
    provides: "Clean viewer with Battlefield scene, MineralPatches, ResourceNodes, Buildings components"
provides:
  - "EffectComposer pipeline (Bloom + SSAO + ACES Filmic ToneMapping)"
  - "Three-point lighting with PCSS soft shadows"
  - "HDR emissive materials on resource meshes for selective Bloom"
  - "@react-three/postprocessing and three-custom-shader-material dependencies"
affects:
  - 30-02 (terrain shader uses three-custom-shader-material installed here)
  - 31 (unit/building VFX will use Bloom pipeline and emissive patterns established here)

# Tech tracking
tech-stack:
  added:
    - "@react-three/postprocessing v3.0.4"
    - "three-custom-shader-material v6.4.0"
  patterns:
    - "toneMapped={false} + emissiveIntensity > luminanceThreshold for selective Bloom targeting"
    - "Three-point lighting: warm ambient, warm key (shadows), cool fill"
    - "EffectComposer ordering: Bloom -> SSAO -> ToneMapping (ToneMapping always last)"

key-files:
  created: []
  modified:
    - viewer/src/components/Viewer.tsx
    - viewer/src/components/MineralPatches.tsx
    - viewer/src/components/ResourceNodes.tsx
    - viewer/package.json

key-decisions:
  - "luminanceThreshold=1 for Bloom -- only HDR emissive meshes (toneMapped=false, emissiveIntensity>1) bloom"
  - "Buildings NOT modified -- construction glow emissiveIntensity=0.5 is below threshold, correctly excluded from Bloom"
  - "Grid overlay removed entirely (context decision: terrain texture will replace it in 30-02)"
  - "SSAO with BlendFunction.MULTIPLY for natural ambient occlusion darkening"

patterns-established:
  - "Selective Bloom: set toneMapped={false} and emissiveIntensity > 1.0 on meshes that should glow"
  - "Non-emissive meshes (buildings, units, terrain) are unaffected by Bloom due to luminanceThreshold=1"
  - "Post-processing pipeline order: Bloom (selective glow) -> SSAO (grounding) -> ToneMapping (final)"

# Metrics
duration: 5min
completed: 2026-02-20
---

# Phase 30 Plan 01: Lighting & Post-Processing Summary

**Three-point warm/cool lighting with PCSS soft shadows, EffectComposer pipeline (selective Bloom on resources, SSAO grounding, ACES Filmic tone mapping)**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-20T21:52:40Z
- **Completed:** 2026-02-20T21:57:40Z
- **Tasks:** 2
- **Files modified:** 5 (package.json, package-lock.json, Viewer.tsx, MineralPatches.tsx, ResourceNodes.tsx)

## Accomplishments
- Installed @react-three/postprocessing and three-custom-shader-material
- Replaced flat single-light setup with three-point lighting (warm ambient, warm key with 2048px shadow maps, cool fill)
- Added SoftShadows (PCSS) for natural shadow falloff on all castShadow entities
- Added EffectComposer pipeline: selective Bloom (luminanceThreshold=1), SSAO (multiply blend), ACES Filmic ToneMapping
- Updated mineral patches (emissiveIntensity=2.0) and gas geysers (emissiveIntensity=2.5) for HDR Bloom glow
- Updated active resource nodes (emissiveIntensity=2.0, toneMapped=false) for Bloom
- Removed Grid overlay from scene

## Task Commits

Each task was committed atomically:

1. **Task 1: Install dependencies and configure Canvas** - `1a1b2da` (chore)
2. **Task 2: Three-point lighting, soft shadows, EffectComposer, and material updates** - `45133ab` (feat)

## Files Created/Modified
- `viewer/package.json` - Added @react-three/postprocessing and three-custom-shader-material dependencies
- `viewer/package-lock.json` - Lock file updated with new dependency tree
- `viewer/src/components/Viewer.tsx` - Three-point lighting, SoftShadows, EffectComposer pipeline; removed Grid and flat prop
- `viewer/src/components/MineralPatches.tsx` - HDR emissive materials (toneMapped=false, increased emissiveIntensity) for selective Bloom
- `viewer/src/components/ResourceNodes.tsx` - Active nodes get HDR emissive (toneMapped=false, emissiveIntensity=2.0)

## Decisions Made
- luminanceThreshold=1 ensures only HDR emissive meshes bloom -- buildings/units with emissiveIntensity < 1 are unaffected
- Buildings.tsx left untouched per plan -- construction glow (0.5 intensity) correctly below Bloom threshold
- Grid removed entirely; terrain texture variation will replace spatial reference (handled by Plan 30-02)
- ToneMapping placed last in EffectComposer to prevent dark scene rendering

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Post-processing pipeline is active and ready for Plan 30-02 (terrain shader)
- three-custom-shader-material is installed for terrain CustomShaderMaterial usage
- Bloom pattern (toneMapped=false + high emissiveIntensity) is established for future VFX work in Phase 31
- Build passes clean, no TypeScript errors

---
*Phase: 30-lighting-terrain-post-processing*
*Completed: 2026-02-20*
