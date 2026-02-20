---
phase: 28-replay-export-pipeline
plan: 03
subsystem: viewer
tags: [viewer, replay, typescript, url-params, error-handling, loading-state]

# Dependency graph
requires:
  - phase: 28-replay-export-pipeline
    plan: 01
    provides: "Enriched JSON export with team_resources, team_upgrades, buildings, events"
provides:
  - "Viewer loads enriched JSON replays with full game data"
  - "URL parameter ?replay=<url> auto-loads replays"
  - "Inline error handling with retry/dismiss (no alert())"
  - "Loading spinner during replay parsing"
affects:
  - "Future viewer overlay components can consume per-team resources/upgrades from replay data"

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "useEffect with URLSearchParams for URL-driven replay loading"
    - "Inline error state with retry/dismiss instead of alert()"

key-files:
  created: []
  modified:
    - "viewer/src/systems/ReplayPlayer.ts"
    - "viewer/src/components/ConnectionPanel.tsx"
    - "viewer/src/components/ReplayControls.tsx"
    - "viewer/src/index.css"

key-decisions:
  - "ObserveMessage control_points/vp fields zeroed (not removed) for compatibility with gameStore consumers"
  - "Team 0 resources shown in ObserveMessage; team 1 resources available for future per-team overlay"
  - "Both teams' upgrades merged into single upgrades array with T2_ prefix for team 1"
  - "Spinner uses CSS @keyframes in global index.css (inline styles can't define keyframes)"

patterns-established:
  - "Inline error state pattern: useState<string | null> + error/retry/dismiss UI block"

# Metrics
duration: 3min
completed: 2026-02-20
---

# Phase 28 Plan 03: Viewer Replay Ingestion Summary

**Updated viewer to load enriched JSON replays with per-team resources/buildings/upgrades, URL parameter auto-loading, and inline error handling**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-20T19:57:55Z
- **Completed:** 2026-02-20T20:00:57Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- ReplayPlayer now consumes the enriched JSON format from plan 01: team_resources, team_upgrades, buildings mapped into ObserveMessage for full game data display during replay playback
- Removed stale VP/control_points from ReplayPlayer interfaces (final_vp, vp, control_points fields deleted from replay types)
- ConnectionPanel supports ?replay=<url> URL parameter -- auto-fetches and starts playback on page load
- All alert() calls replaced with inline error state showing descriptive messages with Dismiss and Try Again buttons
- Loading spinner displayed during replay file parsing and URL fetching
- Added isLoading property to ReplayPlayer for external loading state queries

## Task Commits

Each task was committed atomically:

1. **Task 1: Update ReplayPlayer.ts for enriched JSON format** - `724b6ae` (feat)
2. **Task 2: Add URL parameter support to ConnectionPanel** - `bb8f08e` (feat)

## Files Created/Modified
- `viewer/src/systems/ReplayPlayer.ts` - New interfaces (ReplayTeamResources, ReplayTeamUpgrades, ReplayBuilding); updated ReplaySnapshot/ReplayMetadata; enriched feedSnapshot mapping; isLoading state; HTTP error handling in loadFromUrl
- `viewer/src/components/ConnectionPanel.tsx` - useEffect for ?replay= URL param; inline error/loading state; retry/dismiss buttons; removed all alert() calls
- `viewer/src/components/ReplayControls.tsx` - Replaced final_vp score display with win_reason (downstream fix from ReplayMetadata change)
- `viewer/src/index.css` - Added @keyframes spin animation for loading spinner

## Decisions Made
- ObserveMessage still has control_points and vp fields (used by gameStore and other consumers), so replay passes empty arrays/zeros rather than trying to remove them from the protocol type
- Team 1 upgrades are prefixed with T2_ to disambiguate from team 0 in the single upgrades array
- res1 (team 1 resources) is captured but not currently wired into ObserveMessage (which only has one set of resource fields); available for future per-team resource overlay

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed ReplayControls.tsx final_vp reference**
- **Found during:** Task 1 verification
- **Issue:** ReplayControls.tsx referenced metadata.final_vp which was removed from ReplayMetadata
- **Fix:** Replaced final_vp score display with win_reason string
- **Files modified:** viewer/src/components/ReplayControls.tsx
- **Commit:** 724b6ae (included in Task 1 commit)

**2. [Rule 1 - Bug] Replaced alert() in handleConnect**
- **Found during:** Task 2
- **Issue:** handleConnect also used alert() for empty match ID validation
- **Fix:** Replaced with inline setReplayError state
- **Files modified:** viewer/src/components/ConnectionPanel.tsx
- **Commit:** bb8f08e

**3. [Rule 2 - Missing Critical] Added HTTP error handling in loadFromUrl**
- **Found during:** Task 1
- **Issue:** loadFromUrl didn't check response.ok, would silently fail on 404/500
- **Fix:** Added response.ok check with descriptive HTTP status error
- **Files modified:** viewer/src/systems/ReplayPlayer.ts
- **Commit:** 724b6ae

## Issues Encountered

None.

## User Setup Required

None -- no external service configuration required.

## Next Phase Readiness
- Viewer correctly loads enriched JSON replays from plan 01 export
- URL parameter support enables embedding replays in portal pages (e.g., match detail page can link to ?replay=<url>)
- All TypeScript compiles clean with no errors

---
*Phase: 28-replay-export-pipeline*
*Completed: 2026-02-20*
