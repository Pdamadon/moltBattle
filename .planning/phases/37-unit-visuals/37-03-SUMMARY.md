---
phase: 37-unit-visuals
plan: 03
subsystem: viewer
tags: [three.js, r3f, InstancedMesh, RingGeometry, selection-circles, team-colors]

# Dependency graph
requires:
  - phase: 37-unit-visuals/01
    provides: "UNIT_SCALE constant, interpolationBuffer integration, per-type grouping pattern"
  - phase: 37-unit-visuals/02
    provides: "isDying state for instant circle removal on death"
provides:
  - "Team-colored selection circles under alive units"
  - "Ring size varies by unit type (scouts smallest, tanks largest)"
  - "Perspective-aware filtering (team view shows own units only)"
  - "Subtle idle pulse animation on selection rings"
affects: []

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "RingGeometry with rotateX(-PI/2) for ground-plane decals"
    - "MeshBasicMaterial with depthWrite:false and polygonOffset for z-fighting avoidance"
    - "Per-type InstancedMesh grouping (same pattern as Units.tsx)"

key-files:
  created:
    - viewer/src/components/SelectionCircles.tsx
  modified:
    - viewer/src/components/Battlefield.tsx

key-decisions:
  - "MeshBasicMaterial (not Standard) for circles -- no lighting needed for flat decals"
  - "depthWrite:false prevents z-fighting with terrain"
  - "Pulse via scale modulation (not opacity) since opacity is per-material, not per-instance"
  - "Perspective filtering: team_0/team_1 shows only own team, full shows all"

patterns-established:
  - "Ground decal pattern: RingGeometry + rotateX + MeshBasicMaterial(depthWrite:false)"

# Metrics
duration: 3min
completed: 2026-02-23
---

# Phase 37 Plan 03: Selection Circles Summary

**Team-colored selection circles under alive units with per-type ring sizing and perspective filtering**

## Performance

- **Duration:** 3 min
- **Completed:** 2026-02-23
- **Tasks:** 1 (+ human verification checkpoint)
- **Files modified:** 2 (1 created)

## Accomplishments
- Team-colored ring decals render on the ground under every alive unit
- Ring size varies by unit type (scout=0.22-0.28, tank=0.50-0.62, scaled by UNIT_SCALE=3)
- Perspective filtering: team views show only own team's circles, full/spectator shows all
- Circles disappear instantly when a unit dies (no fade)
- Subtle pulse animation on idle selection circles (scale oscillation)
- Uses MeshBasicMaterial with depthWrite:false to avoid z-fighting with terrain

## Task Commits

1. **Task 1: Create SelectionCircles component with ring geometry and team filtering** - `8141533` (feat)

## Files Created/Modified
- `viewer/src/components/SelectionCircles.tsx` - New component: InstancedMesh of RingGeometry circles grouped by unit type
- `viewer/src/components/Battlefield.tsx` - Mounts SelectionCircles in the scene after Units

## Decisions Made
- Used MeshBasicMaterial (no lighting) with transparent, depthWrite:false, polygonOffset for clean ground decals
- Per-type grouping with InstancedMesh (same pattern as Units.tsx) since ring sizes differ per type
- Pulse implemented as subtle scale modulation (3% at 2Hz) rather than opacity

## Deviations from Plan

- Outer glow ring (optional polish) was not implemented -- single ring baseline only

## Issues Encountered
- Unit type casing mismatch (PascalCase from replay, lowercase from live) -- fixed in follow-up commit ab81d69

## User Setup Required
None

## Next Phase Readiness
- All five VIS requirements (VIS-01 through VIS-05) now implemented
- Phase 37 is feature-complete pending verification

---
*Phase: 37-unit-visuals*
*Completed: 2026-02-23*
