---
phase: 31-distinct-entity-meshes
plan: 01
subsystem: viewer-rendering
tags: [three.js, mergeGeometries, instancedMesh, vertexColors, unit-meshes]
depends_on:
  requires: [30-lighting-terrain-post-processing]
  provides: [composed-unit-geometries, per-type-health-bar-heights]
  affects: [31-02-building-meshes, future-unit-animation]
tech-stack:
  added: []
  patterns: [merged-geometry-factory, vertex-color-accent-tinting]
key-files:
  created:
    - viewer/src/meshes/unitGeometries.ts
  modified:
    - viewer/src/components/Units.tsx
    - viewer/src/components/HealthBars.tsx
decisions:
  - Vertex colors WHITE(1,1,1)/DARK(0.35,0.35,0.35) for team color passthrough vs accent darkening
  - Unit Y position offset 0.25 (geometries have base at Y=0)
  - UNIT_HEIGHTS includes small gap above mesh top for health bar spacing
metrics:
  duration: 2m
  completed: 2026-02-20
---

# Phase 31 Plan 01: Unit Geometry Factory Summary

Composed multi-primitive silhouettes for all 8 unit types using mergeGeometries with vertex color accent tinting via WHITE/DARK color multiplication with instanceColor.

## What Was Done

### Task 1: Create unit geometry factory with 8 composed silhouettes
**Commit:** `ab83ea9`

Created `viewer/src/meshes/unitGeometries.ts` with:
- `addVertexColors()` helper ensuring all geometries have matching color attributes before merge
- 8 factory functions each composing 2-5 Three.js primitives (Box, Sphere, Cylinder, Octahedron) into distinct silhouettes:
  - **Worker** -- small body + tiny head + angled tool arm (~0.45 height)
  - **Marine** -- upright body + head + forward-pointing weapon (~0.75 height)
  - **Marauder** -- wide body + shoulder pads + small head (~0.72 height)
  - **Tank** -- low wide body + turret + barrel + dark treads (~0.55 height)
  - **Firebat** -- wide body + head + two dark flame nozzles (~0.67 height)
  - **Scout** -- rounded sphere body + dark vertical fin (~0.5 height)
  - **Disruptor** -- octahedron body + two dark angled prongs (~0.7 height)
  - **Sniper** -- tall narrow body + head + long dark rifle (~0.8 height)
- Exported `UNIT_GEOMETRIES` (8 merged BufferGeometry objects) and `UNIT_HEIGHTS` (8 float values)

### Task 2: Integrate composed geometries into Units.tsx and HealthBars.tsx
**Commit:** `a318860`

**Units.tsx:**
- Removed inline primitive geometry definitions (10 lines of BoxGeometry/SphereGeometry/etc.)
- Added import of `UNIT_GEOMETRIES` from `../meshes/unitGeometries`
- Added `vertexColors` prop to `meshStandardMaterial` (enables vertex color * instanceColor multiplication)
- Changed Y position from hardcoded `0.5` to `0.25` (geometries now base at Y=0)

**HealthBars.tsx:**
- Added import of `UNIT_HEIGHTS` from `../meshes/unitGeometries`
- Added `unitType` field to `unitEntities` useMemo (with skirmisher -> marine mapping)
- Replaced hardcoded `heightOffset={1.5}` with per-type `UNIT_HEIGHTS[e.unitType] || 1.0`

## Decisions Made

| Decision | Rationale |
|----------|-----------|
| WHITE/DARK vertex color scheme (1.0 vs 0.35) | Simple two-tone accent system; DARK at 0.35 darkens team color noticeably for weapon/tread parts without making them invisible |
| Unit Y offset 0.25 (not 0) | Small lift prevents Z-fighting with terrain mesh at ground level |
| All geometries base at Y=0 | Consistent convention -- translate parts upward so bottom sits on ground plane |
| Non-null assertion on mergeGeometries | Safe because addVertexColors guarantees matching attributes on all input geometries |

## Deviations from Plan

None -- plan executed exactly as written.

## Verification Results

1. `npx tsc --noEmit` -- passes with no errors
2. `npm run build` -- clean production build (4.61s)
3. `unitGeometries.ts` exports both UNIT_GEOMETRIES (8 types) and UNIT_HEIGHTS (8 types)
4. Units.tsx imports from `../meshes/unitGeometries` (not inline definitions)
5. Units.tsx material has `vertexColors` prop
6. HealthBars.tsx uses per-type height offsets from UNIT_HEIGHTS

## Next Phase Readiness

Phase 31-02 (building meshes) can proceed immediately. The `viewer/src/meshes/` directory and the vertex color pattern are established. Building meshes will use the individual `<group>` pattern (not mergeGeometries) as buildings are low-count.
