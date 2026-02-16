---
phase: 17-competitive-infrastructure
plan: 01
subsystem: database
tags: [sqlite, sqlx, elo, competitive]

# Dependency graph
requires:
  - phase: 16-web-portal
    provides: REST API routes foundation and AppState structure
provides:
  - SQLite database with agents and matches tables
  - ELO rating calculation module with tested algorithm
  - Database pool integrated into AppState for all handlers
  - Agent persistence on WebSocket registration
affects: [17-02, 17-03, leaderboard, match-history]

# Tech tracking
tech-stack:
  added: [sqlx 0.8, chrono 0.4]
  patterns: [in-memory SQLite for tests, include_str for migrations, INSERT OR IGNORE for idempotent persistence]

key-files:
  created:
    - migrations/001_init.sql
    - src/server/competitive/mod.rs
    - src/server/competitive/db.rs
    - src/server/competitive/elo.rs
  modified:
    - Cargo.toml
    - src/server/mod.rs
    - src/server/websocket.rs
    - src/server/session.rs
    - src/main.rs
    - src/cli/runner.rs
    - tests/integration_agent.rs

key-decisions:
  - "Use sqlx query() with .bind() (runtime-checked) instead of query!() macros (compile-time) to avoid DATABASE_URL requirement"
  - "In-memory SQLite pools for tests and local matches (no persistent DB needed for ephemeral runs)"
  - "INSERT OR IGNORE for agent persistence (reconnecting agents don't fail)"
  - "ELO K-factor=32 as function parameter (caller decides aggression, not hardcoded)"

patterns-established:
  - "Migration runner splits SQL by semicolon, filters comments, handles multi-line statements"
  - "Test helper create_test_app_state() is async and creates in-memory DB"
  - "Database pool created at server startup before AppState initialization"

# Metrics
duration: 7min
completed: 2026-02-16
---

# Phase 17 Plan 01: Competitive Infrastructure Foundation Summary

**SQLite database with agents/matches tables, ELO rating calculation, and database pool wired into AppState for persistent competitive tracking**

## Performance

- **Duration:** 7 min
- **Started:** 2026-02-16T07:14:25Z
- **Completed:** 2026-02-16T07:21:08Z
- **Tasks:** 2
- **Files modified:** 12

## Accomplishments
- SQLite database schema with agents (ELO, wins, losses) and matches (results, ELO changes, replay paths) tables
- ELO rating calculation as pure function with 4 passing unit tests (equal ratings, upset victories, minimum changes)
- Database pool integrated into AppState, accessible by all route handlers and orchestrator
- Agent registration persists to database via ensure_agent_exists (INSERT OR IGNORE for idempotent reconnects)
- All 300 existing tests pass with in-memory database pools

## Task Commits

Each task was committed atomically:

1. **Task 1: Create database schema, competitive module with db.rs and elo.rs** - `7dd7f61` (feat)
   - Added sqlx and chrono dependencies
   - Created migrations/001_init.sql with agents/matches schema and indexes
   - Implemented competitive::db module (create_pool, run_migrations, ensure_agent_exists)
   - Implemented competitive::elo module (calculate_elo_change with 4 tests)

2. **Task 2: Wire SqlitePool into AppState and agent DB registration** - `78e5ac1` (feat)
   - Added db_pool field to AppState
   - Server creates pool and runs migrations on startup
   - Agent registration calls ensure_agent_exists after in-memory registry insert
   - Updated all test helpers to use in-memory SQLite

## Files Created/Modified

### Created
- `migrations/001_init.sql` - Agents and matches schema with indexes for leaderboard/history queries
- `src/server/competitive/mod.rs` - Module exports for db and elo
- `src/server/competitive/db.rs` - Pool creation, migration runner, ensure_agent_exists
- `src/server/competitive/elo.rs` - ELO calculation with 4 unit tests

### Modified
- `Cargo.toml` - Added sqlx 0.8 (runtime-tokio, sqlite) and chrono 0.4 (serde)
- `src/server/mod.rs` - Registered competitive module
- `src/server/websocket.rs` - Added db_pool field to AppState
- `src/server/session.rs` - Agent registration calls ensure_agent_exists, test helper async with in-memory DB
- `src/main.rs` - Create pool and run migrations before AppState, import competitive module
- `src/cli/runner.rs` - Local match runner uses in-memory SQLite
- `tests/integration_agent.rs` - Test server uses in-memory SQLite

## Decisions Made

**1. Use runtime-checked sqlx queries instead of compile-time macros**
- Avoided query!() macros which require DATABASE_URL at compile time
- Used query() with .bind() for runtime type safety
- Simpler build process, no migration verification at compile time

**2. In-memory SQLite for tests and local matches**
- Tests use sqlite::memory: for isolation
- Local match runner (cargo run -- match) uses in-memory DB (no persistence needed)
- Server (cargo run -- serve) uses moltbattle.db file (persistent leaderboard)

**3. Migration runner handles multi-line SQL and comments**
- Split by semicolon, filter comment lines, clean whitespace
- include_str!() embeds migration at compile time (no file I/O at runtime)
- Fixed initial bug where last statement without trailing semicolon was dropped

**4. ELO K-factor as parameter (not hardcoded)**
- calculate_elo_change(winner_elo, loser_elo, k_factor) allows caller flexibility
- Typically K=32 for standard chess, but caller can adjust for faster/slower convergence

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed migration runner to parse SQL correctly**
- **Found during:** Task 2 (tests failing with "no such table: agents")
- **Issue:** Initial migration splitter by semicolon didn't handle:
  - Multi-line CREATE TABLE statements
  - Comment lines (-- prefix)
  - Last statement without trailing semicolon
- **Fix:** Enhanced run_migrations to filter comment lines, join multi-line statements, handle missing trailing semicolons
- **Files modified:** src/server/competitive/db.rs
- **Verification:** All session tests pass, moltbattle.db created with correct schema
- **Committed in:** 78e5ac1 (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (blocking)
**Impact on plan:** Essential bug fix for migration runner. Plan assumed simple semicolon split would work, but SQL comments and multi-line statements required proper parsing.

## Issues Encountered

**Migration parsing:** Initial implementation split by semicolon naively, which dropped the last CREATE INDEX statement (no trailing semicolon) and included comment lines as SQL. Fixed by filtering comments and handling incomplete statements.

## User Setup Required

None - no external service configuration required. Server creates moltbattle.db automatically on first start.

## Next Phase Readiness

**Ready for 17-02 (Leaderboard API):**
- Database schema complete with agents table (elo, wins, losses)
- idx_agents_elo index for efficient ORDER BY elo DESC queries
- AppState.db_pool accessible by all route handlers

**Ready for 17-03 (Match Recording):**
- Matches table schema ready for INSERT after match completion
- Foreign keys to agents table enforce referential integrity
- Columns for ELO changes, replay paths, win reasons

**No blockers.** Database foundation is solid and tested.

---
*Phase: 17-competitive-infrastructure*
*Completed: 2026-02-16*
