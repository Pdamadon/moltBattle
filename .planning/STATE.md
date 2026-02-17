# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-16)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** v3.0 LLM Game Client Architecture -- Phase 20 in progress

## Current Position

Phase: 20 of 25 (Server Command Enrichment & Balance)
Plan: 2 of 3 in current phase
Status: In progress
Last activity: 2026-02-17 -- Completed 20-02-PLAN.md

Progress: [███░░░░░░░] ~29% (4/14 v3.0 plans estimated)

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
- Total plans completed: 4
- Average duration: 5.6 min
- Total execution time: 0.37 hours

## Accumulated Context

### Decisions

Key architectural decisions from v3.0 design:

| Phase | Decision | Rationale |
|-------|----------|-----------|
| v3.0 design | Agent = game client | Client presents game (like StarCraft GUI), LLM plays |
| v3.0 design | Every action = LLM decision | Clean benchmarking, no coded automation |
| v3.0 design | Command queuing | LLM submits batched plans, client drip-feeds to server |
| v3.0 design | Interrupt & re-orient | Cancel stale LLM calls on emergencies |
| v3.0 design | Entity targeting + last-known-pos | Chase in vision, move to last known when lost, idle |
| v3.0 design | Server balance for LLM | High TTK, moderate speed, generous timeouts |
| 19-01 | Activity derived from ECS components | Avoids new component; activity is view-layer concept |
| 19-01 | can_afford includes all purchasable items | Comprehensive list for informed LLM build decisions |
| 19-01 | Pre-collect worker activities as strings | HarvestState lacks Clone; pre-derive avoids modifying shared component |
| 19-02 | Deferred attack alert collection pattern | Follows existing deferred_splash/deferred_slows; single-pass debounce after combat loop |
| 19-02 | BuildingUnderAttack emission deferred to Phase 20 | No building damage code path exists in current combat system |
| 19-02 | Wire all unhandled LOD1 events into observation | 6 events were falling through to _ => false and never appearing in observations |
| 20-01 | HP +40%, speed -20%, building HP +50% for LLM TTK | 1v1 Marine TTK now 7.4s (was 5.6s); LLMs need 5-10s reaction windows |
| 20-02 | Separate building_combat.rs from combat.rs | combat.rs >500 lines; separation improves maintainability |
| 20-02 | Entity::to_bits() for deterministic sort keys | Entity::index() returns EntityIndex not u32; to_bits() is stable u64 |
| 20-02 | BuildingUnderAttack 20-tick debounce via LastAttackAlert | Same pattern as UnitUnderAttack from Phase 19-02 |

### Pending Todos

None yet.

### Blockers/Concerns

- LLM API latency (1-5s) vs 200ms action timeout -- command queuing addresses this
- Token cost of frequent LLM calls during combat -- adaptive cadence mitigates
- Streaming action parser already exists but needs integration with new architecture
- Pre-existing test failure: replay::snapshot::tests::test_unit_serialization (unrelated to v3.0 work)

## Session Continuity

Last session: 2026-02-17
Stopped at: Completed 20-02-PLAN.md
Resume file: None
Next up: 20-03-PLAN.md (Group/type-selector command expansion)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-17 -- Completed 20-02-PLAN.md*
