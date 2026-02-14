---
phase: 04-3d-viewer-event-streaming
plan: 04
subsystem: ui
tags: [react, three.js, r3f, instanced-meshes, interpolation, rendering]

# Dependency graph
requires:
  - phase: 04-03
    provides: Interpolation buffer for smooth 60fps position updates
  - phase: 04-02
    provides: ResourceNodeSnapshot in protocol types and observations
  - phase: 04-01
    provides: R3F viewer foundation, grid scene, TypeScript types

provides:
  - Units render with type-specific 3D shapes and team colors
  - Control points render with ownership indicators and capture radius rings
  - Resource nodes render with active/depleted states and channeling indicators
  - Instanced mesh rendering for performance (one mesh per unit type)
  - Smooth 60fps unit movement via interpolation buffer integration

affects: [04-05-health-bars, 04-06-effects-visualization, future-viewer-enhancements]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - Instanced mesh rendering for entity groups (performance optimization)
    - Type-based geometry selection for unit visual distinction
    - Team color system (blue/red) with dead unit gray override
    - Reusable THREE objects in useFrame to avoid GC pressure

key-files:
  created:
    - viewer/src/components/Units.tsx
    - viewer/src/components/ControlPoints.tsx
    - viewer/src/components/ResourceNodes.tsx
    - viewer/src/components/Battlefield.tsx
  modified:
    - viewer/src/components/Viewer.tsx

key-decisions:
  - "Unit geometries: Tank=Box(0.7×0.7×0.9), Skirmisher=Box(0.5×0.5×0.7), Disruptor=Octahedron(0.45), Scout=Sphere(0.35)"
  - "Team colors: blue (#3b82f6) for team 0, red (#ef4444) for team 1, gray (#666666) for dead units"
  - "Control point cylinder (1.2 radius, 0.3 height) with ring indicator showing 2.0 capture radius"
  - "Resource nodes as cones with green emissive for active, dark gray for depleted"
  - "Instanced meshes group units by type for efficient rendering"

patterns-established:
  - "Instanced mesh pattern: Group entities by type, one InstancedMesh per group, update matrices in useFrame"
  - "Color management: Use tempColor/tempMatrix refs to avoid GC in animation loop"
  - "Team color mapping: Consistent blue/red scheme across all team-owned entities"

# Metrics
duration: 2min
completed: 2026-02-13
---

# Phase 04 Plan 04: 3D Entity Rendering Summary

**Units render as instanced meshes with team colors and type-specific shapes, control points show ownership, resource nodes display active/depleted states, all driven by interpolation buffer**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-13T21:58:57Z
- **Completed:** 2026-02-13T22:00:44Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments

- Units render with 4 distinct geometries (tank/skirmisher/disruptor/scout) and team colors (blue/red)
- Control points display ownership with cylinders and capture radius rings
- Resource nodes show active (green emissive) vs depleted (gray) states with channeling indicators
- Instanced mesh rendering provides efficient rendering for multiple units per type
- Smooth 60fps unit movement via integration with interpolation buffer from plan 04-03

## Task Commits

Each task was committed atomically:

1. **Task 1: Unit rendering with instanced meshes and interpolation** - `0ab90ab` (feat)
2. **Task 2: Control points, resource nodes, and scene composition** - `89b960e` (feat)

## Files Created/Modified

**Created:**
- `viewer/src/components/Units.tsx` - Instanced mesh unit rendering with interpolation, type-specific geometries, team colors
- `viewer/src/components/ControlPoints.tsx` - Control point cylinders with ownership colors and capture radius rings
- `viewer/src/components/ResourceNodes.tsx` - Resource node cones with active/depleted states and channeling indicators
- `viewer/src/components/Battlefield.tsx` - Scene composition grouping all entity components

**Modified:**
- `viewer/src/components/Viewer.tsx` - Added Battlefield to Canvas, added flat prop for color management

## Decisions Made

1. **Unit geometry selection**
   - Tank: BoxGeometry(0.7, 0.7, 0.9) - rectangular, sturdy appearance
   - Skirmisher: BoxGeometry(0.5, 0.5, 0.7) - smaller, agile appearance
   - Disruptor: OctahedronGeometry(0.45) - angular, unique shape
   - Scout: SphereGeometry(0.35) - round, fast-looking
   - Rationale: Distinct shapes provide instant visual recognition of unit types

2. **Team color scheme**
   - Team 0: #3b82f6 (blue)
   - Team 1: #ef4444 (red)
   - Dead units: #666666 (gray)
   - Rationale: Standard RTS color scheme, high contrast, gray clearly indicates death

3. **Instanced mesh architecture**
   - Group units by type, one InstancedMesh per type
   - Reusable tempMatrix and tempColor refs to avoid GC in useFrame
   - Rationale: Performance optimization for rendering many similar units

4. **Control point visual design**
   - Cylinder (1.2 radius, 0.3 height) at y=0.15
   - Ring indicator (1.8-2.0 radius) at y=0.01 with 0.2 opacity
   - Rationale: Clear ownership indication, visible capture radius for tactical awareness

5. **Resource node states**
   - Active: green (#48bb78) with 0.3 emissive intensity (glowing)
   - Depleted: dark gray (#4a5568), no emissive
   - Channeling: team-colored ring at base (0.6-0.8 radius, 0.5 opacity)
   - Rationale: Visual distinction between states critical for gameplay understanding

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - build succeeded on first attempt, all integrations worked as expected.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for Plan 04-05 (Health bars and UI overlays):**
- All entities rendering in 3D scene
- Unit positions updating smoothly via interpolation buffer
- Team colors and shapes established
- Component structure supports overlay additions

**Next steps:**
- Add health bars above units showing hp/max_hp
- Add UI overlays for VP, energy, match time
- Add event log for combat/capture notifications

**No blockers.** Entity rendering foundation complete.

---
*Phase: 04-3d-viewer-event-streaming*
*Completed: 2026-02-13*
