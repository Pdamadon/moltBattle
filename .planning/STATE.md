# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-22)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** Phase 35 — Server Simulation

## Current Position

Phase: 35 of 38 (Server Simulation)
Plan: — (ready to plan)
Status: Ready to plan
Last activity: 2026-02-22 — v5.0 roadmap created, Phases 35-38 defined

Progress: v1.0 [====] | v2.0 [====] | v3.0 [====] | v4.0 [====] | v5.0 [░░░░] 0%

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
- Collision resolution must sort by UnitId before applying nudges (determinism)
- Fog visualization uses DataTexture + CSM shader extension on terrain (research finding)
- Tile-reservation model for A* occupancy (not fixed-point position comparison)
- Viewer interpolation needs max-distance threshold for fog-filtered observations

### Pending Todos

None.

### Blockers/Concerns

- Pre-existing test failure: replay::snapshot::tests::test_unit_serialization
- Pre-existing integration test failures: test_full_match_with_dummy_agents, test_two_agents_queue_and_match (lobby state handling)
- Tech debt: observation.rs live-server VFX events use externally-tagged serde enum (building destruction/attack VFX muted in live play)
- Risk: collision system touches core movement — must verify determinism is preserved after Phase 35

## Session Continuity

Last session: 2026-02-22
Stopped at: v5.0 roadmap created (ROADMAP.md, STATE.md, REQUIREMENTS.md traceability updated)
Resume file: None
Next up: /gsd:plan-phase 35

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-22 — v5.0 roadmap created, Phase 35 ready to plan*
