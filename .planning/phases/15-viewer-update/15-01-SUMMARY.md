---
phase: 15
plan: 01
subsystem: viewer-data-layer
tags: [typescript, protocol, zustand, websocket, v2.0]

dependency-graph:
  requires: [14-03]
  provides: [v2.0-protocol-types, v2.0-game-store, backwards-compatible-replay-player]
  affects: [15-02, 15-03, 15-04]

tech-stack:
  added: []
  patterns: [indexed-state-by-id, backwards-compatible-defaults]

key-files:
  created: []
  modified:
    - viewer/src/types/protocol.ts
    - viewer/src/store/gameStore.ts
    - viewer/src/systems/ReplayPlayer.ts

decisions:
  - id: VIEWER-01
    choice: Index buildings and production queues by building_id
    rationale: O(1) lookup performance, matches existing pattern for units/control points/resource nodes
    alternatives: [array-with-linear-search, separate-maps-per-team]
  - id: VIEWER-02
    choice: Provide v2.0 field defaults in ReplayPlayer for backwards compatibility
    rationale: Allows v1.0 replays to load without errors, graceful degradation
    alternatives: [version-detection, reject-v1-replays]
  - id: VIEWER-03
    choice: Update default map dimensions to 96x96
    rationale: Matches v2.0 server expansion from Phase 13
    alternatives: [keep-64x64-default, dynamic-based-on-message]

metrics:
  duration: 2m 45s
  completed: 2026-02-16
---

# Phase 15 Plan 01: Viewer Protocol & Data Layer Update

**One-liner:** TypeScript protocol types and Zustand game store updated to handle v2.0 RTS data (buildings, economy, upgrades, production queues)

## Objective

Update the TypeScript viewer's protocol types and Zustand game store to handle all v2.0 RTS data from the server's Observe message. This creates the data layer foundation required for rendering buildings, economy stats, and production information in subsequent plans.

## What Was Built

### protocol.ts Type Updates
- Added `BuildingSnapshot` interface matching Rust protocol.rs with 9 fields:
  - building_id, building_type, x, y, hp, max_hp, team, is_constructing, construction_progress
- Added `ProductionQueueSnapshot` interface with 3 fields:
  - building_id, queue (string array), current_progress
- Extended `ObserveMessage` with 7 new v2.0 fields:
  - minerals, gas, supply_used, supply_cap, buildings, upgrades, production_queues
- Updated `UnitSnapshot.unit_type` comment to list all 9 v2.0 unit types
- Added optional `elevation` field to `MatchStartMessage`

### gameStore.ts State Updates
- Added v2.0 fields to GameState interface:
  - `minerals: number`, `gas: number`, `supplyUsed: number`, `supplyCap: number`
  - `buildings: Record<number, BuildingSnapshot>` (indexed by building_id)
  - `upgrades: string[]`
  - `productionQueues: Record<number, ProductionQueueSnapshot>` (indexed by building_id)
  - `terrainElevation: number[]`
- Updated initialState defaults:
  - mapWidth/mapHeight changed from 64 to 96 (matches Phase 13 expansion)
  - Added empty arrays/objects for all v2.0 fields
- Enhanced `updateFromObservation`:
  - Index buildings by building_id (same pattern as units/control points)
  - Index production queues by building_id
  - Batch all v2.0 fields into single state update
- Updated `handleMatchStart` to capture optional elevation field

### ReplayPlayer.ts Backwards Compatibility
- Added optional `buildings?: BuildingSnapshot[]` to ReplaySnapshot interface
- Updated `feedSnapshot` to provide v2.0 field defaults:
  - minerals, gas, supply_used, supply_cap all default to 0
  - buildings defaults to empty array (or snapshot.buildings if present)
  - upgrades, production_queues default to empty arrays
- Enables v1.0 replays to load without errors while supporting v2.0 data

### WebSocketClient.ts
- No changes required - already passes full msg object to updateFromObservation
- v2.0 fields automatically flow through to gameStore

## Task Breakdown

| Task | Name | Commit | Duration |
|------|------|--------|----------|
| 1 | Update protocol.ts types to match Rust protocol.rs v2.0 | d79bc1d | 1m |
| 2 | Update gameStore and data pipeline for v2.0 state | 2fff430 | 1m 45s |

Total: 2 tasks, 2m 45s

## Key Patterns

### Indexed State by ID
All collections use Record<id, T> for O(1) lookups:
- `units: Record<string, UnitSnapshot>` keyed by "team_index"
- `buildings: Record<number, BuildingSnapshot>` keyed by building_id
- `productionQueues: Record<number, ProductionQueueSnapshot>` keyed by building_id

This pattern enables efficient component lookups without array iteration.

### Backwards Compatible Defaults
ReplayPlayer provides defaults for v2.0 fields when loading v1.0 replays:
```typescript
const observeMsg: ObserveMessage = {
  // ... v1.0 fields ...
  minerals: 0, // v2.0: default for spectator perspective
  gas: 0,
  supply_used: 0,
  supply_cap: 0,
  buildings: snapshot.buildings || [], // optional for backwards compatibility
  upgrades: [],
  production_queues: [],
};
```

This allows the viewer to load older replays without TypeScript errors, gracefully degrading to show only v1.0 data.

## Verification Results

All verification criteria met:
- ✅ `npx tsc --noEmit` - TypeScript compilation clean
- ✅ `npm run build` - Production build succeeds (1.96s)
- ✅ protocol.ts has BuildingSnapshot interface with all 9 fields
- ✅ protocol.ts has ProductionQueueSnapshot interface with all 3 fields
- ✅ ObserveMessage includes minerals, gas, supply_used, supply_cap, buildings, upgrades, production_queues
- ✅ gameStore has buildings, minerals, gas, supplyUsed, supplyCap, upgrades, productionQueues, terrainElevation state
- ✅ updateFromObservation indexes buildings by building_id
- ✅ ReplayPlayer provides default values for v2.0 fields when loading v1.0 replays

## Deviations from Plan

None - plan executed exactly as written.

## Next Phase Readiness

**Blocks lifted:**
- TypeScript types now match Rust protocol.rs v2.0
- gameStore has all v2.0 RTS data fields
- Backwards compatibility maintained for v1.0 replays

**Enables:**
- **15-02**: UI components can now access buildings/economy data from gameStore
- **15-03**: Building rendering can read from buildings Record
- **15-04**: Production queue UI can read from productionQueues Record

**Dependencies satisfied:**
- Requires Phase 14 complete (v2.0 protocol fields in Rust server) ✅
- No external dependencies

**Concerns:**
- None - all TypeScript compilation clean, no runtime errors

## Quality Metrics

- **Code health:** TypeScript strict mode passing, zero compilation errors
- **Test coverage:** N/A (data layer only, no logic to test)
- **Performance:** O(1) lookups via Record indexing
- **Maintainability:** Types match Rust protocol.rs exactly, single source of truth

## Notes

This plan establishes the data layer foundation for v2.0 viewer features. No UI components were modified - rendering updates happen in Phase 15 Plans 02-04.

The backwards compatibility approach (providing defaults for v2.0 fields) allows smooth transition without breaking existing v1.0 replays. When server sends v2.0 data, fields populate correctly; when loading v1.0 replays, defaults ensure no TypeScript errors.

Map dimension default changed from 64x64 to 96x96 to match Phase 13 expansion. This ensures new games render correctly without requiring MatchStartMessage override.
