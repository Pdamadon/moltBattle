---
phase: 31-distinct-entity-meshes
verified: 2026-02-20T23:13:48Z
status: passed
score: 10/10 must-haves verified
---

# Phase 31: Distinct Entity Meshes Verification Report

**Phase Goal:** 8 unit types and 8 building types with recognizable silhouettes
**Verified:** 2026-02-20T23:13:48Z
**Status:** PASSED
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| #  | Truth                                                                              | Status     | Evidence                                                                                                   |
|----|------------------------------------------------------------------------------------|------------|------------------------------------------------------------------------------------------------------------|
| 1  | Each of the 8 unit types has a visually distinct composed silhouette               | VERIFIED   | unitGeometries.ts: 8 factory functions, each composing 2–5 primitives via mergeGeometries                 |
| 2  | Units show team colors clearly via instanceColor                                   | VERIFIED   | Units.tsx line 49: setColorAt(i, tempColor) per unit; instanceColor.needsUpdate = true line 55             |
| 3  | Dark accent parts (weapon barrels, treads) are visible but tinted by team color    | VERIFIED   | DARK = Color(0.35, 0.35, 0.35) applied to accent geo parts; vertexColors prop on meshStandardMaterial     |
| 4  | Health bars appear at correct height above each unit type                          | VERIFIED   | HealthBars.tsx line 104: heightOffset={UNIT_HEIGHTS[e.unitType] \|\| 1.0} with per-type values            |
| 5  | Each of the 8 building types has a visually distinct composed shape                | VERIFIED   | buildingMeshes.tsx: 8 private components (TownHallMesh…WatchtowerMesh), each with 3–7 child meshes        |
| 6  | Buildings show team colors clearly                                                 | VERIFIED   | teamMat() helper in buildingMeshes.tsx spreads teamColor onto all meshStandardMaterial instances           |
| 7  | Buildings show construction progress via Y-scale on the composed group             | VERIFIED   | Buildings.tsx lines 35–48: scaleY = progress/100, scale={[1, scaleY, 1]} on the wrapping group            |
| 8  | Constructing buildings glow with Bloom (emissiveIntensity > 1, toneMapped=false)  | VERIFIED   | buildingMeshes.tsx lines 12–14: emissiveIntensity: 2.5, toneMapped: false, emissive: '#fbbf24'            |
| 9  | getBuildingCenter() returns correct height for each building type's composed mesh  | VERIFIED   | Buildings.tsx lines 9–20: uses BUILDING_HEIGHTS[type] / 2 for Y return value                              |
| 10 | ProductionIndicators and HealthBars position correctly above new building meshes   | VERIFIED   | Both components import getBuildingCenter from Buildings.tsx; signature unchanged; build passes clean       |

**Score:** 10/10 truths verified

### Required Artifacts

| Artifact                                    | Expected                                                   | Status     | Details                                          |
|---------------------------------------------|------------------------------------------------------------|------------|--------------------------------------------------|
| `viewer/src/meshes/unitGeometries.ts`       | Exports UNIT_GEOMETRIES (8) and UNIT_HEIGHTS (8)           | VERIFIED   | 254 lines, both exports present, no stub patterns |
| `viewer/src/components/Units.tsx`           | Imports UNIT_GEOMETRIES, vertexColors material              | VERIFIED   | 112 lines, import line 7, vertexColors line 68   |
| `viewer/src/components/HealthBars.tsx`      | Imports UNIT_HEIGHTS, per-type heightOffset                | VERIFIED   | 145 lines, import line 8, UNIT_HEIGHTS used line 104 |
| `viewer/src/meshes/buildingMeshes.tsx`      | Exports BuildingMesh, BUILDING_HEIGHTS, BUILDING_FOOTPRINTS | VERIFIED  | 311 lines, all 3 exports present                 |
| `viewer/src/components/Buildings.tsx`       | Imports from buildingMeshes, exports getBuildingCenter     | VERIFIED   | 61 lines, import line 3, export line 9           |

### Key Link Verification

