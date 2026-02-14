---
phase: 04-3d-viewer-event-streaming
plan: 03
subsystem: viewer-data-pipeline
tags: [zustand, websocket, interpolation, react, typescript, three.js]

# Dependency graph
requires:
  - phase: 04-01
    provides: Viewer foundation with React, R3F, TypeScript protocol types
  - phase: 04-02
    provides: Spectator endpoint, ResourceNodeSnapshot in observations

provides:
  - WebSocket client connecting to /spectate endpoint with reconnection
  - Zustand stores managing game state and viewer settings
  - Interpolation buffer smoothing 10Hz server updates to 60fps rendering
  - Data pipeline from WebSocket → Store → Interpolator ready for 3D components

affects: [04-04, 04-05, 04-06, 04-07]

# Tech tracking
tech-stack:
  added: [zustand]
  patterns:
    - "Singleton pattern for WebSocketClient and InterpolationBuffer"
    - "Store accessed via getState() in non-React contexts"
    - "Exponential backoff reconnection (max 30s delay)"
    - "150ms render delay for interpolation buffer"
    - "Linear interpolation (lerp) between 10Hz snapshots"

key-files:
  created:
    - viewer/src/store/gameStore.ts
    - viewer/src/store/viewerStore.ts
    - viewer/src/systems/WebSocketClient.ts
    - viewer/src/systems/Interpolator.ts
  modified:
    - viewer/src/types/protocol.ts

key-decisions:
  - "Units indexed by 'team_index' key for O(1) lookups"
  - "Control points and resource nodes indexed by id"
  - "150ms render delay balances network jitter buffer with spectator latency"
  - "Linear interpolation sufficient for grid-based 10Hz movement"
  - "Clamped alpha prevents extrapolation beyond latest snapshot"
  - "Reconnection with exponential backoff up to 30s, max 10 attempts"
  - "changePerspective() disconnects/reconnects (simple server-side filtering)"

patterns-established:
  - "Singleton exports for global systems (spectatorClient, interpolationBuffer)"
  - "Zustand stores use batch updates via set() for multiple fields"
  - "WebSocketClient dispatches to stores via getState() (not hooks)"
  - "InterpolationBuffer uses performance.now() for high-precision timestamps"

# Metrics
duration: 3min
completed: 2026-02-14
---

# Phase 04 Plan 03: Data Pipeline Summary

**WebSocket spectator client with reconnection, Zustand stores for game state and viewer settings, interpolation buffer smoothing 10Hz to 60fps with 150ms render delay**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-14T04:53:01Z
- **Completed:** 2026-02-14T04:55:51Z
- **Tasks:** 3
- **Files modified:** 5

## Accomplishments

- WebSocket client connects to /spectate, sends spectate message, dispatches Observe/MatchStart/MatchEnd to stores
- gameStore indexes units by team_index, control points/resource nodes by id for O(1) lookups
- viewerStore tracks perspective, playback mode, speed, pause state, replay tick
- InterpolationBuffer stores 5 snapshots (500ms) and lerps positions with 150ms render delay
- Full data pipeline ready: WebSocket → Store → Interpolator → (3D components in next plan)

## Task Commits

Each task was committed atomically:

1. **Task 1: Zustand game state and viewer settings stores** - `c5575cb` (feat)
2. **Task 2: WebSocket spectator client with reconnection** - `6e83a7d` (feat)
3. **Task 3: Entity interpolation system for 10Hz to 60fps smoothing** - `0843772` (feat)

## Files Created/Modified

- `viewer/src/store/gameStore.ts` - Zustand store for connection, match metadata, tick data, units/CPs/resource nodes indexed
- `viewer/src/store/viewerStore.ts` - Zustand store for perspective, playback mode, speed, pause, replay tick
- `viewer/src/systems/WebSocketClient.ts` - WebSocket client with reconnection, message dispatching to stores
- `viewer/src/systems/Interpolator.ts` - Interpolation buffer with 150ms render delay, lerps 10Hz snapshots to 60fps positions
- `viewer/src/types/protocol.ts` - Added ResourceNodeSnapshot interface, added resource_nodes to ObserveMessage

## Decisions Made

1. **Units indexed by 'team_index' key**: `${unit.unit_id.team}_${unit.unit_id.index}` enables O(1) lookups in store and interpolator
2. **150ms render delay**: Balances network jitter buffer (prevents stuttering) with acceptable spectator latency
3. **Linear interpolation**: Sufficient for grid-based movement at 10Hz, simpler than cubic/hermite
4. **Clamped alpha (0-1)**: Prevents extrapolation beyond latest snapshot, avoids predicting future positions
5. **Exponential backoff reconnection**: Max 30s delay, 10 attempts, gracefully handles server restarts
6. **changePerspective via disconnect/reconnect**: Simple approach, server filters per-connection

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Data pipeline complete and ready for 3D component integration
- Next: Plan 04-04 (3D unit rendering with meshes, health bars, interpolated positions)
- Interpolator can be consumed via `interpolationBuffer.getInterpolatedPositions()` in useFrame hooks
- Stores can be consumed via `useGameStore()` and `useViewerStore()` hooks in React components

**Blockers:** None

**Concerns:** None - all TypeScript compiles, build succeeds, data flow established

---
*Phase: 04-3d-viewer-event-streaming*
*Completed: 2026-02-14*
