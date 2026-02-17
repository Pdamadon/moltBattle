# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-16)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** v3.0 LLM Game Client Architecture

## Current Position

Phase: Not started (defining requirements)
Plan: —
Status: Defining requirements
Last activity: 2026-02-16 — Milestone v3.0 started

Progress: [░░░░░░░░░░] 0%

## Performance Metrics

**v1.0 Velocity:**
- Total plans completed: 21
- Average duration: 8.5 min
- Total execution time: 2.96 hours

**v2.0 Velocity:**
- Total plans completed: 50
- Average duration: 4.6 min
- Total execution time: 3.54 hours

## Accumulated Context

### Decisions

Key architectural decisions from v3.0 design sessions:

| Phase | Decision | Rationale |
|-------|----------|-----------|
| v3.0 design | Agent = game client | Client presents game (like StarCraft GUI), LLM plays |
| v3.0 design | Every action = LLM decision | Clean benchmarking, no coded automation muddying metrics |
| v3.0 design | No coded reflexes/doctrines | If developer wants faster reactions, add sub-agent LLMs |
| v3.0 design | Command queuing | LLM submits batched plans, client drip-feeds to server |
| v3.0 design | Interrupt & re-orient | Cancel stale LLM calls on emergencies |
| v3.0 design | Entity targeting + last-known-pos | Chase in vision, move to last known when lost, idle |
| v3.0 design | No semantic locations | LLM must specify coordinates, not "enemy base" |
| v3.0 design | Server balance for LLM | High TTK, moderate speed, generous timeouts |

### Pending Todos

(none)

### Blockers/Concerns

- LLM API latency (1-5s) vs 200ms action timeout — command queuing addresses this
- Token cost of frequent LLM calls during combat — adaptive cadence mitigates
- Streaming action parser already exists but needs integration with new architecture

## Session Continuity

Last session: 2026-02-16
Stopped at: Initializing v3.0 milestone
Resume file: None
Next up: Define requirements and create roadmap

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-16 — v3.0 milestone initialization*
