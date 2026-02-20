---
phase: 30-lighting-terrain-post-processing
plan: 02
subsystem: ui
tags: [three.js, glsl, csm, shader, terrain, noise, post-processing]

# Dependency graph
requires:
  - phase: 30-01
    provides: three-custom-shader-material npm dependency
  - phase: 29
    provides: verified Terrain.tsx with elevation and obstacle logic
provides:
  - CSM terrain shader with noise variation, edge fade, and resource tints
  - Muted neutral terrain palette (gray/tan) for team color contrast
affects: [30-lighting-terrain-post-processing, bloom-post-processing]

# Tech tracking
tech-stack:
  added: []
  patterns: [CSM shader pattern for terrain, module-level GLSL strings, hash-based noise in fragment shader]

key-files:
  created: []
  modified: [viewer/src/components/Terrain.tsx]

key-decisions:
  - "Elevation stays in JS useEffect (not vertex shader) to avoid geometry/collision mismatch"
  - "Hash-based noise in GLSL rather than external noise library -- 4 lines, no dependency"
  - "Resource positions hardcoded in Terrain.tsx (static data, avoids cross-component coupling)"
  - "Muted neutral palette: low=#8b8578, high=#a09888, obstacle=#5c564e"

patterns-established:
  - "CSM shader pattern: module-level GLSL strings + useMemo uniforms + CustomShaderMaterial component"
  - "Edge fade via smoothstep on distance from map center in fragment shader"

# Metrics
duration: 3min
completed: 2026-02-20
---

# Phase 30 Plan 02: Terrain Shader Summary

**CSM terrain with hash noise variation, smoothstep edge fade, and resource ground tints using three-custom-shader-material**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-20T21:53:31Z
- **Completed:** 2026-02-20T21:56:04Z
- **Tasks:** 1
- **Files modified:** 1

## Accomplishments
- Replaced flat meshStandardMaterial with CustomShaderMaterial extending MeshStandardMaterial
- Added GLSL simplex noise for subtle terrain color variation (~4% amplitude at 0.5 scale)
- Added smoothstep edge fade at map boundaries (4-unit fade zone, transparent at edges)
- Added faint blue tint near mineral patches and green near gas geysers (10% blend, 2.5 unit radius)
- Updated terrain palette to muted neutral gray/tan so team colors pop
- Fixed pre-existing vertex elevation bug and added computeVertexNormals()

## Task Commits

Each task was committed atomically:

1. **Task 1: CSM terrain with noise, edge fade, and resource tints** - `b504843` (feat)

**Plan metadata:** [pending]

## Files Created/Modified
- `viewer/src/components/Terrain.tsx` - CSM terrain shader with noise, edge fade, resource tints, muted palette

## Decisions Made
- Kept elevation computation in useEffect (JS-side) rather than moving to CSM vertex shader -- avoids geometry/collision misalignment since Three.js raycasting uses CPU geometry
- Used inline hash-based pseudo-noise (4 lines of GLSL) instead of importing an external noise library
- Hardcoded mineral and gas positions directly in Terrain.tsx rather than importing from MineralPatches.tsx -- these are static data and avoiding cross-component coupling is cleaner
- Chose muted neutral palette (warm gray/tan) over the previous dark blue-gray, so team colors (red/blue) have maximum contrast

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed vertex elevation index bug**
- **Found during:** Task 1 (reviewing existing code)
- **Issue:** Original code used `positionIndex = vertexIndex * 3` in `position.setY(positionIndex, ...)` but `setY` takes vertex index, not component offset. This caused elevation to be applied to wrong vertices (3x offset)
- **Fix:** Changed to `position.setY(vertexIndex, elev * 0.5)` using correct vertex index
- **Files modified:** viewer/src/components/Terrain.tsx
- **Verification:** TypeScript compiles, build succeeds
- **Committed in:** b504843 (part of task commit)

**2. [Rule 2 - Missing Critical] Added computeVertexNormals()**
- **Found during:** Task 1 (implementing elevation)
- **Issue:** After modifying vertex Y positions for elevation, normals were not recomputed, causing incorrect lighting on elevated terrain
- **Fix:** Added `geometry.computeVertexNormals()` after setting vertex positions and colors
- **Files modified:** viewer/src/components/Terrain.tsx
- **Verification:** Build succeeds
- **Committed in:** b504843 (part of task commit)

---

**Total deviations:** 2 auto-fixed (1 bug, 1 missing critical)
**Impact on plan:** Both fixes necessary for correct terrain rendering. No scope creep.

## Issues Encountered
- CSM import path `three-custom-shader-material/react` not exposed in package exports -- fixed by using `three-custom-shader-material` (default export is the React component)

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- CSM terrain shader complete and ready for post-processing (bloom will not affect terrain since no emissive/toneMapped override)
- Muted palette established as baseline for team color contrast testing
- Edge fade provides clean map boundary for camera framing

---
*Phase: 30-lighting-terrain-post-processing*
*Completed: 2026-02-20*
