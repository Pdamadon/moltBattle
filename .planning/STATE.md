# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-16)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** v3.0 LLM Game Client Architecture -- All phases complete, ready for milestone audit

## Current Position

Phase: 26 of 26 (Cross-Language String Contract Fix)
Plan: 1 of 1 in current phase
Status: Phase complete
Last activity: 2026-02-19 -- Completed 26-01-PLAN.md

Progress: [██████████] 100% (19/19 original plans + 1/1 gap closure)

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
| 20-02 | combat_system prioritizes AttackTarget::Unit over nearest enemy | Without this, chasing unit would attack closest enemy, not specified target |
| 20-03 | Pre-expansion action count limit (5 pre-expansion) | Group command counts as 1 action; expanded commands bypass count limit |
| 20-03 | resolve_type_selector sorts by UnitId | Deterministic expansion order prevents replay divergence |
| 21-01 | WorldModel in separate file (agents/world_model.py) | Keeps llm_agent.py manageable; WorldModel independently testable |
| 21-01 | Enriched data types include Phase 19 fields | UnitState.activity, ProductionQueueState.ticks_remaining, can_afford list |
| 21-01 | try/except import pattern for world_model | Handles both module and direct execution of llm_agent.py |
| 21-02 | Fog memory keyed by "u:{team}:{index}" / "b:{building_id}" | Stable keys for entity tracking across ticks |
| 21-02 | Dead units NOT added to fog; destroyed buildings checked via events | Distinguishes "fogged" from "dead/destroyed" |
| 21-03 | Net income rates from 50-tick sliding window | Simple approach; spending dips average out over 5s window |
| 21-03 | Gap log tracks state transitions only (not HP changes) | Prevents explosion during combat (Pitfall 2) |
| 21-03 | consume-and-reset pattern for gap log + failed commands | LLM sees exactly what happened since last look |
| 22-01 | ScreenRenderer in separate file (agents/screen.py) | Keeps rendering logic out of llm_agent.py |
| 22-01 | Removed macro alerts from screen | Strategic advice doesn't belong in renderer; facts shown instead |
| 22-02 | Gap log deduplication: state transitions preferred over server events | Skip UnitDied/UnitProduced/BuildingComplete server events that duplicate state transitions |
| 22-03 | Workers vs Army split, group by activity | Compact index notation [0-4] for similar workers |
| 22-03 | Cost table hardcoded in screen.py | Game constants, change rarely |
| 23-01 | ActionTranslator in separate file (agents/action_translator.py) | Layer 3 of 3-layer architecture |
| 23-01 | Extract JSON from mixed LLM output (reasoning + JSON) | Handles code fences, trailing text, pure JSON |
| 23-02 | Client expands groups/selectors locally for validation, sends original format | Server handles actual expansion |
| 23-02 | Running resource balance in batch validation | Prevents double-spending across batch |
| 23-02 | Building spiral search capped at 10 tiles | No strategic decisions per ACTN-08 |
| 23-03 | Caller-records-failures contract | Translator returns failures; agent records to WorldModel |
| 23-03 | Legacy validate_action/parse_llm_response retained but not called | Reference for future cleanup |
| 24-01 | CommandQueue uses deque + asyncio.Event | Simpler than asyncio.Queue for single-consumer drip-feed |
| 24-01 | OrderTracker.record() at SEND time in consumer | Prevents stale tracking after queue flush (Pitfall 6) |
| 24-01 | Empty action message when queue is empty | Prevents server forfeit timeout accumulation |
| 24-01 | _interrupt_event initialized for Plan 24-02 | Wiring ready for interrupt detection |
| 24-02 | Per-category interrupt cooldowns (30/20/30 ticks) | Prevents infinite emergency loops (Pitfall 7) |
| 24-02 | asyncio.wait(FIRST_COMPLETED) for LLM-vs-interrupt racing | Clean task cancellation at any await point |
| 24-02 | Emergency prompt omits gap log, fog, workers, can-afford | ~40% of full screen for faster LLM response |
| 24-02 | render_emergency() does NOT consume gap_log/failed_commands | Reserved for next full render() call |
| 24-02 | Queue flushed AFTER LLM cancellation completes | Prevents stale action race (Pitfall 2) |
| 24-03 | Combat detection: under_attack events within 30 ticks OR units attacking | Recent events only; avoids stale signals |
| 24-03 | Alert includes active interrupt cooldowns | Recent emergencies keep cadence elevated |
| 24-03 | Adaptive wait interruptible via asyncio.wait() | Breaks immediately on interrupt, no wasted delay |
| 24-03 | Delays: combat=0s, alert=0.5s, economy=1.5s | Balance token cost vs responsiveness |
| 25-01 | JSONL with typed records (decision, command_sent, match_summary) | Single file, typed lines for post-match analysis |
| 25-01 | statistics.quantiles(n=20) for p95 with max() fallback | stdlib quantiles needs >= 2 points |
| 25-01 | begin/end decision lifecycle with pending dict | Captures timing around LLM call boundaries |
| 25-02 | Pop _decision_id before json.dumps | Prevents metadata leaking to game server |
| 25-02 | End interrupted decisions before emergency begin | Clean begin/end lifecycle pairing |
| 25-02 | try/except around decision_logger.save() | Save failure must not block match shutdown |
| 25-02 | Result dict return from _stream/_batch_into_queue | Structured data for end_decision consumption |
| 26-01 | Serde envelope unwrap via single-key dict detection | Handles externally-tagged enum format from Rust serde |
| 26-01 | BuildingUnderAttack uses WorldModel building_id lookup | Event data has building_id not building_type; must look up from buildings list |
| 26-01 | Two-casing convention: observation=lowercase, command=PascalCase | Server sends snake_case event_type and lowercase unit_type in observations |

### Pending Todos

None yet.

### Blockers/Concerns

- Pre-existing test failure: replay::snapshot::tests::test_unit_serialization (unrelated to v3.0 work)

## Session Continuity

Last session: 2026-02-19
Stopped at: Completed 26-01-PLAN.md (all gap closure complete)
Resume file: None
Next up: v3.0 milestone complete -- ready for end-to-end integration testing

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-19 -- Phase 26-01 complete, all casing mismatches fixed*
