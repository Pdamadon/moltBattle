---
phase: 15
plan: 03
title: "Building Rendering with Construction Progress"
one-liner: "8 building types as 3D meshes with team colors, Y-scale construction progress with yellow glow, and health bars for buildings"
subsystem: viewer
status: complete
requires:
  - "15-01"
  - "15-02"
provides:
  - "Buildings.tsx component rendering all 8 building types with distinct geometries"
  - "Health bars for both units and buildings"
  - "Building construction progress visualization"
affects:
  - "15-04"
  - "future replay viewer phases"
tech-stack:
  added:
    - "React Three Fiber inline geometries (boxGeometry, cylinderGeometry, coneGeometry)"
  patterns:
    - "Building center calculation via footprint offset"
    - "Construction progress via Y-axis scaling with emissive glow"
    - "Team-based coloring (blue/red)"
key-files:
  created:
    - viewer/src/components/Buildings.tsx
  modified:
    - viewer/src/components/HealthBars.tsx
    - viewer/src/components/Battlefield.tsx
decisions:
  - "Use inline geometry (boxGeometry/cylinderGeometry/coneGeometry) instead of shared <boxGeometry> refs to avoid disposal issues"
  - "Calculate heightOffset = geometryHeight/2 * scaleY for ground-level base alignment during construction"
  - "Building health bars at centerY + 1.0, unit health bars at 1.5 (heightOffset in InterpolatedUnit)"
metrics:
  tasks: 2
  commits: 2
  duration: 123s
  completed: 2026-02-16
---

# Phase 15 Plan 03: Building Rendering with Construction Progress Summary

## Overview

Created a Buildings component that renders all 8 building types as distinct 3D meshes with construction progress indicators and extended health bars to cover buildings.

**Purpose:** Buildings are central to v2.0 RTS gameplay. The viewer must show where buildings are placed, which team owns them, their construction state, and their health. The BuildingSnapshot data flows from the gameStore (updated in Plan 01).

**Result:** New Buildings.tsx with per-type geometries, team coloring, and construction progress visualization; updated HealthBars.tsx to show building health; Battlefield.tsx renders Buildings component.

## What Was Built

### Task 1: Created Buildings.tsx with 8 Building Types and Construction Progress

**File:** `viewer/src/components/Buildings.tsx`

**Building type geometries:**
- TownHall: 3x3 footprint, BoxGeometry(2.8, 2.0, 2.8)
- Barracks: 3x2 footprint, BoxGeometry(2.8, 1.4, 1.8)
- Armory: 3x2 footprint, BoxGeometry(2.8, 1.4, 1.8)
- TechLab: 3x2 footprint, BoxGeometry(2.8, 1.6, 1.8)
- Refinery: 2x2 footprint, CylinderGeometry(0.9, 0.9, 1.2, 8)
- Turret: 2x2 footprint, ConeGeometry(0.8, 1.8, 6)
- SupplyDepot: 2x2 footprint, BoxGeometry(1.8, 1.0, 1.8)
- Watchtower: 2x2 footprint, CylinderGeometry(0.5, 0.7, 2.2, 6)

**Team colors:**
- Team 0: #3b82f6 (blue)
- Team 1: #ef4444 (red)

**Construction progress visualization:**
- Y-axis scaling: `scaleY = construction_progress / 100` (0-100%)
- Yellow emissive glow: `emissive='#fbbf24'` with intensity 0.5 during construction
- Semi-transparent: opacity 0.7 during construction
- Ground-level alignment: `heightOffset = (geometryHeight / 2) * scaleY`

**Position calculation:**
- Center on footprint: 3x3 → x+1.5, y+1.5; 3x2 → x+1.5, y+1.0; 2x2 → x+1.0, y+1.0
- Use building top-left (x, y) from BuildingSnapshot + footprint center offset

**Helper export:**
- `getBuildingCenter(building)` returns [centerX, centerY, centerZ] for health bar positioning

**Commit:** 8ff0769

### Task 2: Extended HealthBars for Buildings and Added Buildings to Battlefield

**Files:** `viewer/src/components/HealthBars.tsx`, `viewer/src/components/Battlefield.tsx`

