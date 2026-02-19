# Roadmap: MoltBots Battleground

## Milestones

- ✅ **v1.0 MVP** - Phases 1-7 (partial -- carried Portal, Competitive, DX to v2.0)
- ✅ **v2.0 RTS Expansion** - Phases 8-18 (shipped 2026-02-16)
- 🚧 **v3.0 LLM Game Client** - Phases 19-26 (gap closure in progress)

## Overview

The LLM Game Client milestone transforms the Python agent from a dumb JSON pipe into a proper game client for AI players. The server gets enriched with activity tracking, entity targeting, and LLM-friendly balance tuning (Phases 19-20). Then the Python client is rebuilt as three layers -- WorldModel for state tracking, Screen Renderer for LLM-readable output, and Action Translator for command expansion (Phases 21-23). Finally, the call cycle orchestrates continuous LLM play with interrupt handling and adaptive cadence (Phase 24), and benchmarking makes every decision traceable (Phase 25).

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

### 🚧 v3.0 LLM Game Client (Gap Closure)

**Milestone Goal:** Rewrite the Python agent as a game client -- the agent presents the game, the LLM plays the game. Every game action originates from an LLM decision.

- [x] **Phase 19: Server Observation Enrichment** - Server provides activity tracking, attack events, affordability hints, and production progress
- [x] **Phase 20: Server Command Enrichment & Balance** - Entity targeting, group/type-selector expansion, and LLM-tuned combat balance
- [x] **Phase 21: WorldModel** - Stateful engine replaces GameState with history, object permanence, and derived metrics
- [x] **Phase 22: Screen Renderer** - Dynamic text HUD renders the game for LLM consumption
- [x] **Phase 23: Action Translator** - Macro expander converts LLM JSON commands to server protocol
- [x] **Phase 24: Call Cycle & Command Queue** - Continuous LLM loop with batched plans, drip-feed, interrupts, and adaptive cadence
- [x] **Phase 25: Benchmarking & Replay** - Per-decision logging and match replay with full LLM decision history
- [ ] **Phase 26: Cross-Language String Contract Fix** - Fix casing mismatches between Rust server and Python client

## Phase Details

### Phase 19: Server Observation Enrichment
**Goal**: The server provides rich, LLM-readable information about unit activities, attacks, affordability, and production progress
**Depends on**: Phase 18 (v2.0 complete -- all RTS gameplay exists)
**Requirements**: SENR-01, SENR-02, SENR-03, SENR-04, SENR-05, SENR-06
**Success Criteria** (what must be TRUE):
  1. Each unit in the Observe message shows what it is currently doing (idle, moving, attacking, harvesting, constructing, dead) and what it is doing it to (under_attack removed from activity values -- SENR-03/04 events provide attack notification instead)
  2. Agent receives debounced UnitUnderAttack events when units take damage (max once per 2s per entity). BuildingUnderAttack event type is defined and wired into observation pipeline, but emission deferred to Phase 20 (no building damage code path exists yet)
  3. Observe message includes a can_afford list showing which units, buildings, and upgrades the team can purchase right now
  4. Production queue items show ticks remaining until completion
**Plans**: 2 plans
Plans:
- [x] 19-01-PLAN.md — Protocol enrichment + observation logic (activity, can_afford, ticks_remaining)
- [x] 19-02-PLAN.md — Under-attack events with debounce (UnitUnderAttack, BuildingUnderAttack)

### Phase 20: Server Command Enrichment & Balance
**Goal**: The server supports entity targeting with fog-of-war awareness, group/type-selector command expansion, and combat balance tuned for LLM reaction times
**Depends on**: Phase 19 (observation enrichment provides the data that targeting and balance features interact with)
**Requirements**: SENR-07, SENR-08, SENR-09, SENR-10, SENR-11, SBAL-01, SBAL-02, SBAL-03
**Success Criteria** (what must be TRUE):
  1. A unit given an attack command with target_id chases and attacks that target as long as it remains in vision
  2. When the target leaves vision, the attacker moves to the target's last-known position and goes idle, and the agent is notified
  3. Server expands group commands (units array) and type selectors (select: "all_marines") into individual unit commands
  4. Units survive long enough for LLM to react -- a 2-second reaction gap is punishing but not fatal (TTK 5-10s, moderate movement speed, high building HP)
**Plans**: 3 plans
Plans:
- [x] 20-01-PLAN.md — Balance tuning: HP +40%, speed -20%, building HP +50% (SBAL-01/02/03)
- [x] 20-02-PLAN.md — Entity targeting: AttackTarget component, chase system, unit-vs-building combat (SENR-07/08/09)
- [x] 20-03-PLAN.md — Group/type-selector command expansion (SENR-10/11)

