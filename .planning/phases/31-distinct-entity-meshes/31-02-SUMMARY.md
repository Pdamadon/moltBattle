---
phase: 31-distinct-entity-meshes
plan: 02
subsystem: ui
tags: [react-three-fiber, three.js, composed-meshes, bloom, buildings, emissive]

# Dependency graph
requires:
  - phase: 30-lighting-terrain-postprocessing
    provides: "Bloom post-processing with luminanceThreshold=1"
provides:
  - "8 distinct composed building mesh components (BuildingMesh dispatcher)"
  - "BUILDING_HEIGHTS and BUILDING_FOOTPRINTS lookup constants"
  - "Construction Bloom glow via emissiveIntensity>1 + toneMapped=false"
  - "Updated getBuildingCenter() using per-type heights"
affects: [32-particle-effects, visual-polish, health-bars, production-indicators]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Composed building meshes: group + child mesh pattern for low-count entities"
    - "teamMat helper: conditional Bloom material props (emissive, toneMapped, opacity)"
    - "Building mesh dispatcher: switch on buildingType string to render specific component"

key-files:
  created:
    - "viewer/src/meshes/buildingMeshes.tsx"
  modified:
    - "viewer/src/components/Buildings.tsx"

key-decisions:
  - "Y-scale on group for construction progress (uniform scale on all composed children)"
  - "Dark accent parts (#444444) do NOT receive Bloom glow (static color, no emissive)"
  - "FallbackMesh for unknown building types (simple box, prevents crashes)"

patterns-established:
  - "Building mesh pattern: each type is a private component with BuildingMeshProps, dispatched by BuildingMesh"
  - "Material helper pattern: teamMat() centralizes Bloom vs normal material props"

# Metrics
duration: 2min
completed: 2026-02-20
---

# Phase 31 Plan 02: Distinct Building Meshes Summary

**8 composed multi-mesh building types with team colors, construction Y-scale, and Bloom glow for constructing buildings**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-20T23:08:58Z
- **Completed:** 2026-02-20T23:11:15Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- 8 building types (TownHall, Barracks, Armory, TechLab, Refinery, Turret, SupplyDepot, Watchtower) each have visually distinct composed silhouettes
- Constructing buildings glow with Bloom via emissiveIntensity=2.5 + toneMapped=false (deferred Phase 30 requirement delivered)
- Construction progress scales entire composed group via Y-scale
- getBuildingCenter() returns correct per-type heights for HealthBars and ProductionIndicators

## Task Commits

Each task was committed atomically:

1. **Task 1: Create building mesh components with 8 distinct composed shapes** - `eda1d37` (feat)
2. **Task 2: Integrate BuildingMesh into Buildings.tsx and update getBuildingCenter** - `0c996e9` (feat)

**Plan metadata:** (pending)

## Files Created/Modified
- `viewer/src/meshes/buildingMeshes.tsx` - 8 building type components + FallbackMesh, BUILDING_HEIGHTS, BUILDING_FOOTPRINTS, BuildingMesh dispatcher
- `viewer/src/components/Buildings.tsx` - Uses BuildingMesh for composed rendering, updated getBuildingCenter() with per-type heights

## Decisions Made
- Y-scale on `<group>` for construction progress: uniformly scales all children in the composed building. Simple and effective for v1; could upgrade to progressive part reveal later.
- Dark accent parts (doors, chimneys, antennas, barrels, pipes, railings) use static #444444 and do NOT receive Bloom glow. This keeps accent details visible during construction without overwhelming glow.
- FallbackMesh (simple box) handles unknown building types gracefully instead of returning null.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All 8 building types render with distinct composed silhouettes
- HealthBars.tsx and ProductionIndicators.tsx continue to work without changes (getBuildingCenter signature preserved)
- Bloom glow integrates with Phase 30 EffectComposer (luminanceThreshold=1, emissiveIntensity=2.5 > threshold)
- Ready for Phase 32 or further visual polish

---
*Phase: 31-distinct-entity-meshes*
*Completed: 2026-02-20*