| From                        | To                            | Via                              | Status  | Details                                                        |
|-----------------------------|-------------------------------|----------------------------------|---------|----------------------------------------------------------------|
| Units.tsx                   | meshes/unitGeometries.ts      | import UNIT_GEOMETRIES           | WIRED   | Line 7: import present; line 59 usage in geometry assignment   |
| Units.tsx                   | meshStandardMaterial          | vertexColors prop                | WIRED   | Line 68: `<meshStandardMaterial vertexColors />`               |
| HealthBars.tsx              | meshes/unitGeometries.ts      | import UNIT_HEIGHTS              | WIRED   | Line 8: import present; line 104 usage in heightOffset prop    |
| Buildings.tsx               | meshes/buildingMeshes.tsx     | import BuildingMesh, BUILDING_HEIGHTS, BUILDING_FOOTPRINTS | WIRED | Line 3: import present; used throughout render map |
| Buildings.tsx               | getBuildingCenter             | export function                  | WIRED   | Line 9: exported; imported by HealthBars (line 7) and ProductionIndicators (line 3) |
| HealthBars.tsx              | Buildings.tsx                 | import getBuildingCenter         | WIRED   | Line 7: import present; used in buildingEntities useMemo       |
| ProductionIndicators.tsx    | Buildings.tsx                 | import getBuildingCenter         | WIRED   | Line 3: import present                                         |
| Buildings.tsx (Bloom)       | buildingMeshes.tsx teamMat()  | emissiveIntensity=2.5, toneMapped=false | WIRED | Lines 12–14 in buildingMeshes.tsx conditionally applied when isConstructing=true |

### Requirements Coverage

No formal REQUIREMENTS.md entries mapped to phase 31. Both plan must_haves fully satisfied.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| unitGeometries.ts | 14 | "return null" in comment text | Info | Inside a comment about mergeGeometries behavior — not a code stub |
| Buildings.tsx | 29 | `return null` | Info | Correct guard: returns null when building_type has no known footprint (unknown type guard, not a stub) |

No blockers or warnings. Both flagged instances are legitimate guards, not placeholder stubs.

### Human Verification Required

The following items require in-browser observation and cannot be verified programmatically:

#### 1. Unit Silhouette Distinctiveness

**Test:** Start a game and observe the battlefield with multiple unit types present simultaneously.
**Expected:** Each unit type (worker, marine, marauder, tank, firebat, scout, disruptor, sniper) has a recognizably different shape at typical gameplay zoom level. Tank is widest and lowest. Sniper is tallest and thinnest. Scout is rounded. Disruptor has an octahedral silhouette with prongs.
**Why human:** Shape distinctiveness is a perceptual judgment that grep cannot make.

#### 2. Team Color Tinting on Accent Parts

**Test:** Observe two teams' units side by side. Check barrel/tread/weapon parts on tank, marine, sniper.
**Expected:** Accent parts are visibly darker than the primary team color (35% brightness of team color) rather than black or full team color.
**Why human:** Visual tinting effectiveness requires rendering validation.

#### 3. Construction Bloom Glow

**Test:** Observe a building under construction.
**Expected:** The building glows amber-yellow. The glow has a halo (Bloom post-processing effect) visible around the mesh, not just a color change.
**Why human:** Bloom effect requires the full Three.js renderer with EffectComposer; cannot verify from source alone.

#### 4. Construction Progress Y-Scale

**Test:** Watch a building being constructed from 0% to 100%.
**Expected:** The building rises from the ground up, starting very flat and growing to full height as construction_progress approaches 100.
**Why human:** Animated behavior requires runtime observation.

#### 5. Health Bar Heights

**Test:** Compare health bar positions for a sniper (tallest, height 1.0) vs a scout (shortest, height 0.7) vs a tank (height 0.75).
**Expected:** Health bars float at different heights matching each unit type's mesh height. No health bar clips through or sits far above its unit.
**Why human:** Spatial positioning requires visual inspection.

## Gaps Summary

No gaps. All 10 truths verified. All artifacts are substantive and fully wired.

Build verification passed:
- `npx tsc --noEmit`: Zero errors (clean output)
- `npm run build`: Clean production build in 4.29s (chunk size warning is pre-existing, unrelated to this phase)

---

_Verified: 2026-02-20T23:13:48Z_
_Verifier: Claude (gsd-verifier)_