### Phase 21: WorldModel
**Goal**: The Python agent maintains a complete, history-aware game state that tracks everything the LLM needs to make informed decisions
**Depends on**: Phase 20 (enriched server data feeds the WorldModel)
**Requirements**: WMOD-01, WMOD-02, WMOD-03, WMOD-04, WMOD-05, WMOD-06
**Success Criteria** (what must be TRUE):
  1. WorldModel ingests every Observe message and maintains full local game state (replaces the existing GameState class)
  2. Enemy units and buildings that leave vision are remembered with their last-seen tick, not forgotten
  3. Income rates (minerals/sec, gas/sec) are calculated from resource deltas and available for display
  4. A gap log tracks all changes since the last LLM call -- events, state diffs, new/lost entities, failed commands
**Plans**: 3 plans
Plans:
- [x] 21-01-PLAN.md — Core WorldModel class + enriched data types + replace GameState (WMOD-01, WMOD-05)
- [x] 21-02-PLAN.md — Object permanence + fog-of-war memory (WMOD-02)
- [x] 21-03-PLAN.md — Income rates + gap log + failed commands (WMOD-03, WMOD-04, WMOD-06)

### Phase 22: Screen Renderer
**Goal**: The LLM sees a well-organized text "screen" showing current state, what changed, what it can afford, and what failed -- not raw JSON
**Depends on**: Phase 21 (renders data from the WorldModel)
**Requirements**: SCRN-01, SCRN-02, SCRN-03, SCRN-04, SCRN-05, SCRN-06, SCRN-07, SCRN-08, SCRN-09
**Success Criteria** (what must be TRUE):
  1. Screen shows resources with income rates, units grouped by activity/location, and buildings with production progress and time remaining
  2. Screen shows the gap log -- everything that happened since the LLM last looked (events, combat, completed production)
  3. Screen shows what the LLM can afford, visible enemies with HP and activity, and fog-of-war memory with staleness timestamps
  4. Screen includes tick number, elapsed time, time since last LLM call, and any failed commands from the previous batch
**Plans**: 3 plans
Plans:
- [x] 22-01-PLAN.md — Core ScreenRenderer + header/resources/buildings (SCRN-01, SCRN-07, SCRN-08)
- [x] 22-02-PLAN.md — Gap log + failed commands (SCRN-02, SCRN-09)
- [x] 22-03-PLAN.md — Unit grouping + enemies + fog memory + can afford (SCRN-03, SCRN-04, SCRN-05, SCRN-06)

### Phase 23: Action Translator
**Goal**: The LLM issues JSON commands with reasoning text, and the client expands, validates, and translates them to server protocol without making any game decisions
**Depends on**: Phase 21 (needs WorldModel for validation context -- unit existence, affordability, coordinate bounds)
**Requirements**: ACTN-01, ACTN-02, ACTN-03, ACTN-04, ACTN-05, ACTN-06, ACTN-07, ACTN-08
**Success Criteria** (what must be TRUE):
  1. LLM output with reasoning text followed by a JSON action array is correctly parsed -- reasoning is extracted, JSON is parsed into commands
  2. Group commands (units array) and type selectors (select: "all_marines") are expanded into individual server commands
  3. Commands are validated before sending (units exist, coordinates in bounds, buildings affordable) and invalid commands are reported back to WorldModel
  4. Building placement uses spiral search to find a valid position when the LLM's coordinates are blocked
  5. The Action Translator never makes game decisions -- no target selection, no auto-retry, no semantic location resolution
**Plans**: 3 plans
Plans:
- [x] 23-01-PLAN.md — Core ActionTranslator + JSON extraction + protocol conversion (ACTN-01, ACTN-07, ACTN-08)
- [x] 23-02-PLAN.md — Group/selector expansion + validation + building spiral (ACTN-02, ACTN-03, ACTN-04, ACTN-05)
- [x] 23-03-PLAN.md — Failed action reporting + integration with llm_agent.py (ACTN-06)

