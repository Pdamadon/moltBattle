# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-22)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** Phase 36 complete -- ready for Phase 37 (Viewer)

## Current Position

Phase: 36 of 38 (Protocol Extensions)
Plan: 01 of 01 (Velocity + Visibility Grid)
Status: Phase complete
Last activity: 2026-02-23 — Completed 36-01-PLAN.md (velocity + visibility grid protocol extension)

Progress: v1.0 [====] | v2.0 [====] | v3.0 [====] | v4.0 [====] | v5.0 [████░░░░] 50%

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

**v4.0 Velocity:**
- Total plans completed: 21
- Timeline: 1 day (2026-02-20)

## Accumulated Context

### Decisions

Full decision log archived in .planning/milestones/v4.0-ROADMAP.md.

Key decisions carrying forward:
- Building elimination is the win condition (40-minute time limit = draw)
- Replay format version 2 (strict exact-match, rejects v1 replays)
- Cross-language string contract: observations = lowercase/snake_case, commands = PascalCase
- Three-layer Python client: WorldModel / ScreenRenderer / ActionTranslator
- Adaptive cadence tiers: combat=0s, alert=0.5s, economy=1.5s

v5.0 decisions to track:
- Collision resolution must sort by UnitId before applying nudges (determinism) -- IMPLEMENTED in 35-01
- Separation radius 0.8 tiles, displacement cap 0.5 tiles/tick, exact-overlap tiebreak by UnitId
- collision_separation_system builds own tile groups (OccupancyGrid reserved for pathfinding/auto-attack)
- Fog visualization uses DataTexture + CSM shader extension on terrain (research finding)
- Tile-reservation model for A* occupancy (not fixed-point position comparison) -- IMPLEMENTED in 35-02
- Viewer interpolation needs max-distance threshold for fog-filtered observations
- Occupancy cost formula: 1 + count * 5 per occupant (empty=1, one unit=6, two=11) -- IMPLEMENTED in 35-02
- worker_ai.rs left on unweighted find_path (workers don't need occupancy avoidance for resource gathering)
- Auto-attack runs every 5 ticks (0.5s at 10Hz), HoldPosition marker for chase behavior branching -- IMPLEMENTED in 35-03
- HoldPosition inserted by auto_attack_system, checked by chase_target_system, removed by agent commands -- IMPLEMENTED in 35-03
- vx/vy = actual movement velocity (0.0 when stationary); facing direction is viewer logic -- IMPLEMENTED in 36-01
- Dead units report vx=0.0, vy=0.0 (stale velocity prevention) -- IMPLEMENTED in 36-01
- Full-view (team=255) returns empty visibility_grid vec -- IMPLEMENTED in 36-01
- Protocol extension pattern: serde(default) on all new fields for backward compat -- ESTABLISHED in 36-01

### Pending Todos

None.

### Blockers/Concerns

- Pre-existing test failure: replay::snapshot::tests::test_unit_serialization
- Pre-existing integration test failures: test_full_match_with_dummy_agents, test_two_agents_queue_and_match (lobby state handling)
- Tech debt: observation.rs live-server VFX events use externally-tagged serde enum (building destruction/attack VFX muted in live play)
- Pre-existing test failure: systems::chase::tests::test_lost_target_emits_event_on_arrival

## Session Continuity

Last session: 2026-02-23
Stopped at: Completed 36-01-PLAN.md (velocity + visibility grid protocol extension) -- Phase 36 complete
Resume file: None
Next up: Phase 37 (Viewer)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-23 — Completed 36-01-PLAN.md (Phase 36 complete)*
