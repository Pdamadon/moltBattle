---
phase: 29-viewer-cleanup-win-condition
plan: 02
subsystem: ui
tags: [react, three.js, r3f, useFrame, useRef, performance, scoreboard]

# Dependency graph
requires:
  - phase: 29-01
    provides: buildingCounts field in gameStore, VP/CP removed from protocol types
provides:
  - Building count scoreboard replacing VP display
  - Draw outcome handling in match end display
  - HealthBars using useRef pattern (no 60fps React re-renders)
affects: [30-viewer-materials, 31-viewer-vfx]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "useRef + useFrame for 60fps Three.js mutation, zustand for ~10Hz React re-renders"
    - "Child component per entity for isolated useFrame hooks"

key-files:
  created: []
  modified:
    - viewer/src/components/Scoreboard.tsx
    - viewer/src/components/Scoreboard.css
    - viewer/src/components/HealthBars.tsx

key-decisions:
  - "Building health bars use static positions (no interpolation needed)"
  - "Unit health bars use per-entity UnitHealthBar child with own useFrame for position interpolation"

patterns-established:
  - "Per-entity useFrame: Extract child component with useRef + useFrame for smooth interpolation without triggering parent re-renders"

# Metrics
duration: 2min
completed: 2026-02-20
---

# Phase 29 Plan 02: Scoreboard & HealthBars Summary

**Building count scoreboard with Draw handling, HealthBars refactored from useState/useFrame anti-pattern to useRef + per-entity child components**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-20T20:37:25Z
- **Completed:** 2026-02-20T20:39:05Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- Scoreboard shows building count per team with "Buildings" label (replacing VP display)
- Draw outcome handled when winner === null and matchEnded is true
- HealthBars eliminated 60fps React re-render anti-pattern (useState inside useFrame)
- Unit health bars use per-entity UnitHealthBar child component with useRef + useFrame for smooth position interpolation
- Building health bars render at static positions from getBuildingCenter

## Task Commits

Each task was committed atomically:

1. **Task 1: Rewrite Scoreboard to show building counts** - `03f6f63` (feat)
2. **Task 2: Fix HealthBars useState/useFrame anti-pattern** - `523bcae` (perf)

## Files Created/Modified
- `viewer/src/components/Scoreboard.tsx` - Building count display with team labels and Draw handling
- `viewer/src/components/Scoreboard.css` - Renamed .vp to .building-count, added .count-label style
- `viewer/src/components/HealthBars.tsx` - Refactored to useRef + per-entity child component pattern

## Decisions Made
- Building health bars use static positions (getBuildingCenter) since buildings don't move -- no interpolation needed
- Extracted UnitHealthBar as a child component so each entity owns its own useFrame hook for position interpolation
- React re-renders driven by zustand store updates (~10Hz tick rate), Three.js position mutations at 60fps via useRef

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Scoreboard fully converted to building counts (no VP references anywhere in viewer)
- HealthBars performance pattern established for future overlay components
- Ready for Phase 30 (materials library) and Phase 31 (VFX)

---
*Phase: 29-viewer-cleanup-win-condition*
*Completed: 2026-02-20*
