# Roadmap: MoltBots Battleground

## Milestones

- ✅ **v1.0 MVP** - Phases 1-7 (partial — carried Portal, Competitive, DX to v2.0)
- 🚧 **v2.0 RTS Expansion** - Phases 8-18 (in progress)

## Overview

The RTS Expansion transforms MoltBots from a 5v5 tactical skirmish into a full real-time strategy game. This roadmap delivers economy (workers, minerals, gas), base building (8 structures), unit production (9 unit types), combat depth (damage types, armor classes), upgrades (weapons, armor, abilities), and map expansion (96x96 with terrain). The journey follows natural dependencies: economy enables buildings, buildings enable production, production enables combat, combat validates balance. Supporting infrastructure (agent API, viewer, portal, competitive) wraps the core RTS loop.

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
- Web Portal (v1.0 Phase 5 → v2.0 Phase 16)
- Competitive Infrastructure (v1.0 Phase 6 → v2.0 Phase 17)
- Developer Experience (v1.0 Phase 7 → v2.0 Phase 18)

</details>

### 🚧 v2.0 RTS Expansion (In Progress)

**Milestone Goal:** Full real-time strategy game with economy, base building, production, combat depth, and upgrades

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
- [ ] **Phase 18: Developer Experience** - Documentation and starter bot for RTS mechanics

## Phase Details

### Phase 8: Economy Foundation
**Goal**: Workers can harvest minerals and gas to fund all RTS gameplay
**Depends on**: Nothing (first v2.0 phase, builds on v1.0 simulation engine)
**Requirements**: ECON-01, ECON-02, ECON-03, ECON-04, ECON-05, ECON-06, ECON-07, BAL-01, BAL-02
**Success Criteria** (what must be TRUE):
  1. Worker unit auto-harvests minerals from adjacent mineral patches and auto-returns to Town Hall
  2. Worker unit auto-harvests gas from Refinery (3 workers per Refinery optimal)
  3. Mineral patches deplete after 1500 harvested, forcing workers to auto-switch to nearest available patch
  4. Gas geysers require Refinery building before workers can harvest gas
  5. Match starts with 100 minerals, 0 gas, 6 workers, and 1 Town Hall per team
  6. All unit stats, building costs, and damage multipliers exist in a central balance config file (data-driven, not hardcoded)
**Plans**: 4 plans

Plans:
- [x] 08-01-PLAN.md — Balance config system (RON file + BalanceConfig resource)
- [x] 08-02-PLAN.md — Economy components and resources (Worker, MineralPatch, GasGeyser, TownHall, TeamResources)
- [x] 08-03-PLAN.md — Worker AI systems (harvest loop, depletion, reassignment)
- [x] 08-04-PLAN.md — Match setup integration (spawn economy entities, wire systems into schedule)

### Phase 9: Buildings & Construction
**Goal**: Agents can construct buildings to unlock production and tech progression
**Depends on**: Phase 8 (requires economy to pay for buildings)
**Requirements**: BLDG-01, BLDG-02, BLDG-03, BLDG-04, BLDG-05, BLDG-06, BLDG-07, BLDG-08, BLDG-09, BLDG-10, PROD-01, PROD-02
**Success Criteria** (what must be TRUE):
  1. Agent can command worker to construct a building at a specified grid position
  2. Building placement is validated server-side (footprint fits, terrain passable, no overlap)
  3. Buildings under construction start at 10% HP and scale to full HP as construction completes
  4. Buildings can be attacked and destroyed (0 HP = permanently removed)
  5. Tech prerequisites are enforced (Barracks requires Town Hall, Armory requires Barracks, Tech Lab requires Armory)
  6. Buildings provide fog-of-war vision (Town Hall radius 8, others radius 5)
  7. Agent can queue unit production at a building (up to 5 units in queue)
  8. Buildings auto-produce queued units sequentially (timer counts down, unit spawns adjacent when complete)
**Plans**: 4 plans

Plans:
- [x] 09-01-PLAN.md — BuildingType enum, balance.ron expansion, building components
- [x] 09-02-PLAN.md — Build/Produce/CancelBuild protocol, placement validation, map obstacles
- [x] 09-03-PLAN.md — Construction system, building destruction, turret auto-attack, building vision
- [x] 09-04-PLAN.md — Production queue system, cancel construction, tick schedule integration

