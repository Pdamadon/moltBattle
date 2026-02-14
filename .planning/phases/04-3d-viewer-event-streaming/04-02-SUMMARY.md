---
phase: 04-3d-viewer-event-streaming
plan: 02
subsystem: api
tags: [websocket, spectator, replay, json, protocol, observation, axum]

# Dependency graph
requires:
  - phase: 03-replay-system
    provides: ReplayFile format, snapshot serialization, replay persistence
  - phase: 02-agent-api-orchestration
    provides: WebSocket infrastructure, AppState pattern, observation builder
provides:
  - Spectator WebSocket endpoint at /spectate for live match viewing
  - ResourceNodeSnapshot in Observe messages
  - Full-view observation mode (team=255 shows all units)
  - replay-export CLI tool converting .mbreplay to JSON
affects: [05-viewer-ui, viewer-integration]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Spectator registration with unique IDs for disconnect cleanup"
    - "Full-view mode (team=255) bypasses fog-of-war for spectators"
    - "Viewer-friendly JSON export from ECS snapshots"

key-files:
  created:
    - src/server/spectator.rs
    - src/cli/export.rs
  modified:
    - src/server/protocol.rs
    - src/server/observation.rs
    - src/server/websocket.rs
    - src/main.rs
    - src/cli/mod.rs

key-decisions:
  - "team=255 represents full view in build_observation (shows all units, energy=0)"
  - "Spectators tracked with UUID for disconnect cleanup (not channel address comparison)"
  - "Spectator perspective set via first JSON message: {type: spectate, match_id, perspective}"
  - "Replay export outputs to stdout for piping flexibility"
  - "Snapshot world state converted to viewer-friendly format (not raw ECS)"

patterns-established:
  - "Spectator infrastructure: separate endpoint, registration list, perspective filtering"
  - "Full-view mode: build_observation(team=255) for spectators and replay export"

# Metrics
duration: 6min
completed: 2026-02-14
---

# Phase 04 Plan 02: Spectator Endpoint & Replay Export Summary

**ResourceNodeSnapshot in observations, /spectate WebSocket with full/team perspectives, and replay-export CLI converting .mbreplay to JSON**

## Performance

- **Duration:** 6 min 27 sec
- **Started:** 2026-02-14T04:55:37Z
- **Completed:** 2026-02-14T05:02:04Z
- **Tasks:** 2
- **Files modified:** 11

## Accomplishments
- Resource nodes included in every Observe message with active status, respawn timer, and channeling team
- Spectator WebSocket endpoint at /spectate with full/team_0/team_1 perspective support
- Full-view observation mode (team=255) shows all units without fog-of-war
- CLI tool exports .mbreplay files to viewer-friendly JSON on stdout

## Task Commits

Each task was committed atomically:

1. **Task 1: Add ResourceNodeSnapshot to protocol and observation** - `8aa8ec4` (feat)
   - ResourceNodeSnapshot struct with id, position, active, respawn_ticks_remaining, channeling_team
   - Added resource_nodes field to ServerMessage::Observe
   - Query resource nodes in build_observation (always visible like control points)
   - Determine channeling team by checking Channeling component

2. **Task 2: Spectator WebSocket endpoint and replay-export CLI** - `c9066ff` (feat)
   - Spectator endpoint at /spectate with perspective filtering
   - team=255 support in build_observation for full view
   - SpectatorInfo tracking in AppState with UUID-based cleanup
   - cli/export.rs converts replay snapshots to viewer JSON format
   - ReplayExport subcommand outputs to stdout

## Files Created/Modified
- `src/server/protocol.rs` - Added ResourceNodeSnapshot struct
- `src/server/observation.rs` - Query resource nodes, team=255 full-view support
- `src/server/spectator.rs` - Spectator WebSocket handler with perspective filtering
- `src/server/websocket.rs` - Added spectators field to AppState
- `src/cli/export.rs` - Replay to JSON export with viewer-friendly format
- `src/main.rs` - /spectate route, ReplayExport CLI subcommand
- `src/cli/mod.rs` - Added export module
- `src/server/mod.rs` - Added spectator module
- `src/cli/runner.rs` - Initialize spectators field in AppState
- `src/server/session.rs` - Initialize spectators field in test AppState

