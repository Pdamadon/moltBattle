---
phase: 15-viewer-update
plan: 04
subsystem: ui
tags: [threejs, react, typescript, viewer, instanced-rendering]

# Dependency graph
requires:
  - phase: 15-01
    provides: "UnitSnapshot with unit_type string field supporting all 9 v2.0 types"
  - phase: 10-01
    provides: "8 v2.0 unit types (worker, marine, marauder, tank, firebat, scout, disruptor, sniper)"
provides:
  - "Instanced rendering for all 9 unit types with visually distinct geometries"
  - "v1.0 backwards compatibility (skirmisher -> marine mapping)"
  - "Null-safe unit type handling for future-proofing"
affects: [15-05]

# Tech tracking
tech-stack:
  added: []
  patterns: ["Unit type backwards compatibility mapping for replay versioning"]

key-files:
  created: []
  modified: ["viewer/src/components/Units.tsx"]

key-decisions:
  - "Each unit type has unique geometry: worker (cube), marine (box), marauder (chunky), tank (long vehicle), firebat (wide), scout (sphere), disruptor (octahedron), sniper (cylinder)"
  - "Map skirmisher -> marine for v1.0 replay compatibility"
  - "Silently ignore unknown unit types for graceful degradation"

patterns-established:
  - "Geometry selection: unit role determines shape (worker=cube, infantry=box, vehicle=long, tech=octahedron, fast=sphere)"
  - "v1.0 compatibility: map deprecated types to replacements before geometry lookup"

# Metrics
duration: 1min
completed: 2026-02-16
---

# Phase 15 Plan 04: Unit Rendering Summary

**3D viewer renders all 9 v2.0 unit types with distinct geometries using instanced rendering (worker through sniper), with v1.0 skirmisher backwards compatibility**

## Performance

- **Duration:** 1 min (58 seconds)
- **Started:** 2026-02-16T01:23:45Z
- **Completed:** 2026-02-16T01:24:43Z
- **Tasks:** 1
- **Files modified:** 1

## Accomplishments
- Updated UNIT_GEOMETRIES with all 9 v2.0 unit types, each with distinct visual shape
- Worker: small cube (0.4³) for economic unit identification
- Marine: standard infantry box (0.5×0.6×0.5) replacing v1.0 skirmisher
- Marauder: chunky armored box (0.65×0.55×0.65) for heavy infantry
- Tank: long vehicle box (0.7×0.5×0.9) with extended depth
- Firebat: wide short box (0.6×0.5×0.55) for close-range unit
- Scout: fast rounded sphere (0.35 radius) for mobility
- Disruptor: energy octahedron (0.45) for tech/energy unit
- Sniper: tall thin cylinder (0.2×0.8) for range/precision unit
- v1.0 backwards compatibility: skirmisher maps to marine for replay support

## Task Commits

Each task was committed atomically:

1. **Task 1: Update Units.tsx with 9 unit type geometries and grouping** - `e002606` (feat)

## Files Created/Modified
- `viewer/src/components/Units.tsx` - Updated UNIT_GEOMETRIES with 9 unit types and unitsByType grouping logic with v1.0 compatibility

## Decisions Made
- Each unit has visually distinct geometry for at-a-glance identification during gameplay
- Worker uses smallest geometry (0.4 cube) to distinguish from combat units
- Marine, marauder, firebat use box geometries with varied proportions (height/width/depth ratios)
- Tank uses longest geometry (0.9 depth) to show vehicle profile
- Scout uses sphere for fast/agile visual identity
- Disruptor uses octahedron for energy/tech unit aesthetic
- Sniper uses tall cylinder (height 0.8) for long-range sniper visual identity
- Skirmisher -> marine mapping preserves v1.0 replay compatibility

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Units.tsx ready for 9 unit types
- TypeScript compiles clean, production build succeeds (1.91s)
- All unit types have distinct geometries for player identification
- v1.0 replays supported via skirmisher -> marine mapping
- Ready for Phase 15 Plan 05 (Buildings.tsx update with 8 building types)

---
*Phase: 15-viewer-update*
*Completed: 2026-02-16*
