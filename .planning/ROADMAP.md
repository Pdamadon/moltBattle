# Roadmap: MoltBots Battleground

## Milestones

- ✅ **v1.0 MVP** - Phases 1-7 (partial -- carried Portal, Competitive, DX to v2.0)
- ✅ **v2.0 RTS Expansion** - Phases 8-18 (shipped 2026-02-16)
- ✅ **v3.0 LLM Game Client** - Phases 19-26 (shipped 2026-02-19)
- **v4.0 Viewer & Cleanup** - Phases 27-34.1 (gap closure in progress)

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

<details open>
<summary>v4.0 Viewer & Cleanup (Phases 27-34.1) - GAP CLOSURE</summary>

- [x] **Phase 27: Server VP/CP Removal** - Strip VP, control points, and objective systems; building elimination + timeout draw ✓
  Plans: 3/3 complete
  - [x] 27-01-PLAN.md -- Core VP/CP system removal (game_state, tick, setup, events)
  - [x] 27-02-PLAN.md -- Protocol, observation, orchestrator, replay/CLI cleanup
  - [x] 27-03-PLAN.md -- Python legacy method cleanup (validate_action, parse_llm_response)
- [x] **Phase 28: Replay Export Pipeline** - Every match auto-exports viewer-ready JSON with correct unit types ✓
  Plans: 3/3 complete
  - [x] 28-01-PLAN.md -- Enrich snapshot format + fix export unit type mapping
  - [x] 28-02-PLAN.md -- Auto-export hook in orchestrator
  - [x] 28-03-PLAN.md -- Viewer JSON replay loading + URL parameter support
- [x] **Phase 29: Viewer Cleanup & Win Condition** - Dead VP code removed; scoreboard shows building counts ✓
  Plans: 2/2 complete
  - [x] 29-01-PLAN.md -- Protocol types, store cleanup, ControlPoints deletion, replay compat
  - [x] 29-02-PLAN.md -- Scoreboard building counts + HealthBars performance fix
- [x] **Phase 30: Lighting, Terrain & Post-Processing** - Three-point lighting, shadows, Bloom, terrain readability ✓
  Plans: 2/2 complete
  - [x] 30-01-PLAN.md -- Lighting, post-processing pipeline (Bloom, SSAO, ToneMapping), resource glow
  - [x] 30-02-PLAN.md -- CSM terrain with noise variation, edge fade, resource ground tints
- [x] **Phase 31: Distinct Entity Meshes** - 8 unit types and 8 building types with recognizable silhouettes ✓
  Plans: 2/2 complete
  - [x] 31-01-PLAN.md -- Unit geometry factory (8 composed silhouettes) + Units.tsx/HealthBars integration
  - [x] 31-02-PLAN.md -- Building mesh components (8 composed shapes) + Buildings.tsx integration + construction Bloom
- [x] **Phase 32: Combat Visual Feedback** - Death effects, destruction animations, attack trails, screen shake ✓
  Plans: 3/3 complete
  - [x] 32-01-PLAN.md -- Event pipeline: vfxStore, gameStore death detection, ReplayPlayer event passthrough, wawa-vfx install
  - [x] 32-02-PLAN.md -- Death + destruction VFX: wawa-vfx particle bursts for unit death and building debris
  - [x] 32-03-PLAN.md -- Attack lines + screen shake: flash-lines for attacks, CameraShake on destruction
- [x] **Phase 33: HUD Overlays & Spectator Polish** - Army sidebar, kill feed, minimap, replay controls ✓
  Plans: 2/2 complete
  - [x] 33-01-PLAN.md -- Event feed pipeline, army sidebar, kill feed components
  - [x] 33-02-PLAN.md -- Minimap canvas, replay controls polish, default speed 2x
- [x] **Phase 34: Game Balance, Map & Agent Prompt** - Slower simulation, randomized resources, complete game reference card ✓
  Plans: 3/3 complete
  - [x] 34-01-PLAN.md -- Halve unit speeds, increase cooldowns/build times in unit.rs + balance.ron
  - [x] 34-02-PLAN.md -- Randomize resource positions with seeded RNG, add mid-map contested zones
  - [x] 34-03-PLAN.md -- Complete game reference card in agent prompt, fix win condition, remove VP/CP from WorldModel

- [ ] **Phase 34.1: Replay VFX Event Format Fix** - Fix export.rs event serialization so replay VFX (building destruction, attack lines, screen shake) work in viewer
  **Plans:** 1 plan
  - [ ] 34.1-01-PLAN.md -- Convert export.rs event serialization to {tick, event_type, data} format matching live EventSnapshot

Full details: `.planning/milestones/v4.0-ROADMAP.md`

</details>

---
*Last updated: 2026-02-20 -- Phase 34.1 added (replay VFX event format fix) — gap closure*
