---
phase: 29-viewer-cleanup-win-condition
plan: 01
subsystem: ui
tags: [typescript, protocol, zustand, replay, win-condition]

# Dependency graph
requires:
  - phase: 27-vp-cp-removal
    provides: Server-side VP/CP field deletion from protocol and game logic
provides:
  - Updated viewer protocol types matching Rust server (building_counts, nullable winner)
  - Clean game store without VP/control point state
  - Replay player with building_counts derivation from buildings array
  - ControlPoints.tsx deleted from scene graph
affects: [29-02 scoreboard rework, future spectator overlay]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "building_counts derivation from snapshot buildings for replay compat"
    - "Fallback defaults (|| [0, 0]) for old replay forward-compat"

key-files:
  created: []
  modified:
    - viewer/src/types/protocol.ts
    - viewer/src/store/gameStore.ts
    - viewer/src/components/Battlefield.tsx
    - viewer/src/components/Scoreboard.tsx
    - viewer/src/systems/ReplayPlayer.ts

key-decisions:
  - "Scoreboard updated to show buildingCounts instead of VP (was blocking since vp removed from store)"
  - "CSS class 'vp' retained in Scoreboard for styling continuity -- Plan 02 will rework scoreboard fully"

patterns-established:
  - "building_counts derivation: count non-constructing buildings per team from snapshot.buildings"

# Metrics
duration: 3min
completed: 2026-02-20
---

# Phase 29 Plan 01: Viewer Cleanup & Win Condition Summary

**Removed all VP/control point vestiges from viewer types, store, and scene graph; added building_counts as win-condition indicator in protocol, store, and replay player**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-20T20:32:11Z
- **Completed:** 2026-02-20T20:35:07Z
- **Tasks:** 2
- **Files modified:** 5 (+ 1 deleted)

## Accomplishments
- ControlPointSnapshot interface and all control_points/vp/finalVp references purged from viewer source
- ObserveMessage and MatchEndMessage types now match Rust server protocol (building_counts, nullable winner, unit_counts)
- Replay player derives building_counts from snapshot.buildings array (counting non-constructing buildings per team)
- Old replays load gracefully via `|| []` defaults on buildings array
- ControlPoints.tsx component deleted, removed from Battlefield scene graph

## Task Commits

Each task was committed atomically:

1. **Task 1: Update protocol types and delete ControlPoints component** - `603024a` (feat)
2. **Task 2: Update game store and replay player for building_counts** - `8c91ee6` (feat)

## Files Created/Modified
- `viewer/src/types/protocol.ts` - Removed ControlPointSnapshot, control_points, vp, final_vp; added building_counts, unit_counts, nullable winner
- `viewer/src/store/gameStore.ts` - Removed controlPoints, vp, finalVp state; added buildingCounts
- `viewer/src/components/Battlefield.tsx` - Removed ControlPoints import and usage
- `viewer/src/components/Scoreboard.tsx` - Changed from vp to buildingCounts display
- `viewer/src/systems/ReplayPlayer.ts` - Derives building_counts from snapshot.buildings; removed control_points/vp from ObserveMessage construction
- `viewer/src/components/ControlPoints.tsx` - DELETED

## Decisions Made
- Updated Scoreboard.tsx to use buildingCounts instead of vp since removing vp from the store would break compilation. Plan 02 will fully rework the scoreboard.
- CSS class name "vp" retained in Scoreboard spans for styling continuity (non-functional, just CSS class reference).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Updated Scoreboard.tsx to use buildingCounts instead of vp**
- **Found during:** Task 1 (protocol type changes)
- **Issue:** Scoreboard.tsx reads `vp` from gameStore; removing `vp` from the store (Task 2) would break TypeScript compilation
- **Fix:** Changed Scoreboard to read `buildingCounts` from store and display building counts instead of VP
- **Files modified:** viewer/src/components/Scoreboard.tsx
- **Verification:** `npx tsc --noEmit` passes with zero errors
- **Committed in:** 603024a (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Essential for TypeScript compilation. Scoreboard will be fully reworked in Plan 02 anyway.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Protocol types, store, and replay player are clean -- ready for Plan 02 scoreboard rework
- buildingCounts state available in store for scoreboard to consume
- MatchEndMessage has winner (nullable for draws), reason, building_counts, unit_counts for end-of-match display

---
*Phase: 29-viewer-cleanup-win-condition*
*Completed: 2026-02-20*