### Phase 10: Production & Unit Types
**Goal**: Buildings produce 9 distinct unit types gated by supply system
**Depends on**: Phase 9 (requires buildings to produce units)
**Requirements**: PROD-03, PROD-04, PROD-05, PROD-06, PROD-07, PROD-08, UNIT-01, UNIT-02, UNIT-03, UNIT-04, UNIT-05, UNIT-06, UNIT-07, UNIT-08, UNIT-09, UNIT-10, UNIT-11
**Success Criteria** (what must be TRUE):
  1. Supply system tracks used/cap per team (starting 10 from Town Hall, +10 per Supply Depot, max cap 100)
  2. Production is blocked when supply cap is reached until supply frees up
  3. Agent can set rally point on production building (produced units auto-move there)
  4. 9 unit types exist with distinct stats: Worker, Marine, Marauder, Tank, Firebat, Scout, Disruptor, Sniper
  5. Each unit has armor class (Light or Armored) and damage type (Normal, Concussive, Explosive, Fire, Piercing)
  6. Dead units are permanently removed (no free respawns)
  7. Each unit type is produced at its designated building (Workers at Town Hall, Marines/Marauders/Scouts at Barracks, Tanks/Firebats at Armory, Disruptors/Snipers at Tech Lab)
**Plans**: 4 plans

Plans:
- [x] 10-01-PLAN.md — Expand UnitType enum (8 variants), ArmorClass/DamageType enums, balance.ron with all unit stats + building produces
- [x] 10-02-PLAN.md — Supply system (helpers, permanent death, building destruction adjusts supply cap)
- [x] 10-03-PLAN.md — Supply-gated production, unit-specific build times, CancelProduction action
- [x] 10-04-PLAN.md — Rally points on production buildings (SetRallyPoint action, auto-move on spawn)

### Phase 11: Combat System
**Goal**: Damage types and armor classes create strategic counter-play
**Depends on**: Phase 10 (requires unit types to test combat system)
**Requirements**: CMBT-01, CMBT-02, CMBT-03, CMBT-04, CMBT-05, CMBT-06, CMBT-07, CMBT-08, ABIL-04, ABIL-05, ABIL-06, ABIL-07
**Success Criteria** (what must be TRUE):
  1. 3 armor classes (Light, Armored, Structure) and 5 damage types (Normal, Concussive, Explosive, Fire, Piercing) interact via damage multiplier table
  2. Damage multipliers determine effectiveness (e.g., Fire vs Light = 150%, Concussive vs Armored = 150%)
  3. Flat armor reduction applies after type multiplier (each armor point reduces damage by 1, minimum 1)
  4. Splash damage affects multiple units in radius (Tank siege radius 2, Disruptor nova radius 3)
  5. Firebat cone attack hits all enemies in 90-degree arc at range
  6. All damage calculations use fixed-point math (deterministic)
  7. Disruptor can fire Disruption Nova (AoE burst ignoring armor, 15s cooldown)
  8. Sniper requires 1.5s setup time before firing, gains +25 Headshot damage vs targets below 50% HP
**Plans**: 4 plans

Plans:
- [x] 11-01-PLAN.md — Damage type/armor class multiplier system with flat armor reduction (TDD)
- [x] 11-02-PLAN.md — Tank splash damage and Firebat cone attack
- [x] 11-03-PLAN.md — Unit ability components and systems (DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup)
- [x] 11-04-PLAN.md — Integration: Sniper/Marauder combat wiring, Slowed movement, tick schedule, events

### Phase 12: Upgrades & Tech
**Goal**: Research unlocks weapons, armor, and advanced abilities
**Depends on**: Phase 11 (requires combat system to validate upgrade effects)
**Requirements**: UPGR-01, UPGR-02, UPGR-03, UPGR-04, UPGR-05, UPGR-06, ABIL-01, ABIL-02, ABIL-03
**Success Criteria** (what must be TRUE):
  1. Weapon upgrades (levels 1-3) researched at Armory add +1 attack damage to all combat units
  2. Armor upgrades (levels 1-3) researched at Armory add +1 armor to all combat units
  3. Weapon and armor levels must be researched in order (1 → 2 → 3)
  4. Upgrades apply globally to all current and future units of that team
  5. Marine can use Stim Pack (+50% attack speed for 10s, costs 10 HP, 30s cooldown, requires Tech Lab research)
  6. Tank can toggle Siege Mode (immobile, double damage, +range, splash, requires Tech Lab research)
  7. Scout can Cloak (invisible for 8s, breaks on attack, 25s cooldown, requires Tech Lab research)
**Plans**: 6 plans

