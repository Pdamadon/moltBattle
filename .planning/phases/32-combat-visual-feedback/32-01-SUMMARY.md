---
phase: 32-combat-visual-feedback
plan: 01
subsystem: ui
tags: [zustand, vfx, wawa-vfx, event-pipeline, combat, three.js]

# Dependency graph
requires:
  - phase: 31-distinct-entity-meshes
    provides: Unit/building mesh rendering and BUILDING_HEIGHTS/FOOTPRINTS exports
provides:
  - vfxStore with push/drain pattern for transient combat VFX events
  - Death detection via alive-state diff in gameStore
  - Event forwarding (building_destroyed, unit_under_attack, building_under_attack) to vfxStore
  - ReplayPlayer event passthrough (no longer discards replay events)
  - wawa-vfx installed for GPU-instanced particle effects
affects: [32-02-PLAN, 32-03-PLAN, any future VFX or combat feedback work]

# Tech tracking
tech-stack:
  added: [wawa-vfx]
  patterns: [push/drain event store, state-diff detection, cross-store event forwarding]

key-files:
  created: [viewer/src/store/vfxStore.ts]
  modified: [viewer/src/store/gameStore.ts, viewer/src/systems/ReplayPlayer.ts, viewer/package.json]

key-decisions:
  - "Push/drain pattern for VFX events: drainEvents() only calls set() if events exist (avoids empty-frame re-renders)"
  - "Death detection via state diff (prev.alive && !unit.alive) rather than relying solely on events (reliable for older replays)"
  - "Event types cover all four VFXC requirements: unit_died, building_destroyed, unit_under_attack, building_under_attack"
  - "VFX event position uses Y=0.25 for units, Y=0.5 for buildings (matching existing scene heights)"

patterns-established:
  - "Push/drain VFX store: pushEvents adds to pendingEvents, drainEvents returns-and-clears in one call"
  - "Cross-store event forwarding: gameStore.updateFromObservation pushes to vfxStore via useVFXStore.getState().pushEvents"
  - "State-diff detection: compare previous Zustand state via get() before calling set() to detect transitions"

# Metrics
duration: 2min
completed: 2026-02-20
---

# Phase 32 Plan 01: Combat Event Pipeline Summary

**Zustand VFX event store with push/drain pattern, death detection via alive-state diff, and event forwarding from both live WebSocket and replay paths**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-20T23:51:32Z
- **Completed:** 2026-02-20T23:53:45Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Created vfxStore.ts with CombatVFXEvent type covering all four VFXC requirements
- Wired death detection in gameStore via alive-state diff (comparing previous units to incoming)
- Added event forwarding for building_destroyed, unit_under_attack, building_under_attack from obs.events
- Fixed ReplayPlayer to pass through replay events instead of hardcoding empty array
- Installed wawa-vfx for GPU-instanced particle effects in subsequent plans

## Task Commits

Each task was committed atomically:

1. **Task 1: Create vfxStore and install wawa-vfx** - `6c0f05b` (feat)
2. **Task 2: Wire death detection and event forwarding in gameStore and ReplayPlayer** - `8282695` (feat)

**Plan metadata:** (pending)

## Files Created/Modified
- `viewer/src/store/vfxStore.ts` - New VFX event store with CombatVFXEvent type, pushEvents, drainEvents
- `viewer/src/store/gameStore.ts` - Added death detection via state diff, event forwarding to vfxStore, get() parameter
- `viewer/src/systems/ReplayPlayer.ts` - Changed events: [] to pass through snapshot.events
- `viewer/package.json` - Added wawa-vfx dependency

## Decisions Made
- Used push/drain pattern where drainEvents() only triggers set() when events exist, avoiding unnecessary re-renders on empty frames
- Death detection uses alive-state diff as primary mechanism (reliable for older replays that may lack events), with server events providing supplementary data (killer_id, building_type)
- VFX event positions use existing scene Y-heights: 0.25 for units, 0.5 for buildings
- CombatVFXEvent includes optional `data` field for extra context (attacker_id, building_id) without breaking the core type

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed TypeScript type error in ReplayPlayer event mapping**
- **Found during:** Task 2 (ReplayPlayer.ts modification)
- **Issue:** snapshot.events is typed as `unknown[]` in ReplaySnapshot interface; inline type annotation on map callback caused TS2345
- **Fix:** Cast each element inside the map callback via `const evt = raw as {...}` instead of typing the parameter
- **Files modified:** viewer/src/systems/ReplayPlayer.ts
- **Verification:** `npx tsc --noEmit` passes
- **Committed in:** 8282695 (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Minor type cast adjustment. No scope change.

## Issues Encountered
None beyond the type casting fix documented above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- VFX event pipeline is fully wired for both live and replay paths
- Plans 02 and 03 can subscribe to vfxStore.drainEvents() to render death particles, debris, attack lines, and camera shake
- wawa-vfx is installed and ready for VFXParticles/VFXEmitter component usage

---
*Phase: 32-combat-visual-feedback*
*Completed: 2026-02-20*
