# Roadmap: MoltBots Battleground

## Milestones

- ✅ **v1.0 MVP** - Phases 1-7 (partial -- carried Portal, Competitive, DX to v2.0)
- ✅ **v2.0 RTS Expansion** - Phases 8-18 (shipped 2026-02-16)
- ✅ **v3.0 LLM Game Client** - Phases 19-26 (shipped 2026-02-19)
- ✅ **v4.0 Viewer & Cleanup** - Phases 27-34.1 (shipped 2026-02-20)
- ✅ **v5.0 Game Fidelity** - Phases 35-38 (shipped 2026-02-23)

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

### ✅ v5.0 Game Fidelity (Shipped 2026-02-23)

**Milestone Goal:** Units behave with real spatial awareness (no stacking, auto-attack holds), the viewer reflects actual movement direction and team vision, and fog-of-war is a rendered visual layer — making matches meaningful to watch and fair to play.

- [x] **Phase 35: Server Simulation** - Spatial separation, A* cost avoidance, and auto-attack for idle units
- [x] **Phase 36: Protocol Extensions** - Velocity and visibility grid added to observation messages
- [x] **Phase 37: Unit Visuals** - Facing rotation, selection circles, and death fade animation in the viewer
- [x] **Phase 38: Fog of War Visuals** - Terrain darkening and enemy filtering based on team visibility grid

## Phase Details

### Phase 35: Server Simulation
**Goal**: Units occupy space realistically — they separate when overlapping, route around clusters, and automatically fire at enemies when idle
**Depends on**: Phase 34.1 (v4.0 complete)
**Requirements**: SIM-01, SIM-02, SIM-03, SIM-04
**Success Criteria** (what must be TRUE):
  1. Units that collide on the same tile are visibly nudged apart each tick and never permanently stack
  2. Units pathing through a crowded area take a longer route around the cluster rather than funneling through it
  3. A unit with no movement or attack command fires at the nearest visible enemy within its attack range without any agent instruction
  4. An auto-attacking unit does not move to chase its target — it fires from its current position and stops attacking when the target leaves range
**Plans:** 3 plans
Plans:
- [x] 35-01-PLAN.md -- OccupancyGrid resource and collision separation system (SIM-01)
- [x] 35-02-PLAN.md -- Occupancy-aware A* pathfinding (SIM-02)
- [x] 35-03-PLAN.md -- Auto-attack system with hold-position behavior (SIM-03, SIM-04)

### Phase 36: Protocol Extensions
**Goal**: Observation messages carry velocity and visibility data so the viewer can render facing direction and fog of war
**Depends on**: Phase 35
**Requirements**: PROTO-01, PROTO-02
**Success Criteria** (what must be TRUE):
  1. Each unit entry in the observation JSON includes vx and vy numeric fields on every tick
  2. Each observation message includes a flat 9216-element array (96x96) representing the team's current visibility grid
  3. Existing agent code that ignores the new fields continues to function without errors
**Plans:** 1 plan
Plans:
- [x] 36-01-PLAN.md -- Velocity fields and visibility grid in observation protocol (PROTO-01, PROTO-02)

### Phase 37: Unit Visuals
**Goal**: Units in the 3D viewer face the direction they are moving or attacking, display team-colored ground circles, and fade out on death
**Depends on**: Phase 36
**Requirements**: VIS-01, VIS-02, VIS-03, VIS-04, VIS-05
**Success Criteria** (what must be TRUE):
  1. A moving unit's model rotates to face its travel direction, derived from vx/vy velocity fields
  2. A stationary unit that is attacking rotates its model toward its target each tick
  3. A colored circle (matching the unit's team color) is visible on the ground beneath every living unit
  4. When a unit dies, its model shrinks and collapses over 0.5-1.0 seconds instead of disappearing instantly
  5. The death particle burst fires and continues playing through the full fade-out duration
**Plans:** 3 plans
Plans:
- [ ] 37-01-PLAN.md -- Velocity data pipeline + unit rotation (VIS-01, VIS-02)
- [ ] 37-02-PLAN.md -- Death & spawn animations (VIS-04, VIS-05)
- [ ] 37-03-PLAN.md -- Selection circles (VIS-03)

### Phase 38: Fog of War Visuals
**Goal**: The viewer renders team vision as a visual layer — darkening unexplored terrain and hiding enemy units outside team vision
**Depends on**: Phase 36
**Requirements**: VIS-06, VIS-07
**Success Criteria** (what must be TRUE):
  1. When viewing from a team perspective, terrain tiles outside the team's visibility grid are visually darkened compared to visible tiles
  2. Enemy units that are not in the viewing team's visibility grid do not appear in the 3D scene
  3. When switching to the observer (no-team) perspective, all units and full terrain are visible with no fog
**Plans:** 2 plans
Plans:
- [x] 38-01-PLAN.md -- Store visibility grid + terrain fog shader (VIS-06)
- [x] 38-02-PLAN.md -- Visual verification checkpoint (VIS-06, VIS-07)

## Progress

**Execution Order:**
Phases execute in numeric order: 35 → 36 → 37 → 38

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 35. Server Simulation | v5.0 | 3/3 | Complete | 2026-02-22 |
| 36. Protocol Extensions | v5.0 | 1/1 | Complete | 2026-02-23 |
| 37. Unit Visuals | v5.0 | 3/3 | Complete | 2026-02-23 |
| 38. Fog of War Visuals | v5.0 | 2/2 | Complete | 2026-02-23 |

---
*Last updated: 2026-02-23 -- Phase 38 complete, v5.0 milestone complete*