Plans:
- [x] 12-01-PLAN.md — TeamUpgrades resource, UpgradeType enum, balance.ron upgrade data, Research protocol action
- [x] 12-02-PLAN.md — Upgrade research validation, research system, combat integration (weapon/armor bonuses)
- [x] 12-03-PLAN.md — StimPack, SiegeMode, Cloak ability components and spawn integration
- [x] 12-04-PLAN.md — Ability activation systems, combat/movement integration, UseAbility action, tick schedule
- [x] 12-05-PLAN.md — Gap closure: Research action handler (deduct resources, attach UpgradeState)
- [x] 12-06-PLAN.md — Gap closure: UseAbility handler (StimPack/SiegeMode/Cloak activation) + siege-gated splash

### Phase 13: Map Expansion & Terrain
**Goal**: 96x96 map with high ground, expansions, and control points drives strategic map control
**Depends on**: Phase 12 (requires full unit roster and combat to test map features)
**Requirements**: MAP-01, MAP-02, MAP-03, MAP-04, MAP-05, MAP-06, MAP-07, MAP-08, MAP-09
**Success Criteria** (what must be TRUE):
  1. Map is 96x96 grid (expanded from 64x64) with symmetric layout
  2. Each starting base has 6 mineral patches, 1 gas geyser, and a pre-placed Town Hall
  3. Natural expansion sites exist with 6 mineral patches and 1 gas geyser (requires building new Town Hall)
  4. Third expansion sites exist at off-axis positions (harder to defend)
  5. High ground tiles give +1 range and 30% miss chance for attackers from low ground
  6. Ramps connect elevation levels (2-tile-wide choke points)
  7. 3 control points in map center generate VP (1 VP/tick per CP, 1000 VP to win)
  8. Impassable terrain (cliffs, rocks) channels movement and creates choke points
**Plans**: 4 plans

Plans:
- [x] 13-01-PLAN.md — GameMap elevation field and ramp-aware pathfinding
- [x] 13-02-PLAN.md — 96x96 map layout with terrain, expansions, VP system update
- [x] 13-03-PLAN.md — Combat elevation bonuses (+1 range high ground, 30% miss uphill) (TDD)
- [x] 13-04-PLAN.md — AttackMissed event, codebase 64x64 reference audit, test fixes

### Phase 14: Agent API & Win Conditions
**Goal**: Updated agent API supports all RTS commands and win conditions
**Depends on**: Phase 13 (requires all gameplay features to expose via API)
**Requirements**: API-01, API-02, API-03, API-04, API-05, API-06, API-07, API-08, API-09, API-10, WIN-01, WIN-02, WIN-03, WIN-04
**Success Criteria** (what must be TRUE):
  1. Agent can send build, produce, research, gather, rally, ability, attack_building, and surrender commands
  2. Observations include resources (minerals, gas, supply used/cap), buildings (own + visible enemy), upgrades, production queues
  3. All new commands are validated server-side with descriptive error messages
  4. Elimination win condition: opponent loses all buildings and all units = instant win
  5. VP Victory: first team to 1000 VP from control points wins
  6. Time limit: 20 minutes, team with more VP wins (tiebreaker: total resource value of army + buildings)
  7. Agent can surrender via surrender command
**Plans**: 3 plans

Plans:
- [x] 14-01-PLAN.md — Protocol extensions (Gather, AttackBuilding, Surrender) + enhanced observations (RTS data)
- [x] 14-02-PLAN.md — Win conditions (elimination, surrender, time limit fix, tiebreaker)
- [x] 14-03-PLAN.md — Orchestrator wiring + validation for new commands

### Phase 15: Viewer Update
**Goal**: 3D viewer renders all RTS features (buildings, production, terrain, harvesting)
**Depends on**: Phase 14 (requires all gameplay features to render)
**Requirements**: VIEW-07, VIEW-08, VIEW-09, VIEW-10
**Success Criteria** (what must be TRUE):
  1. 3D viewer renders buildings with construction progress indicators (10-100% HP scaling)
  2. 3D viewer renders new unit types with distinct visual models (9 unit types)
  3. 3D viewer shows resource harvesting activity (workers carrying cargo, mineral/gas indicators)
  4. 3D viewer displays 96x96 map with terrain elevation (high ground, ramps, cliffs)
**Plans**: 6 plans

Plans:
- [x] 15-01-PLAN.md — Protocol types + game store update for v2.0 data (buildings, economy, terrain)
- [x] 15-02-PLAN.md — Terrain component with 96x96 elevation + viewer resize from 64 to 96
- [x] 15-03-PLAN.md — Buildings component (8 types, construction progress, health bars)
- [x] 15-04-PLAN.md — Unit types update (9 types with distinct geometries)
- [x] 15-05-PLAN.md — Resource visualization (mineral patches, gas geysers, harvesting indicators)
- [x] 15-06-PLAN.md — Gap closure: Production queue visualization (progress bar + queue label on buildings)