## Decisions Made

**1. team=255 represents full view**
- Rationale: Need a special team value for spectators/replay export that bypasses fog-of-war
- Implementation: build_observation checks `team == 255`, includes all units, sets energy=0
- Alternative considered: Separate function for full observations (rejected - code duplication)

**2. Spectator identified by UUID, not channel address**
- Rationale: Raw pointer comparison across await points violates Send trait
- Implementation: Generate UUID on connection, use for disconnect cleanup
- Verified: Compiles, tests pass, Send requirement satisfied

**3. Spectator perspective via first message**
- Rationale: WebSocket upgrade doesn't support query params easily in axum
- Implementation: Client sends `{"type": "spectate", "match_id": "...", "perspective": "full"}`
- Perspectives: "full" (team=255), "team_0" (team=0), "team_1" (team=1)

**4. Replay export outputs to stdout**
- Rationale: Unix philosophy - pipe to jq, redirect to file, process in streaming fashion
- Implementation: serde_json::to_writer_pretty(stdout, &export)
- Alternative considered: --output flag (deferred - stdout-first keeps it simple)

**5. Snapshot conversion to viewer format**
- Rationale: Raw ECS UnitStateData with fixed-point bits isn't viewer-friendly
- Implementation: Deserialize WorldStateData, map to ExportUnit/ExportControlPoint/ExportResourceNode
- Fields simplified: x/y as i32, unit_id as string "team:index", unit_type as string

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed borrow checker error in resource node query**
- **Found during:** Task 1 (ResourceNodeSnapshot implementation)
- **Issue:** Cannot borrow world mutably for channeling query while immutably borrowed by resource node iterator
- **Fix:** Collect resource node data into Vec first, then query channeling separately
- **Files modified:** src/server/observation.rs
- **Verification:** cargo test passes (103 tests)
- **Committed in:** 8aa8ec4 (Task 1 commit)

**2. [Rule 3 - Blocking] Added spectators field to all AppState initializers**
- **Found during:** Task 2 (Compilation after adding spectators to AppState)
- **Issue:** AppState struct updated but not all initialization sites (runner.rs, session.rs tests)
- **Fix:** Added `spectators: Arc::new(Mutex::new(Vec::new()))` to runner.rs and session.rs
- **Files modified:** src/cli/runner.rs, src/server/session.rs
- **Verification:** cargo build succeeds, cargo test passes
- **Committed in:** c9066ff (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both auto-fixes required for compilation. No scope creep - all fixes necessary to complete planned tasks.

## Issues Encountered

**Spectator disconnect cleanup pattern**
- Problem: Initial implementation used raw pointer comparison (`as *const _`) which violates Send trait across await
- Solution: Added `spectator_id: String` (UUID) field to SpectatorInfo for comparison
- Outcome: Clean, thread-safe disconnect cleanup without Send violations

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for viewer UI:**
- Spectator endpoint at /spectate accepts WebSocket connections
- Observe messages include resource_nodes with channeling state
- Full-view mode (team=255) available for replay playback
- replay-export CLI produces viewer-friendly JSON

**Spectator broadcasting deferred:**
- Infrastructure in place (SpectatorInfo tracking, perspective filtering)
- Actual broadcasting from orchestrator to spectators not yet implemented
- Will be wired when viewer UI needs live spectating
- Current focus: replay playback (which has all data via export CLI)

**No blockers:**
- All 103 library tests passing
- Build successful
- ResourceNodeSnapshot serialization working
- Export CLI tested manually (loads replay, outputs JSON)

---
*Phase: 04-3d-viewer-event-streaming*
*Completed: 2026-02-14*
