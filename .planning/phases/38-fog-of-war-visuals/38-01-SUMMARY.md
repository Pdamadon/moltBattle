---
phase: 38-fog-of-war-visuals
plan: 01
subsystem: ui
tags: [three.js, datatexture, csm-shader, fog-of-war, glsl, zustand]

# Dependency graph
requires:
  - phase: 36-protocol-extensions
    provides: visibility_grid field in ObserveMessage (server-side fog computation)
provides:
  - visibilityGrid stored in gameStore from each observation
  - DataTexture fog overlay on terrain CSM shader (15% brightness for hidden cells)
  - Per-frame fog sync via useFrame (no React re-renders)
affects: [38-02 (unit fog filtering if needed), minimap fog overlay (future)]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "DataTexture at module scope updated imperatively in useFrame (not React state)"
    - "CSM fragment shader extended with sampler2D uniform for fog overlay"

key-files:
  created: []
  modified:
    - viewer/src/store/gameStore.ts
    - viewer/src/components/Terrain.tsx

key-decisions:
  - "RedFormat + UnsignedByteType for single-channel fog DataTexture (not deprecated LuminanceFormat)"
  - "NearestFilter for crisp tile boundaries (LinearFilter soft edges deferred)"
  - "15% brightness for hidden terrain (dark but not fully black, RTS convention)"
  - "Module-scope fogData/fogTexture updated in useFrame via getState() (zero React re-renders)"

patterns-established:
  - "DataTexture fog pattern: module-scope Uint8Array + DataTexture, synced from store in useFrame"

# Metrics
duration: 2min
completed: 2026-02-23
---

# Phase 38 Plan 01: Fog of War Terrain Darkening Summary

**96x96 DataTexture fog overlay on terrain CSM shader, synced per-frame from server visibility_grid via gameStore**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-23T19:22:02Z
- **Completed:** 2026-02-23T19:24:15Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Terrain tiles outside team visibility grid are darkened to 15% brightness via CSM fragment shader
- Observer/replay perspective shows full terrain (empty visibility grid = all visible)
- Fog overlay updates every frame as units move and visibility changes
- Zero React re-renders from fog updates (DataTexture updated imperatively in useFrame)

## Task Commits

Each task was committed atomically:

1. **Task 1: Store visibility_grid in gameStore** - `e45fa6f` (feat)
2. **Task 2: Add DataTexture fog overlay to Terrain CSM shader** - `96aed0c` (feat)

## Files Created/Modified
- `viewer/src/store/gameStore.ts` - Added visibilityGrid field (interface, initialState, updateFromObservation)
- `viewer/src/components/Terrain.tsx` - Added fog DataTexture at module scope, uFogTexture uniform, GLSL fog sampling, useFrame sync loop

## Decisions Made
- Used THREE.RedFormat (not deprecated LuminanceFormat) with .r channel sampling in GLSL
- NearestFilter for crisp tile-level fog boundaries (switch to LinearFilter is one-line change)
- 15% brightness for hidden cells (0.15 mix factor) -- dark enough to clearly indicate fog, bright enough to see terrain features underneath
- Module-scope fogData/fogTexture avoids recreation per render; useFrame with getState() avoids React subscriptions

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Terrain fog overlay is complete and wired end-to-end
- Plan 02 (unit fog filtering / minimap) can build on the visibilityGrid field in gameStore
- Server already fog-filters entities; viewer trusts the filtered entity list
- NearestFilter -> LinearFilter upgrade available as a one-line change if soft edges are preferred

---
*Phase: 38-fog-of-war-visuals*
*Completed: 2026-02-23*
