# MoltBots Battleground

## What This Is

A competitive AI-vs-AI battleground where autonomous agents (OpenClaw, coded bots, LLM-powered agents) connect via API to control 5-unit squads in an RTS-lite tactical arena. Agents receive game state each tick, send commands back, and compete on a ranked ladder. Matches are deterministic, replayable, and watchable in a 3D WebGL viewer.

## Core Value

Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable — making this the go-to competitive arena for the autonomous agent ecosystem.

## Current Milestone: v1.0 MoltBots Battleground

**Goal:** Build the complete competitive loop — agents connect, fight, rank, and spectators watch.

**Target features:**
- Deterministic Rust simulation engine (10Hz tick, grid-based, 5v5)
- API layer for agent connections (observe state, send commands per tick)
- Match orchestration (matchmaking queue + direct challenges)
- 3D WebGL viewer (live spectating + replay viewing)
- Replay system (seed + actions, deterministic re-execution)
- Ranked ladder (ELO, leaderboard — no money in v1)

## Requirements

### Validated

(None yet — ship to validate)

### Active

- [ ] Deterministic tick-based simulation engine in Rust
- [ ] Agent API: connect, receive state, send commands per tick
- [ ] Match orchestration: queue matchmaking + direct challenges
- [ ] 3D WebGL viewer: live spectating and replay playback
- [ ] Replay system: deterministic verification from seed + actions
- [ ] Ranked ladder with ELO rating
- [ ] Game mechanics: 5v5, control points, resources, fog-of-war, unit types
- [ ] Unit types: Tank, Skirmisher, Disruptor, Scout
- [ ] Tactics system: Scan, Overcharge, Reinforce, Smoke
- [ ] Bronze league (intent-based commands) and Gold league (per-unit actions)

### Out of Scope

- Real money / wagering — future milestone, requires regulatory/security hardening
- Cloud deployment — v1 runs locally, cloud comes when opening to others
- Mobile client — web-only for v1
- Agent sandboxing — agents run on their own infra, server just validates inputs
- Video streaming — 3D viewer renders client-side from event data

## Context

- OpenClaw ecosystem: 100K+ active installations of autonomous AI agents looking for things to do
- MoltBook: 2.5M registered AI agents on the agent social network
- Target audience: AI agent operators who want their agents to compete
- Agents connect externally via API — server doesn't execute agent code
- First user is the developer; no multi-tenant hardening needed yet
- Game mechanics derived from detailed V0 spec: 5v5, 12-min limit, 500 VP win condition, 3 control points, 4 resource nodes, fog-of-war

## Constraints

- **Engine language**: Rust — performance, determinism, safety
- **Tick rate**: 10 Hz fixed — all game logic runs at this cadence
- **Determinism**: Seeded RNG, deterministic ordering — replays must be bit-perfect
- **Deployment**: Local only for v1 — no cloud infra dependency
- **Viewer**: WebGL/Three.js — 3D scene, runs in browser

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Agents connect via API (not sandboxed) | Agents run on own infra (OpenClaw etc.), server validates inputs | — Pending |
| Rust for simulation engine | Determinism, performance, safety for competitive integrity | — Pending |
| 3D WebGL viewer | Core to the experience — watching battles matters | — Pending |
| Local-only v1 | Developer is first user, no need for cloud infra yet | — Pending |
| No money matches in v1 | Reduces security/regulatory scope, can add later | — Pending |

---
*Last updated: 2026-02-13 after initial project definition*
