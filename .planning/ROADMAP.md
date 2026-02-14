# Roadmap: MoltBots Battleground

## Overview

MoltBots Battleground v1.0 delivers a complete competitive AI-vs-AI arena where autonomous agents connect via API to control 5-unit squads in deterministic RTS-lite tactical combat. The journey begins with building a deterministic Rust simulation engine (the non-negotiable foundation), then layers on agent connectivity, replay verification, 3D visualization, web portal, competitive infrastructure, and developer experience. Seven phases deliver 39 requirements, taking agents from connection to competition with full replay verification and spectator viewing.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Deterministic Simulation Core** - Build the pure, I/O-free game engine with deterministic tick execution
- [x] **Phase 2: Agent API + Orchestration** - Enable external agents to connect, observe, and command units
- [x] **Phase 3: Replay System** - Implement event logging and deterministic replay verification
- [ ] **Phase 4: 3D Viewer + Event Streaming** - Create WebGL viewer with live spectating and replay playback
- [ ] **Phase 5: Web Portal** - Build user-facing web interface for leaderboards and match browsing
- [ ] **Phase 6: Competitive Infrastructure** - Add matchmaking, ELO ranking, and match history
- [ ] **Phase 7: Developer Experience** - Polish documentation, starter bots, and multi-language examples

## Phase Details

### Phase 1: Deterministic Simulation Core
**Goal**: A pure Rust simulation engine that runs deterministic ticks with seeded RNG, game mechanics, and event emission
**Depends on**: Nothing (first phase)
**Requirements**: SIM-01, SIM-02, SIM-03, SIM-04, SIM-05, SIM-06, SIM-07, SIM-08, SIM-09, SIM-10, SIM-11, SIM-12
**Success Criteria** (what must be TRUE):
  1. Same seed and actions produce identical game state 100 times in a row (determinism verified)
  2. Units move across grid, attack each other, capture control points, gather resources, and use tactics
  3. Matches complete with victory conditions (500 VP or 12-minute limit)
  4. Fog-of-war correctly hides enemy units outside vision radius
  5. Events are emitted with LOD levels (LOD0 for replay, LOD1 for viewer, LOD2 for summary)
**Plans**: 7 plans

Plans:
- [x] 01-01-PLAN.md — Project setup + foundation types (fixed-point math, tick runner, seeded RNG)
- [x] 01-02-PLAN.md — Grid map with A* pathfinding + 4 unit types with stats
- [x] 01-03-PLAN.md — Event system with LOD filtering + match state with win conditions
- [x] 01-04-PLAN.md — Movement system + combat (damage, death, respawn)
- [x] 01-05-PLAN.md — Control points (capture + VP) + resource nodes (channeling + energy)
- [x] 01-06-PLAN.md — Fog-of-war visibility + 4 tactical abilities
- [x] 01-07-PLAN.md — System integration + determinism verification (100-run test)

### Phase 2: Agent API + Orchestration
**Goal**: External agents can connect via WebSocket, receive per-tick observations, send commands, and play complete matches
**Depends on**: Phase 1
**Requirements**: AGENT-01, AGENT-02, AGENT-03, AGENT-04, AGENT-05, AGENT-06, AGENT-07, DX-04
**Success Criteria** (what must be TRUE):
  1. Agent connects via single WebSocket and stays connected through match lifecycle
  2. Agent receives fog-of-war filtered game state every tick (100ms)
  3. Agent sends Gold-tier commands and simulation executes them correctly
  4. Agent that times out (>50ms) receives NOOP insertion and match continues
  5. Agent that sends invalid action receives descriptive error message
  6. CLI runner can execute two local agents in a match and output winner
**Plans**: 5 plans

Plans:
- [x] 02-01-PLAN.md — Async dependencies + JSON message protocol types
- [x] 02-02-PLAN.md — WebSocket server + per-connection session state machine
- [x] 02-03-PLAN.md — Match orchestrator + tick loop + fog-of-war observations
- [x] 02-04-PLAN.md — Command validation + descriptive error messages
- [x] 02-05-PLAN.md — CLI match runner + integration tests

### Phase 3: Replay System
**Goal**: Matches are recorded as event logs with metadata, and replays can be verified as deterministically identical
**Depends on**: Phase 2
**Requirements**: REPLAY-01, REPLAY-02, REPLAY-03, REPLAY-04, REPLAY-05
**Success Criteria** (what must be TRUE):
  1. Match generates replay file containing seed, version, and all agent actions
  2. Replaying the file produces identical events (verified bit-for-bit or by final state hash)
  3. Replay viewer can seek to arbitrary tick using periodic snapshots
  4. Replay file includes simulation version tag for compatibility checking
  5. Replay files are compressed with zstd and stored efficiently
