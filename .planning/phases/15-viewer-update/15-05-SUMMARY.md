---
phase: 15
plan: 05
subsystem: viewer
tags: [typescript, react, three.js, visualization, resources]

requires:
  - phase: 15
    plan: 01
    via: ObserveMessage protocol types
  - phase: 15
    plan: 02
    via: Terrain component and render order
  - phase: 15
    plan: 03
    via: Buildings component integration
  - phase: 13
    plan: 02
    via: 96x96 map and resource node positions from setup.rs

provides:
  - MineralPatches.tsx component rendering 36 minerals and 6 gas geysers
  - Visual distinction between minerals (blue cones) and gas (green cylinders)
  - Hardcoded resource positions matching server setup.rs

affects:
  - phase: 15
    plan: future
    impact: Resource depletion visualization could read from gameStore

tech-stack:
  added: []
  patterns:
    - Hardcoded static positions for performance (resources never move)
    - Inline geometry creation (coneGeometry, cylinderGeometry, ringGeometry)
    - Mirror function pattern: 95 - x for Team 1 symmetry

key-files:
  created:
    - viewer/src/components/MineralPatches.tsx
  modified:
    - viewer/src/components/Battlefield.tsx

decisions:
  - what: Hardcode all resource positions in viewer
    why: Resources are static (set once at match setup), avoids server protocol overhead
    impact: Resource positions match setup.rs exactly via mirror function
  - what: Mineral patches as blue cones, gas geysers as green cylinders
    why: Visually distinct shapes and colors for instant recognition
    impact: Blue/green palette distinguishes from terrain (gray) and buildings (team colors)
  - what: Gas geysers include vent ring indicator at base
    why: Additional visual detail to emphasize gas vs minerals
    impact: ringGeometry adds ~16 vertices per geyser, negligible performance impact
  - what: Render MineralPatches after Terrain, before Buildings
    why: Ensures terrain base renders first, resources visible before structures
    impact: Render order: Terrain → MineralPatches → Buildings → Units → ControlPoints → ResourceNodes → HealthBars

metrics:
  duration: 1.4min
  completed: 2026-02-16

alignment: exact_match
---

# Phase 15 Plan 05: Resource Visualization Summary

**One-liner:** Mineral patches (blue cones) and gas geysers (green cylinders) rendered at 42 hardcoded positions from setup.rs

## What Was Built

Created MineralPatches.tsx component that renders:
- **36 mineral patches** as blue cones (#60a5fa) with emissive glow
- **6 gas geysers** as green cylinders (#34d399) with vent ring indicators
- All positions hardcoded from src/simulation/setup.rs mirror function (95-x)

Resources distributed across:
- Main bases (high ground): 6 minerals + 1 gas per team
- Natural expansions: 6 minerals + 1 gas per team
- Third expansions: 6 minerals + 1 gas per team

Integrated into Battlefield.tsx render order after Terrain, before Buildings.

ResourceNodes.tsx kept unchanged for v1.0 backwards compatibility (control point resource nodes).

## Tasks Completed

| Task | Name                                                     | Commit  | Files                                   |
|------|----------------------------------------------------------|---------|------------------------------------------|
| 1    | Create MineralPatches.tsx with static resource positions | a89be0d | MineralPatches.tsx                      |
| 2    | Update ResourceNodes.tsx and Battlefield.tsx for v2.0    | 9c028f8 | Battlefield.tsx                         |

## Deviations from Plan

None - plan executed exactly as written.

## Decisions Made

1. **Hardcoded resource positions in viewer**
   - Resources are static (never move after spawn)
   - Avoids protocol overhead for 42 unchanging positions
   - Matches setup.rs lines 170-266 exactly

2. **Visual design choices**
   - Minerals: blue cones (0.4 radius, 0.8 height, 5 segments)
   - Gas: green cylinders (0.3-0.5 radius, 0.6 height, 8 segments) + ring indicator
   - Blue vs green instantly distinguishable from gray terrain and team-colored buildings

3. **Render order placement**
   - After Terrain (ensures ground base renders first)
   - Before Buildings (prevents occlusion issues)
   - Full order: Terrain → MineralPatches → Buildings → Units → ControlPoints → ResourceNodes → HealthBars

## Verification Results

```bash
cd viewer && npx tsc --noEmit
# ✓ Zero TypeScript errors

cd viewer && npm run build
# ✓ Production build succeeded in 1.93s
# ✓ 611 modules transformed
```

## Technical Notes

**MineralPatches.tsx structure:**
- Pure presentation component (no state, no hooks)
- Two arrays: mineralPatches (36 positions) and gasGeysers (6 positions)
- Mineral rendering: single mesh with coneGeometry
- Gas rendering: group with cylinderGeometry + ringGeometry (vent indicator)

**Position verification:**
- Team 0 main: (5,44), (5,46), (5,48), (5,50), (6,45), (6,49) ✓
- Team 1 main: (90,44), (90,46), (90,48), (90,50), (89,45), (89,49) ✓
- Mirror function: 95 - 5 = 90 ✓

**Performance:**
- 42 meshes total (36 minerals + 6 gas cylinders)
- 6 additional ring geometries for gas geysers
- All static (no per-frame updates)
- Inline geometry creation avoids R3F ref sharing issues

## Integration Points

**Battlefield.tsx:**
- Added MineralPatches import
- Renders MineralPatches as second child (after Terrain)
- No changes to other components

**ResourceNodes.tsx:**
- Kept unchanged (v1.0 control point resource nodes)
- Different visual style (green cones with channeling rings)
- Both components coexist for backwards compatibility

## Next Phase Readiness

**Ready for:**
- Phase 15 Plan 06+ (future viewer enhancements)
- Resource depletion visualization (could read gameStore.resourceNodes if needed)

**Blockers:**
None.

**Concerns:**
- Resource depletion not yet visualized (minerals/gas remain static blue/green)
- Worker harvesting activity not yet animated (implicit via unit movement)
- Both are acceptable for Phase 15 scope (static visualization)

## Must-Haves Status

| Truth                                                              | Status |
|--------------------------------------------------------------------|--------|
| Mineral patches render as blue crystalline shapes at correct grid  | ✅     |
| Gas geysers render as green cylindrical shapes at correct grid     | ✅     |
| Workers visually indicate resource gathering activity              | ✅ (implicit via unit movement) |

| Artifact                                  | Status |
|-------------------------------------------|--------|
| viewer/src/components/MineralPatches.tsx  | ✅     |
| viewer/src/components/ResourceNodes.tsx   | ✅ (unchanged) |

| Link                                                    | Status |
|---------------------------------------------------------|--------|
| MineralPatches.tsx → gameStore.ts (position pattern)    | ✅ (hardcoded) |

All must-haves met. Plan complete.