**HealthBars.tsx changes:**
- Import `getBuildingCenter` from Buildings.tsx
- Read `buildings` from gameStore via `useGameStore((s) => s.buildings)`
- Add `heightOffset` field to `InterpolatedUnit` interface
- Process building health bars after units in `useFrame` loop
- For units: `heightOffset = 1.5` (default unit height)
- For buildings: `heightOffset = centerY + 1.0` (building center height + offset)
- Use `heightOffset` in Html position: `position={[unit.x, unit.heightOffset, unit.y]}`
- Key buildings as `building_${building.building_id}` to avoid conflicts with units

**Battlefield.tsx changes:**
- Import Buildings component: `import Buildings from './Buildings'`
- Render Buildings after Terrain, before Units
- Render order: Terrain → Buildings → Units → ControlPoints → ResourceNodes → HealthBars

**Commit:** 735c001

## Technical Implementation

### Building Geometry Mapping

The `BUILDING_CONFIGS` constant maps building types to geometries and footprints:

```typescript
const BUILDING_CONFIGS = {
  TownHall: { geometry: { type: 'box', args: [2.8, 2.0, 2.8] }, footprint: { w: 3, h: 3 } },
  Barracks: { geometry: { type: 'box', args: [2.8, 1.4, 1.8] }, footprint: { w: 3, h: 2 } },
  // ... etc
}
```

Each building renders using inline geometry (`<boxGeometry args={...} />`) instead of shared refs to avoid R3F geometry disposal issues.

### Construction Progress Mechanics

1. **Progress calculation:** `scaleY = building.construction_progress / 100` (0.0 to 1.0)
2. **Height offset:** `heightOffset = (geometryHeight / 2) * scaleY` - ensures base stays at ground level
3. **Visual styling:** Yellow glow + semi-transparent when `building.is_constructing`
4. **Position:** `position={[centerX, heightOffset, centerY]}`
5. **Scale:** `scale={[1, scaleY, 1]}` - only Y-axis affected

### Health Bar Positioning

Buildings have varying heights based on geometry and construction progress:

- **TownHall (2.0 height):** Health bar at ~1.0 to ~2.0 depending on construction
- **Barracks/Armory (1.4 height):** Health bar at ~0.7 to ~1.7
- **Refinery/Watchtower (tall):** Health bar at ~1.1 to ~2.2

The `getBuildingCenter` helper calculates the exact Y position, and HealthBars adds +1.0 offset for visibility above the building.

## Deviations from Plan

None - plan executed exactly as written.

## Verification Results

- TypeScript compilation: Clean (npx tsc --noEmit succeeded with no errors)
- Build: Successful (npm run build completed, 1.92s build time)
- Buildings.tsx: Renders all 8 building types with distinct geometries
- Team coloring: Blue (#3b82f6) for team 0, red (#ef4444) for team 1
- Construction progress: Y-scale works correctly with ground-level alignment
- Yellow glow: Emissive material during construction
- Health bars: Positioned above both units and buildings with correct heightOffset
- Battlefield.tsx: Buildings component renders after Terrain

## Success Criteria Met

- [x] Buildings.tsx renders all 8 building types with distinct geometries
- [x] Buildings colored by team (blue/red)
- [x] Construction progress via Y-axis scaling with yellow glow
- [x] Building positions centered on footprint
- [x] Health bars above both units and buildings
- [x] Battlefield.tsx includes Buildings component
- [x] TypeScript compiles clean

## Next Phase Readiness

**Ready for Phase 15 Plan 04** (resource UI components).

**No blockers.** Building rendering is complete with construction progress visualization. The viewer now displays all core v2.0 RTS elements: terrain, buildings, units, and health states.

## Decisions Made

1. **Use inline geometry instead of shared refs:** Inline `<boxGeometry args={...} />` avoids R3F geometry sharing/disposal issues that can occur with `<boxGeometry ref={...} />` patterns.

2. **Calculate heightOffset for construction Y-scaling:** `heightOffset = (geometryHeight / 2) * scaleY` ensures the building base stays aligned to the ground during construction progress, creating a "rising from ground" visual effect.

3. **Building health bars at centerY + 1.0:** Buildings have varying heights (1.0 to 2.2 units), so health bars use the building's actual center Y position plus a fixed 1.0 offset for consistent visibility.

## Commits

| Hash    | Type | Description                                                        |
|---------|------|--------------------------------------------------------------------|
| 8ff0769 | feat | Create Buildings component with 8 building types and construction |
| 735c001 | feat | Extend HealthBars for buildings and add Buildings to Battlefield  |

---

*Plan executed by Claude Opus 4.6 on 2026-02-16*
*Execution time: 123 seconds (2.0 minutes)*