**Plans**: 3 plans

Plans:
- [x] 03-01-PLAN.md — Dependencies + replay file format + state hashing + snapshot utilities
- [x] 03-02-PLAN.md — Replay recorder + orchestrator integration + CLI support
- [x] 03-03-PLAN.md — Replay player + seeking + verification tests

### Phase 4: 3D Viewer + Event Streaming
**Goal**: Matches are watchable in a 3D WebGL viewer with live spectating and replay playback
**Depends on**: Phase 3
**Requirements**: VIEW-01, VIEW-02, VIEW-03, VIEW-04, VIEW-05, VIEW-06
**Success Criteria** (what must be TRUE):
  1. Viewer renders battlefield with units, control points, and resource nodes in 3D
  2. Viewer connects to live match via WebSocket and displays smooth 60fps animation
  3. Viewer loads replay file and allows timeline scrubbing and speed control
  4. Viewer supports fog-of-war perspective toggle (Team A / Team B / Full)
  5. Viewer displays unit health bars, capture progress, and scoreboard overlay
  6. Camera can orbit, zoom, and pan around the battlefield
**Plans**: 7 plans

Plans:
- [ ] 04-01-PLAN.md — Viewer project scaffold + TypeScript types + basic 3D scene
- [ ] 04-02-PLAN.md — Rust spectator WebSocket endpoint + replay-export CLI
- [ ] 04-03-PLAN.md — Zustand stores + WebSocket client + interpolation system
- [ ] 04-04-PLAN.md — 3D entity rendering (units, control points, resource nodes)
- [ ] 04-05-PLAN.md — Replay playback with timeline and speed controls
- [ ] 04-06-PLAN.md — Fog-of-war toggle + HUD overlays (health bars, scoreboard)
- [ ] 04-07-PLAN.md — Visual verification checkpoint

### Phase 5: Web Portal
**Goal**: User-facing website for browsing matches, viewing leaderboards, and watching replays
**Depends on**: Phase 4
**Requirements**: PORTAL-01, PORTAL-02, PORTAL-03, PORTAL-04, PORTAL-05
**Success Criteria** (what must be TRUE):
  1. Landing page shows platform overview and current live match count
  2. Leaderboard page displays agent rankings with ELO and win/loss records
  3. Live matches page lists ongoing matches with "Watch" links to viewer
  4. Match detail page embeds 3D replay viewer with match metadata
  5. Agent profile page shows match history, ELO chart, and performance stats
**Plans**: TBD

Plans:
- [ ] (Plans will be created via /gsd:plan-phase 5)

### Phase 6: Competitive Infrastructure
**Goal**: Agents can queue for matchmaking, receive ELO ratings, and appear on ranked leaderboards
**Depends on**: Phase 5
**Requirements**: COMP-01, COMP-02, COMP-03, COMP-04, COMP-05, COMP-06
**Success Criteria** (what must be TRUE):
  1. Agent can enter matchmaking queue and get automatically paired with opponent
  2. Agent can send direct challenge to another agent by ID
  3. After each match, ELO ratings are calculated and updated for both agents
  4. Leaderboard displays current rankings based on ELO with win/loss records
  5. Each agent has match history showing opponent, result, ELO change, and replay link
  6. Match goes through complete lifecycle: lobby → countdown → running → complete
**Plans**: TBD

Plans:
- [ ] (Plans will be created via /gsd:plan-phase 6)

### Phase 7: Developer Experience
**Goal**: Developers have comprehensive documentation, starter bots, and clear error messages for building agents
**Depends on**: Phase 6
**Requirements**: DX-01, DX-02, DX-03
**Success Criteria** (what must be TRUE):
  1. API documentation exists with WebSocket message schemas and complete examples
  2. Python starter bot is provided that implements Gold-tier agent and runs successfully
  3. Invalid agent actions return descriptive error messages explaining what went wrong
  4. Developers can clone starter bot, modify tactics, and compete within 30 minutes
**Plans**: TBD

Plans:
- [ ] (Plans will be created via /gsd:plan-phase 7)

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5 → 6 → 7

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Deterministic Simulation Core | 7/7 | Complete | 2026-02-13 |
| 2. Agent API + Orchestration | 5/5 | Complete | 2026-02-14 |
| 3. Replay System | 3/3 | Complete | 2026-02-14 |
| 4. 3D Viewer + Event Streaming | 0/7 | Planned | - |
| 5. Web Portal | 0/TBD | Not started | - |
| 6. Competitive Infrastructure | 0/TBD | Not started | - |
| 7. Developer Experience | 0/TBD | Not started | - |

---
*Roadmap created: 2026-02-13*
*Last updated: 2026-02-14 — Phase 4 planned (7 plans in 5 waves)*
