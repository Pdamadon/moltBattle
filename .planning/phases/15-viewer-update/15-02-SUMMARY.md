---
phase: 15
plan: 02
title: "96x96 Terrain with Elevation"
one-liner: "PlaneGeometry terrain mesh with vertex-based elevation (high ground 0.5 units, cliff walls, ramps at y=46..48)"
subsystem: viewer
status: complete
requires:
  - "14-03"
provides:
  - "96x96 terrain mesh with elevation matching Rust setup.rs"
  - "Viewer camera and controls updated for larger map"
affects:
  - "15-03"
  - "future replay viewer phases"
tech-stack:
  added:
    - "Three.js PlaneGeometry vertex manipulation"
  patterns:
    - "Float32Array elevation grid hardcoded from Rust setup"
    - "Uint8Array walkable flags for vertex coloring"
    - "Vertex color attributes for terrain features"
key-files:
  created:
    - viewer/src/components/Terrain.tsx
  modified:
    - viewer/src/components/Viewer.tsx
    - viewer/src/components/Battlefield.tsx
decisions: []
metrics:
  tasks: 2
  commits: 2
  duration: 109s
  completed: 2026-02-16
---

# Phase 15 Plan 02: 96x96 Terrain with Elevation Summary

## Overview

Created a 96x96 terrain component with elevation and updated the viewer from 64x64 to 96x96 to match the v2.0 map expansion.

**Purpose:** The v2.0 map is 96x96 (expanded from 64x64) with terrain elevation (high ground, ramps, cliffs). The viewer must render this larger map with visually distinct elevation levels. Terrain is static (set once during match setup), so the elevation data is hardcoded in the viewer to match the Rust setup_match layout.

**Result:** New Terrain.tsx component with PlaneGeometry vertex manipulation for elevation; updated Viewer.tsx camera and ground for 96x96.

## What Was Built

### Task 1: Created Terrain.tsx with 96x96 Elevation Mesh

**File:** `viewer/src/components/Terrain.tsx`

- PlaneGeometry with args [96, 96, 95, 95] (95 segments = 96 vertices per axis)
- Hardcoded elevation layout matching `src/simulation/setup.rs`:
  - Team 0 high ground: x=2..18, y=38..58 (elevation 1)
  - Team 1 high ground: x=78..94, y=38..58 (elevation 1)
  - Everything else: elevation 0
- Cliff wall obstacles:
  - Team 0 cliffs around high ground with ramp opening at y=46..48 on east side (x=18)
  - Team 1 cliffs mirrored with ramp opening at y=46..48 on west side (x=77)
- Center rock walls at x=36 and x=60 with gaps at y=44..52
- Vertex Y positions set to elevation * 0.5 units (high ground 0.5 units above low ground)
- Vertex colors distinguish terrain features:
  - Low ground: #2d3748 (dark gray)
  - High ground: #4a5568 (lighter gray)
  - Obstacles: #1a1a2e (very dark, almost black)
- Position at [48, 0, 48] with rotation [-PI/2, 0, 0]

**Commit:** 40f1020

### Task 2: Updated Viewer and Battlefield for 96x96 Map

**Files:** `viewer/src/components/Viewer.tsx`, `viewer/src/components/Battlefield.tsx`

**Viewer.tsx changes:**
- Camera position: [32, 50, 60] → [48, 70, 85] (centered on 96x96)
- **Removed old 64x64 ground plane mesh** (Terrain component provides ground now)
- Grid overlay: 64 → 96, position [32, 0.01, 32] → [48, 0.02, 48]
- OrbitControls target: [32, 0, 32] → [48, 0, 48]
- OrbitControls maxDistance: 120 → 160 (larger map needs more zoom-out)
- Directional light position: [40, 60, 40] → [60, 80, 60]
- Shadow camera bounds: +-50 → +-60

**Battlefield.tsx changes:**
- Added import for Terrain component
- Rendered Terrain as first child (before Units, ControlPoints, ResourceNodes, HealthBars)

**Commit:** f312f53

## Technical Implementation

### Terrain Mesh Construction

The terrain uses Three.js PlaneGeometry with vertex manipulation:

1. **Geometry setup:** PlaneGeometry(96, 96, 95, 95) creates 96x96 vertices
2. **Elevation data:** Float32Array(96 * 96) stores elevation (0.0 or 1.0)
3. **Walkable data:** Uint8Array(96 * 96) stores obstacle flags (0 or 1)
4. **Vertex positioning:** Loop through all 96*96 vertices, set Y = elevation * 0.5
5. **Vertex coloring:** BufferAttribute with RGB colors based on walkable/elevation
6. **Material setup:** Enable vertexColors on MeshStandardMaterial

### Elevation Layout Accuracy

The hardcoded elevation exactly matches `src/simulation/setup.rs`:

- **High ground regions:** Two symmetric bases at x=2..18 (Team 0) and x=78..94 (Team 1), both at y=38..58
- **Cliff walls:** Perimeter obstacles around high ground, matching exact coordinates from setup.rs
- **Ramp openings:** 2-tile gaps at y=46..48 on east side (Team 0) and west side (Team 1)
- **Center obstacles:** Vertical rock lines at x=36 and x=60 from y=20..76 with gaps at y=44..52

## Deviations from Plan

None - plan executed exactly as written.

## Verification Results

- TypeScript compilation: Clean (npx tsc --noEmit succeeded with no errors)
- Build: Successful (npm run build completed, 1.93s build time)
- Terrain mesh: 96x96 PlaneGeometry with 95x95 segments created
- High ground regions: Elevated 0.5 units with lighter vertex color
- Cliff walls and center obstacles: Visually dark/distinct with #1a1a2e color
- Ramp openings: Visible at y=46..48 (not blocked by cliff obstacles)
- Viewer.tsx: Camera, grid, lights, orbit target all use 96x96 dimensions
- Old ground plane: Removed from Viewer.tsx
- Battlefield.tsx: Renders Terrain component as first child

## Success Criteria Met

- [x] Terrain.tsx creates 96x96 PlaneGeometry with 95x95 segments
- [x] High ground regions elevated 0.5 units with lighter color
- [x] Cliff walls and center obstacles visually dark/distinct
- [x] Ramp openings at y=46..48 visible (not blocked)
- [x] Viewer.tsx camera, grid, lights, orbit target all use 96x96
- [x] Old 64x64 ground plane removed
- [x] Battlefield.tsx renders Terrain component
- [x] TypeScript compiles clean

## Next Phase Readiness

**Ready for Phase 15 Plan 03** (remaining viewer updates).

**No blockers.** The terrain visualization is complete and matches the Rust simulation exactly. Future plans can build on this foundation to add dynamic elements (units, buildings, effects) that interact with the terrain.

## Decisions Made

No architectural decisions required. Implementation followed plan specification directly.

## Commits

| Hash    | Type | Description                                              |
|---------|------|----------------------------------------------------------|
| 40f1020 | feat | Create Terrain.tsx with 96x96 elevation mesh             |
| f312f53 | feat | Update viewer for 96x96 map and terrain component        |

---

*Plan executed by Claude Opus 4.6 on 2026-02-16*
*Execution time: 109 seconds (1.8 minutes)*
