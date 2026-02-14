---
phase: 02-agent-api-orchestration
plan: 04
subsystem: api
tags: [validation, error-handling, bevy-ecs, websocket]

# Dependency graph
requires:
  - phase: 02-03
    provides: Match orchestrator with command application pipeline
  - phase: 02-01
    provides: Protocol definitions for UnitAction and ServerMessage::Error
provides:
  - Command validation module with 12 error types and descriptive messages
  - Message size validation (64KB limit)
  - Action validation (ownership, existence, liveness, bounds, tactics)
  - Validation integration in session and orchestrator
affects: [02-05, agent-integration, testing]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Validation errors return descriptive ServerMessage::Error with code and message"
    - "Batch validation returns list of (index, error) pairs for partial application"
    - "World requires &mut for queries in validation functions"

key-files:
  created:
    - src/server/validation.rs
  modified:
    - src/server/mod.rs
    - src/server/session.rs
    - src/server/orchestrator.rs

key-decisions:
  - "Validation accepts &mut World instead of &World (required for bevy_ecs queries)"
  - "Invalid actions are rejected with errors, but valid actions in same batch still apply"
  - "Message size validation happens before JSON parsing to catch oversized messages early"
  - "Tactic names are case-insensitive ('SCAN' and 'scan' both accepted)"
  - "Max 5 actions per tick enforced (one per unit maximum)"

patterns-established:
  - "ValidationError::to_error_message() converts errors to protocol messages"
  - "Orchestrator uses try_send for validation errors (non-blocking in sync context)"
  - "validate_action_batch collects all errors before returning (doesn't fail-fast)"

# Metrics
duration: 4min
completed: 2026-02-13
---

# Phase 02 Plan 04: Command Validation Summary

**12 validation error types with descriptive messages for agent debugging, integrated into session and orchestrator pipelines**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-13T16:35:08Z
- **Completed:** 2026-02-13T16:38:49Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Comprehensive validation module with 12 error types (message size, ownership, existence, liveness, bounds, tactics, duplicates)
- Descriptive error messages agents can use for debugging (shows unit IDs, team assignments, valid tactics, etc.)
- Message size limit (64KB) enforced before parsing
- Batch validation allows partial application (valid actions still execute if some fail)
- 10 unit tests covering all validation paths
- All 80 tests passing (no regressions)

## Task Commits

Each task was committed atomically:

1. **Task 1: Create command validation module with descriptive errors** - `75ec5fc` (feat)
2. **Task 2: Integrate validation into orchestrator command pipeline** - `e288e44` (feat)

## Files Created/Modified
- `src/server/validation.rs` - ValidationError enum, validate_message_size, validate_action, validate_action_batch with 10 unit tests
- `src/server/mod.rs` - Added validation module export
- `src/server/session.rs` - Added message size validation before parsing
- `src/server/orchestrator.rs` - Added batch validation in apply_commands with error sending

## Decisions Made

**World mutability for validation:** validate_action requires `&mut World` because bevy_ecs queries need mutable access. This is fine since validation happens inside the command application phase where we already have mutable world access.

**Partial batch application:** When validating a batch of actions, we collect all errors and only skip the invalid ones. Valid actions in the same batch still execute. This prevents one bad action from blocking an entire tick's commands.

**Case-insensitive tactics:** Tactic name validation uses `.to_lowercase()` so agents can send "SCAN", "Scan", or "scan" and all are accepted. This reduces friction for agent developers.

**Early size validation:** Message size is validated before JSON parsing, so oversized messages don't consume parsing resources.

**Max actions enforcement:** Limited to 5 actions per tick (one per unit) to prevent abuse and ensure fair resource usage.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

**Borrow checker with World queries:** Initial implementation used `&World` for validation functions, but bevy_ecs queries require `&mut World`. Fixed by changing function signatures to accept `&mut World` and updating all test calls to use `let mut world`.

**Non-blocking error sending:** In orchestrator's sync context, used `try_send` instead of blocking `send` to avoid potential deadlocks when sending validation errors to agents.

## Next Phase Readiness

- Validation module ready for integration testing in 02-05 (end-to-end agent tests)
- Error messages provide clear debugging information for agent developers
- All validation paths tested in isolation
- No blockers for next phase

**Potential improvements for future phases:**
- Add rate limiting for message frequency (beyond scope of current plan)
- Track validation error metrics for monitoring (can add in observability phase)
- Consider caching unit existence checks if performance becomes issue (premature optimization)

---
*Phase: 02-agent-api-orchestration*
*Completed: 2026-02-13*
