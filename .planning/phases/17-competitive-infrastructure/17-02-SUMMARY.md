---
phase: 17-competitive-infrastructure
plan: 02
subsystem: competitive-api
tags: [persistence, rest-api, elo, camelcase, database-queries]

# Dependency graph
requires:
  - phase: 17-competitive-infrastructure
    plan: 01
    provides: Database schema, ELO calculation, db_pool in AppState
  - phase: 16-web-portal
    plan: 02
    provides: REST API route handlers and Axum router
affects: [17-03-matchmaking, web-portal-frontend]

# Tech tracking
tech-stack:
  added: []
  patterns: [transactional-match-persistence, serde-rename-all-camelcase, live-match-aggregation]

key-files:
  created:
    - src/server/competitive/persistence.rs
  modified:
    - src/server/competitive/mod.rs
    - src/server/orchestrator.rs
    - src/server/routes/matches.rs
    - src/server/routes/leaderboard.rs
    - src/server/routes/agents.rs

key-decisions:
  - "persist_match_result uses transaction to atomically update ELO and record match (no race condition)"
  - "Match persistence happens in send_match_end AFTER sending messages to agents (non-blocking for agent communication)"
  - "REST endpoints use serde rename_all = camelCase to match TypeScript frontend types automatically"
  - "get_matches merges DB completed matches with in-memory live matches for complete listing"
  - "ELO history reconstructed from match records by walking backwards then forwards (elo_before + elo_change)"
  - "All REST query failures return empty collections and log errors (graceful degradation, no crashes)"

patterns-established:
  - "Database query functions return internal row structs, route handlers map to Serialize response types"
  - "Optional values (started_at, elo_before, elo_change) handled with unwrap_or defaults"
  - "RFC3339 timestamps from DB parsed to unix timestamps or YYYY-MM-DD dates for frontend"

# Metrics
duration: 6min
completed: 2026-02-16
---

# Phase 17 Plan 02: Match Result Persistence and REST API Integration Summary

**Match results persist to SQLite after every completed match with transactional ELO updates, and all REST API endpoints serve real database data with camelCase JSON**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-16T07:20:25Z
- **Completed:** 2026-02-16T07:26:12Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- Match results persist to SQLite after every completed match (elimination, VP, time limit, forfeit, surrender)
- ELO ratings updated transactionally (winner +1 to +32, loser -1 to -32, no race conditions)
- Leaderboard REST endpoint returns real agent rankings sorted by ELO DESC
- Match history REST endpoint returns real completed matches + live in-memory matches
- Agent profile REST endpoint returns real stats, match history, and computed ELO history
- All JSON responses use camelCase field names matching TypeScript api.ts types (agentName not agent_name, winRate not win_rate)

## Task Commits

Each task was committed atomically:

1. **Task 1: Create persistence.rs and wire db_pool into orchestrator** - `0a0044a` (feat)
   - Created persistence.rs with persist_match_result (transactional ELO updates)
   - Added get_leaderboard, get_match_list, get_match_detail, get_agent_profile query functions
   - Added db_pool field to MatchOrchestrator struct
   - Updated new() and with_tick_delay() constructors to accept db_pool parameter
   - Added persistence call in send_match_end() AFTER sending MatchEnd messages to agents
   - run_orchestrator_loop_with_delay() passes db_pool from AppState to orchestrator

2. **Task 2: Replace mock REST API data with real database queries** - `d7ae21a` (feat)
   - Added State<Arc<AppState>> extractors to all 3 REST route handlers (matches, leaderboard, agents)
   - Added #[serde(rename_all = "camelCase")] to all response structs for automatic field name conversion
   - get_matches() queries DB completed matches and merges with live in-memory matches from match_assignments
   - get_match_by_id() queries DB with fallback to unknown status for missing matches
   - get_leaderboard() queries DB sorted by ELO DESC, computes rank from position, win_rate from wins/(wins+losses)
   - get_agent_profile() queries DB with match history, reconstructs ELO history by walking records backwards then forwards

## Files Created/Modified

### Created
- `src/server/competitive/persistence.rs` - Match persistence, leaderboard, match list/detail, agent profile queries

### Modified
- `src/server/competitive/mod.rs` - Added pub mod persistence
- `src/server/orchestrator.rs` - Added db_pool field, updated constructors, added persist_match_result call in send_match_end
- `src/server/routes/matches.rs` - Real DB queries with State extractor, camelCase serialization, live match aggregation
- `src/server/routes/leaderboard.rs` - Real DB queries with State extractor, camelCase serialization
- `src/server/routes/agents.rs` - Real DB queries with State extractor, camelCase serialization, ELO history computation

## Decisions Made

**1. Transactional match persistence in send_match_end**
- persist_match_result wraps all DB operations in a transaction (begin/commit)
- Query current ELO for both agents, calculate changes, update agents table, insert matches table
- Ensures atomicity: either all updates succeed or all rollback (no partial ELO updates)
- Placed AFTER sending MatchEnd messages to agents (non-blocking for agent communication)

**2. serde rename_all = "camelCase" for all response structs**
- Rust struct fields use snake_case (team0_name, win_rate, agent_id)
- TypeScript frontend expects camelCase (team0Name, winRate, agentId)
- Added #[serde(rename_all = "camelCase")] to 6 response structs: MatchListItem, MatchDetail, LeaderboardEntry, AgentProfile, AgentMatchRecord, EloHistoryPoint
- Automatic field name conversion, no manual rename attributes needed

**3. get_matches merges DB completed matches with in-memory live matches**
- Query persistence::get_match_list for completed matches from DB
- Query app_state.match_assignments for currently running matches
- Group live matches by match_id, extract team0/team1 agent names
- Return combined list with status "complete" (from DB) or "live" (from memory)

**4. ELO history reconstruction from match records**
- DB stores elo_before and elo_change for each match (not full history)
- Agent profile query walks match history backwards to compute starting ELO: current_elo - sum(elo_change)
- Then walks forwards, building EloHistoryPoint for each match: date + (current_elo += elo_change)
- Provides timeline chart data for frontend without storing every ELO snapshot

**5. Graceful degradation on query failures**
- All REST endpoints handle Result<T, sqlx::Error> from persistence queries
- On error: log error via tracing::error, return empty collections or default values
- Prevents endpoint crashes, allows frontend to render "No data" instead of error page

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - implementation straightforward, all tests passed on first try.

## User Setup Required

None - database schema already exists from 17-01, persistence automatic on match completion.

## Next Phase Readiness

**Ready for 17-03 (Matchmaking Queue):**
- Match persistence fully functional, ELO ratings update after every match
- Leaderboard API serves real rankings for matchmaking pairing algorithm
- Agent profile API provides ELO history for debugging matchmaking fairness

**Ready for Web Portal Frontend Updates:**
- All REST endpoints return camelCase JSON matching TypeScript api.ts types
- No frontend changes needed, existing TanStack Query hooks will now receive real data
- Leaderboard table, match list table, agent profile page all functional with real data

**No blockers.** Competitive infrastructure foundation complete.

---
*Phase: 17-competitive-infrastructure*
*Completed: 2026-02-16*
