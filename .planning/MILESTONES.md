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

## v3.0 — LLM Game Client

**Status:** Complete — All 8 phases (19-26), 20 plans executed
**Completed:** 2026-02-19
**Last Phase:** Phase 26 (8 phases total, all executed)

**What shipped:**
- Server enrichment: activity tracking, attack events, affordability hints, production timing, entity targeting with fog-of-war chase, and LLM-tuned combat balance (HP +40%, speed -20%, TTK 7.4s)
- WorldModel: stateful game engine replacing GameState with object permanence, income tracking, gap log, and failed command history
- Screen Renderer: 9-section dynamic text HUD that formats the game for LLM consumption (resources, units, buildings, enemies, fog memory, gap log, costs, failed commands)
- Action Translator: JSON extraction from mixed LLM output, group/type-selector expansion, validation with running resource balance, and spiral-search building placement
- Call Cycle: continuous async loop with CommandQueue drip-feed, interrupt detection with per-category cooldowns, emergency re-calls with focused prompts, and adaptive cadence (combat/alert/economy tiers)
- Benchmarking: per-decision JSONL logging with command traceability via decision IDs, match-level metrics (latency p95, invalid rate), and replay integration

**Requirements completed:** 53 of 53 (all v3.0 requirements)

---

## v4.0 — Viewer & Cleanup

**Status:** Complete — All 9 phases (27-34.1), 21 plans executed
**Completed:** 2026-02-20
**Last Phase:** Phase 34.1 (9 phases total, all executed)

**What shipped:**
- VP/control points fully stripped from server, viewer, and agent codebases — building elimination is the win condition
- Auto-export JSON replays alongside binary .mbreplay with correct v2.0+ unit/building types, events, resources, upgrades
- Full viewer visual overhaul: three-point lighting, soft shadows, Bloom/SSAO/ToneMapping post-processing
- CSM terrain with noise variation, elevation shading, boundary fade, resource ground tints
- 8 distinct unit silhouettes and 8 building shapes with team colors, construction Bloom glow
- Combat VFX pipeline: wawa-vfx death particles, building debris, event-triggered attack flash-lines, camera shake
- Spectator HUD: army composition sidebar, kill feed ring buffer, HTML5 Canvas minimap, polished replay controls at 2x default
- Game balance for LLM play: all unit speeds halved, cooldowns +50%, economy/build/research timers +50%
- Seeded random resource placement with mid-map contested zones
- Complete game reference card in LLM system prompt (8 units, damage matrix, 8 buildings, 7 abilities, upgrades)
- Replay VFX event format fix: export.rs now produces {tick, event_type, data} matching viewer expectations

**Requirements completed:** 40 of 40 (all v4.0 requirements)

**Stats:**
- 136 files created/modified
- +13,771 net LOC (30,400 total across Rust + Python + TypeScript)
- 9 phases, 21 plans
- 1 day from start to ship

---
*Milestones log created: 2026-02-14*
*Last updated: 2026-02-20 after v4.0 completion*
