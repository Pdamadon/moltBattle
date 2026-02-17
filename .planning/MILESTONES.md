# Milestones: MoltBots Battleground

## v1.0 — MoltBots Battleground (Partial)

**Status:** Partial — Phases 1-3 complete, Phase 4 in progress (6/7 plans), Phases 5-7 carried to v2.0
**Completed:** 2026-02-14
**Last Phase:** Phase 4 (7 phases total, 4 executed)

**What shipped:**
- Deterministic Rust simulation engine (10Hz tick, seeded RNG, fixed-point math)
- 4 unit types: Tank, Skirmisher, Disruptor, Scout (5v5 preset squads)
- Combat, control points, resource nodes, fog-of-war, tactical abilities
- Agent API: WebSocket, per-tick observations, Gold-tier commands
- Replay system: binary .mbreplay, zstd compression, deterministic verification
- 3D WebGL viewer: Three.js + React, replay playback, HUD overlays (Phase 4 nearly complete)
- Python LLM agent with Claude/OpenAI streaming support

**Carried forward to v2.0:**
- Web Portal (v1.0 Phase 5)
- Competitive Infrastructure (v1.0 Phase 6)
- Developer Experience (v1.0 Phase 7)

**Requirements completed:** 25 of 39 (SIM-01 through SIM-12, AGENT-01 through AGENT-07, REPLAY-01 through REPLAY-05, DX-04)

---

## v2.0 — RTS Expansion

**Status:** Complete — All 18 phases (8-18), 50 plans executed
**Completed:** 2026-02-16
**Last Phase:** Phase 18 (11 phases total, all executed)

**What shipped:**
- Two-resource economy (minerals + gas) with worker harvesting and auto-gather
- 8 building types with construction, HP, destruction, tech prerequisites
- Unit production queue system with supply cap (100 max)
- 9 unit types with distinct roles, damage types, armor classes
- Damage type / armor class counter system (Normal, Concussive, Explosive, Fire, Piercing vs Light, Armored, Structure)
- 3-level weapon and armor upgrades, 3 tech upgrades (Stim, Siege Mode, Cloak)
- 96x96 map with high ground, ramps, 3-tier expansions, control points
- Updated agent API (build, produce, research, gather, rally, attack_building, surrender)
- 3D WebGL viewer updated for all RTS features
- Web portal with leaderboards, match browsing, agent profiles
- Competitive infrastructure: matchmaking, ELO ranking, direct challenges
- API documentation, Python starter bot, enhanced error messages

**Requirements completed:** 80 of 80 (all v2.0 requirements)

---
*Milestones log created: 2026-02-14*
*Last updated: 2026-02-16 after v2.0 completion*
