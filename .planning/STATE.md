# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-20)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** v4.0 -- Viewer & Cleanup

## Current Position

Phase: 29 - Viewer Cleanup & Win Condition (IN PROGRESS)
Plan: 1/2 executed
Status: Plan 29-01 complete, Plan 29-02 ready (wave 2)
Last activity: 2026-02-20 -- Completed 29-01-PLAN.md (viewer VP/CP cleanup + building_counts)

Progress: v1.0 [====] | v2.0 [====] | v3.0 [====] | v4.0 [===.....] 3/8 phases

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
- Time limit = Draw with no winner (no tiebreaker), 40 minutes default
- MatchEnded.reason changed from u8 to String (clean break)
- winner field is Option<u8> in MatchEnd protocol (None = draw)
- DB winner_team stores 255 for draws
- Replay snapshot win_reason renumbered: Forfeit=0, Elimination=1, Surrender=2, Draw=3
- Replay format version bumped to 2 (exact match required, rejects v1 replays)
- Binary snapshots now include team_resources, team_upgrades, buildings, events
- JSON export uses canonical PascalCase type names (unit_type_name, building_type_name functions)
- Income rates derived at export time by diffing consecutive snapshots
- recorder.finish() returns (Option<PathBuf>, ReplayFile) tuple for in-memory export
- Auto-export JSON to exports/ subdirectory alongside .mbreplay files (fire-and-forget)
- Viewer ObserveMessage now uses building_counts (control_points/vp removed from protocol type)
- Scoreboard shows buildingCounts instead of VP (Plan 02 will fully rework scoreboard)
- Team 1 upgrades prefixed with T2_ in merged upgrades array for replay

### Pending Todos

None.

### Blockers/Concerns

- Pre-existing test failure: replay::snapshot::tests::test_unit_serialization (unrelated to v3.0/v4.0 work)
- Pre-existing integration test failures: test_full_match_with_dummy_agents, test_two_agents_queue_and_match (lobby state handling)

## Session Continuity

Last session: 2026-02-20
Stopped at: Completed 29-01-PLAN.md
Resume file: None
Next up: Execute 29-02-PLAN.md (scoreboard rework)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-20 -- Completed 29-01 (viewer VP/CP cleanup + building_counts)*