### Phase 24: Call Cycle & Command Queue
**Goal**: The LLM operates continuously -- submitting batched action plans, the client drip-feeds them across ticks, and critical events trigger interrupts that cancel stale plans and re-call the LLM
**Depends on**: Phase 22 and Phase 23 (call cycle renders screen and processes actions each iteration)
**Requirements**: CMDQ-01, CMDQ-02, CMDQ-03, CMDQ-04, CMDQ-05, CYCL-01, CYCL-02, CYCL-03, CYCL-04, CYCL-05, CYCL-06, CYCL-07
**Success Criteria** (what must be TRUE):
  1. LLM submits a batch of actions as a plan -- the client holds the queue and drip-feeds actions to the server across ticks with priority ordering
  2. When the queue empties, the LLM is immediately re-called with fresh state (continuous call cycle)
  3. When a critical event occurs (base attacked, key unit died), the current LLM call is cancelled, the queue is flushed, and the LLM is re-called with a smaller emergency prompt
  4. Call frequency adapts to game state -- sparse during quiet economy, frequent during active combat
  5. Streaming responses are parsed incrementally -- actions are queued as they arrive from the LLM
**Plans**: 3 plans
Plans:
- [x] 24-01-PLAN.md — CommandQueue + queue consumer + continuous call cycle (CMDQ-01/02/03/04, CYCL-01, CYCL-07)
- [x] 24-02-PLAN.md — Interrupt detection + LLM cancellation + emergency prompt (CMDQ-05, CYCL-02/03/04/05)
- [x] 24-03-PLAN.md — Adaptive cadence + urgency assessment (CYCL-06)

### Phase 25: Benchmarking & Replay
**Goal**: Every LLM decision is logged and traceable, enabling match comparison across different AI models
**Depends on**: Phase 24 (requires the full call cycle to instrument)
**Requirements**: BNCH-01, BNCH-02, BNCH-03, BNCH-04
**Success Criteria** (what must be TRUE):
  1. Every LLM call is logged with timestamp, reasoning text, actions issued, and a unique decision ID
  2. Match-level metrics are tracked: total commands issued, response latency distribution, invalid action rate
  3. Every server command traces back to a specific LLM decision via decision ID
  4. Match replay includes full LLM decision history alongside the game replay (enabling side-by-side model comparison)
**Plans**: 2 plans
Plans:
- [x] 25-01-PLAN.md — DecisionLogger module with DecisionRecord, MatchMetrics, and JSONL output
- [x] 25-02-PLAN.md — Wire DecisionLogger into llm_agent.py (gap closure)

### Phase 26: Cross-Language String Contract Fix
**Goal**: Fix all casing mismatches between Rust server and Python client so that interrupt detection, unit grouping, type selectors, and gap log rendering work correctly
**Depends on**: Phase 25 (all prior phases complete -- this is gap closure from milestone audit)
**Gap Closure**: Closes INT-01, INT-02, INT-03, FLOW-01, FLOW-02, FLOW-03 from v3.0-MILESTONE-AUDIT.md
**Success Criteria** (what must be TRUE):
  1. Python event_type checks match server snake_case strings (unit_under_attack, building_under_attack, target_lost, etc.)
  2. BuildingUnderAttack interrupt correctly identifies TownHall buildings (via building_id lookup or event enrichment)
  3. Python unit_type comparisons match server lowercase strings (worker, marine, tank, etc.)
  4. Screen renderer correctly groups workers vs army, renders under-attack and target-lost events
  5. Type selectors (all_workers, idle_workers) correctly resolve to worker unit lists
  6. _should_interrupt does not spuriously fire for worker deaths
**Plans**: 1 plan
Plans:
- [ ] 26-01-PLAN.md — Fix event_type casing (snake_case), unit_type casing (lowercase), and BuildingUnderAttack building_id lookup

## Progress

**Execution Order:**
Phases execute in numeric order: 19 -> 20 -> 21 -> 22 -> 23 -> 24 -> 25 -> 26

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 19. Server Observation Enrichment | v3.0 | 2/2 | Complete | 2026-02-17 |
| 20. Server Command Enrichment & Balance | v3.0 | 3/3 | Complete | 2026-02-18 |
| 21. WorldModel | v3.0 | 3/3 | Complete | 2026-02-18 |
| 22. Screen Renderer | v3.0 | 3/3 | Complete | 2026-02-18 |
| 23. Action Translator | v3.0 | 3/3 | Complete | 2026-02-19 |
| 24. Call Cycle & Command Queue | v3.0 | 3/3 | Complete | 2026-02-19 |
| 25. Benchmarking & Replay | v3.0 | 2/2 | Complete | 2026-02-19 |
| 26. Cross-Language String Contract Fix | v3.0 | 0/1 | Not started | - |

---
*Last updated: 2026-02-19 -- Phase 26 added (gap closure from milestone audit)*