### Phase 16: Web Portal
**Goal**: Web portal provides match browsing, leaderboards, and agent profiles
**Depends on**: Phase 15 (requires viewer integration)
**Requirements**: PORTAL-01, PORTAL-02, PORTAL-03, PORTAL-04, PORTAL-05
**Success Criteria** (what must be TRUE):
  1. Landing page displays platform overview and live match count
  2. Leaderboard page displays agent rankings, ELO, win/loss records
  3. Live matches page lists ongoing matches with "Watch" links to 3D viewer
  4. Match detail page embeds 3D replay viewer
  5. Agent profile page shows match history, ELO chart, stats
**Plans**: 4 plans

Plans:
- [x] 16-01-PLAN.md — React Router, TanStack Query, API client, shared layout, TypeScript types
- [x] 16-02-PLAN.md — Rust REST API stubs with mock data + static file serving
- [x] 16-03-PLAN.md — Landing page, leaderboard page, live matches page
- [x] 16-04-PLAN.md — Match detail page with embedded viewer + agent profile page with ELO chart

### Phase 17: Competitive Infrastructure
**Goal**: Matchmaking and ELO ranking enable competitive play
**Depends on**: Phase 16 (requires portal for leaderboard display)
**Requirements**: COMP-01, COMP-02, COMP-03, COMP-04, COMP-05, COMP-06
**Success Criteria** (what must be TRUE):
  1. Matchmaking queue automatically pairs agents for matches
  2. Direct challenge system allows agent A to challenge agent B via WebSocket
  3. ELO rating is calculated after each match
  4. Public leaderboard displays rankings and win/loss records
  5. Match history per agent shows opponent, result, ELO change, replay link
  6. Match lifecycle progresses: lobby → countdown → running → complete
**Plans**: 3 plans

Plans:
- [x] 17-01-PLAN.md — Database foundation (SQLx + SQLite), ELO module, AppState wiring, agent DB registration
- [x] 17-02-PLAN.md — Match result persistence in orchestrator, real REST API queries replacing mocks
- [x] 17-03-PLAN.md — Direct challenge protocol (WebSocket), match lifecycle state machine

### Phase 18: Developer Experience
**Goal**: Documentation and starter bot enable third-party agents to compete
**Depends on**: Phase 17 (requires complete competitive infrastructure to document)
**Requirements**: DX-01, DX-02, DX-03
**Success Criteria** (what must be TRUE):
  1. API documentation includes WebSocket message schemas and examples for all v2.0 commands (build, produce, research, gather, rally, ability, attack_building, surrender)
  2. Python starter bot demonstrates economy, building, and production (workers harvest, build Barracks, produce Marines)
  3. Descriptive error reporting for agents (invalid build placement, insufficient resources, invalid production queue)
**Plans**: 2 plans

Plans:
- [ ] 18-01-PLAN.md — API documentation (QUICKSTART.md + API_REFERENCE.md)
- [ ] 18-02-PLAN.md — Python starter bot + enhanced error messages with guidance

## Progress

**Execution Order:**
Phases execute in numeric order: 8 → 9 → 10 → 11 → 12 → 13 → 14 → 15 → 16 → 17 → 18

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 8. Economy Foundation | v2.0 | 4/4 | Complete | 2026-02-14 |
| 9. Buildings & Construction | v2.0 | 4/4 | Complete | 2026-02-14 |
| 10. Production & Unit Types | v2.0 | 4/4 | Complete | 2026-02-14 |
| 11. Combat System | v2.0 | 4/4 | Complete | 2026-02-15 |
| 12. Upgrades & Tech | v2.0 | 6/6 | Complete | 2026-02-15 |
| 13. Map Expansion & Terrain | v2.0 | 4/4 | Complete | 2026-02-15 |
| 14. Agent API & Win Conditions | v2.0 | 3/3 | Complete | 2026-02-15 |
| 15. Viewer Update | v2.0 | 6/6 | Complete | 2026-02-15 |
| 16. Web Portal | v2.0 | 4/4 | Complete | 2026-02-16 |
| 17. Competitive Infrastructure | v2.0 | 3/3 | Complete | 2026-02-16 |
| 18. Developer Experience | v2.0 | 0/2 | Not started | - |

---
*Last updated: 2026-02-16 — Phase 18 planned (2 plans)*
