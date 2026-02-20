# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-20)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** v4.0 -- Viewer & Cleanup

## Current Position

Phase: 27 - Server VP/CP Removal
Plan: 03 of 3 completed
Status: In progress
Last activity: 2026-02-20 -- Completed 27-03-PLAN.md

Progress: v1.0 [====] | v2.0 [====] | v3.0 [====] | v4.0 [........] 0/8 phases

## Performance Metrics

**v1.0 Velocity:**
- Total plans completed: 21
- Average duration: 8.5 min
- Total execution time: 2.96 hours

**v2.0 Velocity:**
- Total plans completed: 50
- Average duration: 4.6 min
- Total execution time: 3.54 hours

**v3.0 Velocity:**
- Total plans completed: 20
- Average duration: 4.9 min
- Total execution time: 1.62 hours

## Accumulated Context

### Decisions

- Building elimination is the win condition (VP/control points vestigial since v2.0)
- Phase 27 clean break: VP/CP fields and enum variants DELETED (no users, no backward compat)
- Fix health bar useState/useFrame anti-pattern before adding new overlay components
- Two new npm deps for viewer: @react-three/postprocessing, wawa-vfx
- Materials library before post-processing (centralized emissive values for Bloom targeting)

### Pending Todos

None.

### Blockers/Concerns

- Pre-existing test failure: replay::snapshot::tests::test_unit_serialization (unrelated to v3.0/v4.0 work)
- Legacy code cleanup: validate_action/parse_llm_response -- RESOLVED in 27-03
- Uncommitted changes on disk: VP threshold removal in game_state.rs, buildings-only elimination in tick.rs

## Session Continuity

Last session: 2026-02-20
Stopped at: Completed 27-03-PLAN.md
Resume file: None
Next up: Continue with 27-01 and 27-02 (wave 1 Rust plans)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-20 -- Completed 27-03-PLAN.md*
