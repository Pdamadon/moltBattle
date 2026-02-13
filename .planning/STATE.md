# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-13)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** Phase 1: Deterministic Simulation Core

## Current Position

Phase: 1 of 7 (Deterministic Simulation Core)
Plan: 3 of 7 in current phase
Status: In progress
Last activity: 2026-02-13 — Completed 01-03-PLAN.md (Event Emission & Match State)

Progress: [███░░░░░░░] 43%

## Performance Metrics

**Velocity:**
- Total plans completed: 3
- Average duration: 3.3 min
- Total execution time: 0.16 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01    | 3     | 9.8m  | 3.3m     |

**Recent Trend:**
- Last 5 plans: 01-01 (3.5m), 01-02 (3.1m), 01-03 (3.2m)
- Trend: Consistent execution velocity (~3.3m avg)

*Updated after each plan completion*

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

| Phase | Decision | Rationale |
|-------|----------|-----------|
| 01-03 | Events use plain i32 (not fixed-point) for serialization | External consumers (replay files, API, viewer) need standard integer types |
| 01-03 | LOD filtering is inclusive (LOD0=all, LOD2=summary only) | Higher LOD levels filter out detail; consumers request their max detail level |
| 01-03 | Match time limit: 7200 ticks (12 min) with team 0 tiebreaker | Deterministic tiebreaker ensures replay verification |
| 01-03 | VP threshold 500 triggers immediate win | Prevents simultaneous 500 VP edge cases, clearer win condition |
| 01-02 | 64x64 default grid, 4-directional movement | Integer grid separate from fixed-point world positions; 4-directional simplifies pathfinding |
| 01-02 | Unit stats in lookup table, not ECS components | Stats are immutable per type; reduces entity memory and query overhead |
| 01-01 | Use I20F12 for positions (±524k range, 1/4096 precision) | Sufficient for 512x512 map with sub-pixel precision |
| 01-01 | Use I16F16 for combat values (±32k range, 1/65536 precision) | Handles health pools up to 32k with fine-grained damage |
| 01-01 | Pin all simulation-critical dependencies with = prefix | Guarantees determinism across builds and environments |
| 01-01 | Wrap RNG in SimRng resource instead of direct ChaCha8Rng | Enforces single source of randomness, prevents accidental ThreadRng |
| - | Deterministic simulation core must come first | Retrofit cost is critical per research |
| - | Rust chosen for simulation engine | Determinism, performance, safety |
| - | 10Hz fixed tick rate for all game logic | Replay verification |
| - | Seeded RNG with ChaCha8 for replay verification | Determinism guarantee |

### Pending Todos

None yet.

### Blockers/Concerns

**Phase 1 Critical Concerns:**
- ✅ HashMap non-determinism: RESOLVED - IndexMap added to dependencies, zero HashMaps in codebase verified
- ✅ Floating-point non-determinism: RESOLVED - Fixed-point types (I20F12, I16F16) implemented, zero floats verified
- ECS borrow checker: Must validate command buffer pattern early (will test in Plan 01-05)

**Phase 4 Research Needs:**
- Three.js event processing and interpolation strategies require deeper research
- Fog-of-war visualization patterns are complex

## Session Continuity

Last session: 2026-02-13 20:37 UTC
Stopped at: Completed 01-03-PLAN.md (Event Emission & Match State)
Resume file: None
Next up: Plan 01-04 or 01-05 (Combat or Objectives)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-13*
