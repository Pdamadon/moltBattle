---
phase: 16-web-portal
plan: 02
subsystem: api
tags: [axum, tower-http, rest-api, json, static-serving]

# Dependency graph
requires:
  - phase: 16-01
    provides: Viewer React app with routing and data fetching hooks
provides:
  - REST API endpoints with mock data (/api/matches, /api/leaderboard, /api/agents/{id}, /api/matches/{id})
  - Static file serving with SPA fallback for client-side routing
  - Tower-HTTP integration for file serving
affects: [16-03, 16-04, 17-api-integration]

# Tech tracking
tech-stack:
  added: [tower-http 0.6]
  patterns: [REST handlers with Axum extractors, SPA fallback routing, mock data responses]

key-files:
  created:
    - src/server/routes/mod.rs
    - src/server/routes/matches.rs
    - src/server/routes/leaderboard.rs
    - src/server/routes/agents.rs
  modified:
    - Cargo.toml
    - src/server/mod.rs
    - src/main.rs

key-decisions:
  - "Mock data handlers don't use AppState - return hardcoded JSON for Phase 16, real data in Phase 17"
  - "Axum 0.8 uses {id} path syntax not :id - matches current Axum version"
  - "REST routes before WebSocket routes in router chain - ensures /api/* never fallback to static files"
  - "ServeDir fallback with not_found_service serves index.html for SPA client-side routing"

patterns-established:
  - "REST handlers as simple async functions returning Json<T> with Serialize structs"
  - "Path parameters via Path extractor (Path<String> for {id})"
  - "Router chains: API routes -> WebSocket routes -> static fallback (priority order)"

# Metrics
duration: 2min
completed: 2026-02-16
---

# Phase 16 Plan 02: REST API Backend Summary

**Axum REST API with 4 mock JSON endpoints and tower-http SPA-compatible static file serving**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-16T05:56:04Z
- **Completed:** 2026-02-16T05:58:10Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments
- REST API endpoints return mock JSON data for matches, leaderboard, agent profiles, match details
- Static file serving with SPA fallback for React Router client-side navigation
- Tower-HTTP integrated for efficient file serving from viewer/dist directory
- All existing WebSocket functionality preserved

## Task Commits

Each task was committed atomically:

1. **Task 1: Create REST API route handlers with mock data** - `255e5dd` (feat)
2. **Task 2: Wire REST routes and static file serving into Axum router** - `b73f0c7` (feat)

## Files Created/Modified
- `Cargo.toml` - Added tower-http dependency with fs feature
- `src/server/mod.rs` - Added routes module to server
- `src/server/routes/mod.rs` - Route module exposing matches, leaderboard, agents
- `src/server/routes/matches.rs` - GET /api/matches (list) and /api/matches/{id} (detail) handlers with MatchListItem and MatchDetail structs
- `src/server/routes/leaderboard.rs` - GET /api/leaderboard handler with LeaderboardEntry struct
- `src/server/routes/agents.rs` - GET /api/agents/{id} handler with AgentProfile, AgentMatchRecord, EloHistoryPoint structs
- `src/main.rs` - Router updated with REST routes, WebSocket routes, and ServeDir fallback for SPA

## Decisions Made

1. **Mock data only, no AppState dependency:** Phase 16 uses hardcoded mock data to unblock frontend development. Phase 17 will wire real database/ELO system and add State extractors to handlers.

2. **Axum 0.8 path syntax:** Used `{id}` syntax for path parameters (not `:id`) to match Axum 0.8 conventions.

3. **Router chain priority:** REST API routes registered first, then WebSocket routes, then fallback_service. Ensures `/api/*` paths never fall through to static file serving.

4. **SPA fallback pattern:** `ServeDir::new("viewer/dist").not_found_service(ServeFile::new("viewer/dist/index.html"))` ensures all non-API, non-WebSocket routes serve index.html for client-side routing.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - all tasks completed without obstacles.

## User Setup Required

None - no external service configuration required. Mock data is hardcoded.

## Next Phase Readiness

- REST API endpoints functional and returning mock JSON
- Static file serving ready for viewer app deployment
- Phase 16-03 can now integrate fetch hooks with backend endpoints
- Phase 17 can replace mock handlers with real data sources without changing route structure

**Blocker note:** viewer/dist must exist for ServeDir fallback (created in 16-01). Server will start but 404 on non-API routes if viewer/dist missing.

---
*Phase: 16-web-portal*
*Completed: 2026-02-16*
