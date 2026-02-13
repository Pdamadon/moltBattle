---
phase: 02-agent-api-orchestration
plan: 01
subsystem: api
tags: [axum, tokio, websocket, json, serde, protocol]

# Dependency graph
requires:
  - phase: 01-deterministic-simulation-core
    provides: UnitId type and core simulation types
provides:
  - Async dependencies (axum, tokio, serde_json, jsonschema, tracing, clap, uuid)
  - Complete JSON message protocol for agent-server communication
  - ClientMessage and ServerMessage enums with internally tagged JSON
  - UnitAction enum covering all Gold-tier commands
affects: [02-02, 02-03, 02-04, 02-05, 02-06, 02-07]

# Tech tracking
tech-stack:
  added: [axum, tokio, serde_json, jsonschema, tracing, tracing-subscriber, clap, uuid]
  patterns: [internally-tagged serde enums, snake_case JSON, protocol-driven design]

key-files:
  created:
    - src/server/mod.rs
    - src/server/protocol.rs
  modified:
    - Cargo.toml
    - src/lib.rs

key-decisions:
  - "Use internally tagged serde enums for JSON protocol (type field as discriminator)"
  - "Snake_case JSON field names for agent-friendly protocol"
  - "UnitAction covers all Gold-tier commands: move, attack, use_tactic, hold"

patterns-established:
  - "Protocol types use Debug, Clone, Serialize, Deserialize derives"
  - "All protocol enums use #[serde(tag = \"type\", rename_all = \"snake_case\")]"
  - "Supporting types (UnitInfo, UnitSnapshot, etc.) are structs, not enums"

# Metrics
duration: 3min
completed: 2026-02-13
---

# Phase 02 Plan 01: Dependencies & Protocol Summary

**Async WebSocket stack (axum/tokio) and complete JSON message protocol with internally-tagged enums for agent communication**

## Performance

- **Duration:** 3 min 7 sec
- **Started:** 2026-02-13T23:50:29Z
- **Completed:** 2026-02-13T23:53:36Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Added all async dependencies for Phase 2 (axum, tokio, serde_json, jsonschema, tracing, clap, uuid)
- Defined complete JSON message protocol with 4 ClientMessage variants and 7 ServerMessage variants
- Implemented UnitAction enum covering all Gold-tier commands (move, attack, use_tactic, hold)
- All protocol types serialize to internally-tagged JSON with snake_case field names
- All protocol tests pass with zero Phase 1 regressions

## Task Commits

Each task was committed atomically:

1. **Task 1: Add async dependencies and create server module skeleton** - `9163a99` (chore)
2. **Task 2: Define JSON message protocol types** - `f54037e` (feat)

## Files Created/Modified
- `Cargo.toml` - Added axum, tokio, serde_json, jsonschema, tracing, tracing-subscriber, clap, uuid dependencies
- `Cargo.lock` - Updated with all new dependencies
- `src/lib.rs` - Added server module export
- `src/server/mod.rs` - Server module root with protocol submodule declaration
- `src/server/protocol.rs` - Complete message protocol types with ClientMessage, ServerMessage, UnitAction enums

## Decisions Made

**Use internally tagged enums for JSON protocol**
- Rationale: Provides clean JSON with `{"type": "action_name", ...fields}` format that's easy for agents to parse
- Alternative considered: Externally tagged (wrapping), rejected for verbosity

**Snake_case JSON field names**
- Rationale: Common in Python/JavaScript agent implementations, more ergonomic than camelCase or PascalCase
- Applied via `#[serde(rename_all = "snake_case")]`

**UnitAction as separate enum**
- Rationale: Actions are nested within ClientMessage::Action, deserve their own type for clarity
- Covers all Gold-tier commands: move, attack, use_tactic, hold

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

**Dependency version conflict with tracing-attributes**
- Problem: Initial `cargo add tracing` failed due to locked tracing-attributes version
- Resolution: Ran `cargo update` to update lock file, allowing tracing-attributes 0.1.31 to be added
- No impact on functionality

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for next phases:**
- Protocol types fully defined and tested
- All async dependencies available
- ClientMessage covers agent lifecycle: Register → Queue → Action → Disconnect
- ServerMessage covers server lifecycle: Registered → Queued → MatchStart → Observe → ActionAck/Error → MatchEnd
- UnitAction supports all Gold-tier commands needed for plan 02-02 through 02-07

**No blockers or concerns.**

---
*Phase: 02-agent-api-orchestration*
*Completed: 2026-02-13*
