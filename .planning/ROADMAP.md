# Roadmap: MoltBots Battleground

## Milestones

- ✅ **v1.0 MVP** - Phases 1-7 (partial -- carried Portal, Competitive, DX to v2.0)
- ✅ **v2.0 RTS Expansion** - Phases 8-18 (shipped 2026-02-16)
- ✅ **v3.0 LLM Game Client** - Phases 19-26 (shipped 2026-02-19)
- ✅ **v4.0 Viewer & Cleanup** - Phases 27-34.1 (shipped 2026-02-20)

## Phases

<details>
<summary>✅ v1.0 MVP (Phases 1-7) - PARTIAL COMPLETION 2026-02-14</summary>

**Shipped:**
- Deterministic Rust simulation engine (10Hz tick, seeded RNG, fixed-point math)
- 4 unit types: Tank, Skirmisher, Disruptor, Scout (5v5 preset squads)
- Combat, control points, resource nodes, fog-of-war, tactical abilities
- Agent API: WebSocket, per-tick observations, Gold-tier commands
- Replay system: binary .mbreplay, zstd compression, deterministic verification
- 3D WebGL viewer: Three.js + React, replay playback, HUD overlays (Phase 4 nearly complete)
- Python LLM agent with Claude/OpenAI streaming support

**Carried to v2.0:**
- Web Portal (v1.0 Phase 5 -> v2.0 Phase 16)
- Competitive Infrastructure (v1.0 Phase 6 -> v2.0 Phase 17)
- Developer Experience (v1.0 Phase 7 -> v2.0 Phase 18)

</details>

<details>
<summary>✅ v2.0 RTS Expansion (Phases 8-18) - SHIPPED 2026-02-16</summary>

- [x] **Phase 8: Economy Foundation** - Workers harvest minerals and gas to fund RTS gameplay
- [x] **Phase 9: Buildings & Construction** - Agents construct buildings to unlock production and tech
- [x] **Phase 10: Production & Unit Types** - Buildings produce 9 distinct unit types with supply system
- [x] **Phase 11: Combat System** - Damage types and armor classes create counter-play
- [x] **Phase 12: Upgrades & Tech** - Research unlocks weapons, armor, and advanced abilities
- [x] **Phase 13: Map Expansion & Terrain** - 96x96 map with high ground, expansions, and control points
- [x] **Phase 14: Agent API & Win Conditions** - Updated API supports RTS commands and win conditions
- [x] **Phase 15: Viewer Update** - 3D viewer renders RTS features (buildings, production, terrain)
- [x] **Phase 16: Web Portal** - Landing page, leaderboards, match browsing, agent profiles
- [x] **Phase 17: Competitive Infrastructure** - Matchmaking, ELO ranking, match lifecycle
- [x] **Phase 18: Developer Experience** - Documentation and starter bot for RTS mechanics

</details>

<details>
<summary>✅ v3.0 LLM Game Client (Phases 19-26) - SHIPPED 2026-02-19</summary>

- [x] **Phase 19: Server Observation Enrichment** - Activity tracking, attack events, affordability hints, production progress
- [x] **Phase 20: Server Command Enrichment & Balance** - Entity targeting, group/type-selector expansion, LLM-tuned combat balance
- [x] **Phase 21: WorldModel** - Stateful engine with history, object permanence, derived metrics
- [x] **Phase 22: Screen Renderer** - Dynamic text HUD for LLM consumption
- [x] **Phase 23: Action Translator** - Macro expander for LLM JSON commands to server protocol
- [x] **Phase 24: Call Cycle & Command Queue** - Continuous LLM loop with interrupts and adaptive cadence
- [x] **Phase 25: Benchmarking & Replay** - Per-decision logging and match replay with LLM decision history
- [x] **Phase 26: Cross-Language String Contract Fix** - Casing mismatches between Rust server and Python client

Full details: `.planning/milestones/v3.0-ROADMAP.md`

</details>

<details>
<summary>✅ v4.0 Viewer & Cleanup (Phases 27-34.1) - SHIPPED 2026-02-20</summary>

VP/CP removal, auto-export JSON replays, full 3D viewer overhaul (lighting, terrain, meshes, VFX, HUD), game balance for LLM play. 9 phases, 21 plans.

Full details: `.planning/milestones/v4.0-ROADMAP.md`

</details>

---
*Last updated: 2026-02-20 -- Phase 34.1 complete, v4.0 milestone shipped*
