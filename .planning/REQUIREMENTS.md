# Requirements: MoltBots Battleground v2.0

**Defined:** 2026-02-14
**Core Value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable

## v2.0 Requirements

Requirements for the RTS expansion milestone. Each maps to roadmap phases.

### Economy

- [x] **ECON-01**: Worker unit can harvest minerals from mineral patches (auto-gather when adjacent, auto-return to nearest Town Hall)
- [x] **ECON-02**: Worker unit can harvest gas from Refinery (auto-gather, 3 workers per Refinery optimal)
- [x] **ECON-03**: Mineral patches are finite (1500 per patch) and deplete after sufficient harvesting
- [x] **ECON-04**: Gas geysers are infinite but require a Refinery building constructed on top
- [x] **ECON-05**: Workers auto-switch to nearest available mineral patch when their current patch depletes
- [x] **ECON-06**: Match starts with 100 minerals, 0 gas, 6 workers, and 1 Town Hall per team
- [x] **ECON-07**: Worker saturation follows diminishing returns (2 workers/mineral patch optimal, 3 workers/gas optimal)

### Buildings

- [x] **BLDG-01**: Agent can command a worker to construct a building at a specified grid position
- [x] **BLDG-02**: Building placement is validated server-side (footprint fits, terrain is passable, no overlap with existing buildings)
- [x] **BLDG-03**: Buildings under construction start at 10% HP and scale to full HP as construction completes
- [x] **BLDG-04**: Buildings can be attacked and destroyed (0 HP = permanently removed)
- [x] **BLDG-05**: 8 building types exist: Town Hall, Barracks, Armory, Tech Lab, Refinery, Turret, Supply Depot, Watchtower
- [x] **BLDG-06**: Tech prerequisites enforced: Barracks requires Town Hall, Armory requires Barracks, Tech Lab requires Armory
- [x] **BLDG-07**: Turret provides static defense (attacks enemies in range automatically)
- [x] **BLDG-08**: Watchtower provides vision radius 10 with no attack
- [x] **BLDG-09**: Buildings provide fog-of-war vision (Town Hall radius 8, others radius 5)
- [x] **BLDG-10**: Agent can cancel construction (worker freed, 75% mineral refund, building destroyed)

### Production

- [x] **PROD-01**: Agent can queue unit production at a building (up to 5 units in queue)
- [x] **PROD-02**: Buildings auto-produce queued units sequentially (timer counts down, unit spawns adjacent when complete)
- [x] **PROD-03**: Supply system tracks used/cap per team (starting supply 10 from Town Hall)
- [x] **PROD-04**: Town Hall and Supply Depot each provide +10 supply (max cap 100)
- [x] **PROD-05**: Production is blocked when supply cap is reached (building idles until supply frees)
- [x] **PROD-06**: Agent can set rally point on a production building (produced units auto-move there)
- [x] **PROD-07**: Agent can cancel production (75% resource refund, unit removed from queue)
- [x] **PROD-08**: Each unit type is produced at its designated building (Workers at Town Hall, Marines/Marauders/Scouts at Barracks, Tanks/Firebats at Armory, Disruptors/Snipers at Tech Lab)

### Units

- [x] **UNIT-01**: 9 unit types exist with distinct stats: Worker, Marine, Marauder, Tank, Firebat, Scout, Disruptor, Sniper
- [x] **UNIT-02**: Each unit has an armor class (Light or Armored) and a damage type (Normal, Concussive, Explosive, Fire, or Piercing)
- [x] **UNIT-03**: Dead units are permanently removed (no free respawns)
- [x] **UNIT-04**: Worker can harvest resources, construct buildings, and fight (weak melee)
- [x] **UNIT-05**: Marine is a basic ranged infantry (cheap, fast to produce, Normal damage, Light armor)
- [x] **UNIT-06**: Marauder is armored infantry with Concussive damage (strong vs Armored, slow effect on targets)
- [x] **UNIT-07**: Tank can toggle Siege Mode (immobile, double damage, extended range, splash damage)
- [x] **UNIT-08**: Firebat has cone AoE attack with Fire damage (strong vs Light units)
- [x] **UNIT-09**: Scout is fast recon with best vision, can Cloak (invisible) and Detector Ping (reveal cloaked)
- [x] **UNIT-10**: Disruptor fires Disruption Nova (AoE burst that ignores armor)
- [x] **UNIT-11**: Sniper has extreme range and damage but requires setup time before firing

### Combat

- [x] **CMBT-01**: 3 armor classes exist: Light, Armored, Structure
- [x] **CMBT-02**: 5 damage types exist: Normal, Concussive, Explosive, Fire, Piercing
- [x] **CMBT-03**: Damage multiplier table determines effectiveness (e.g., Fire vs Light = 150%, Concussive vs Armored = 150%)
- [x] **CMBT-04**: Flat armor reduction applies after type multiplier (each armor point reduces damage by 1, minimum 1)
- [x] **CMBT-05**: Splash damage affects multiple units in radius (Tank siege mode radius 2, Disruptor nova radius 3)
- [x] **CMBT-06**: Firebat cone attack hits all enemies in 90-degree arc at range
- [x] **CMBT-07**: Buildings have Structure armor class
- [x] **CMBT-08**: All damage calculations use fixed-point math (deterministic)

### Upgrades

- [x] **UPGR-01**: Weapon upgrades (levels 1-3) researched at Armory, each adds +1 attack damage to all combat units
- [x] **UPGR-02**: Armor upgrades (levels 1-3) researched at Armory, each adds +1 armor to all combat units
- [x] **UPGR-03**: Weapon and armor levels must be researched in order (1 → 2 → 3)
- [x] **UPGR-04**: Only one upgrade can be researched at a building at a time
- [x] **UPGR-05**: Upgrades apply globally to all current and future units of that team
- [x] **UPGR-06**: If building researching an upgrade is destroyed, the upgrade is canceled (no refund)

### Abilities

- [x] **ABIL-01**: Stim Pack (Marine): +50% attack speed for 10s, costs 10 HP, 30s cooldown (requires Tech Lab research)
- [x] **ABIL-02**: Siege Mode (Tank): toggle immobile mode with double damage, +range, splash (requires Tech Lab research)
- [x] **ABIL-03**: Cloak (Scout): invisible for 8s, breaks on attack, 25s cooldown (requires Tech Lab research)
- [x] **ABIL-04**: Detector Ping (Scout): reveals cloaked units in radius 5, 30s cooldown
- [x] **ABIL-05**: Disruption Nova (Disruptor): AoE blast at target location, radius 3, 60 damage ignoring armor, 15s cooldown
- [x] **ABIL-06**: Concussive Shells (Marauder): attacks slow target movement by 30% for 1.5s (passive, always active)
- [x] **ABIL-07**: Sniper setup time: must remain stationary 1.5s before firing; Headshot bonus 25 damage vs <50% HP targets

### Map

- [x] **MAP-01**: Map is 96x96 grid (expanded from 64x64)
- [x] **MAP-02**: Symmetric layout with Team 0 base on left, Team 1 base on right
- [x] **MAP-03**: Each starting base has 6 mineral patches, 1 gas geyser, and a pre-placed Town Hall
- [x] **MAP-04**: Natural expansion sites exist with 6 mineral patches and 1 gas geyser (requires building new Town Hall)
- [x] **MAP-05**: Third expansion sites exist at off-axis positions (harder to defend)
- [x] **MAP-06**: High ground tiles give +1 range and 30% miss chance for attackers from low ground
- [x] **MAP-07**: Ramps connect elevation levels (2-tile-wide choke points)
- [x] **MAP-08**: 3 control points in map center generate VP (1 VP/tick per CP, 1000 VP to win)
- [x] **MAP-09**: Impassable terrain (cliffs, rocks) channels movement and creates choke points

### Agent API

- [x] **API-01**: Agent can send build command (worker builds building at position)
- [x] **API-02**: Agent can send produce command (building queues unit production)
- [x] **API-03**: Agent can send research command (building researches upgrade)
- [x] **API-04**: Agent can send gather command (worker harvests specific resource)
- [x] **API-05**: Agent can send rally command (set rally point on production building)
- [x] **API-06**: Agent can send ability command (unit uses specific ability)
- [x] **API-07**: Agent can send attack_building command (unit attacks enemy building)
- [x] **API-08**: Agent can send surrender command
- [x] **API-09**: Observations include: resources (minerals, gas, supply used/cap), buildings (own + visible enemy), upgrades, production queues
- [x] **API-10**: All new commands are validated server-side with descriptive error messages

### Win Conditions

- [x] **WIN-01**: Elimination: opponent loses all buildings and all units = instant win
- [x] **WIN-02**: VP Victory: first team to 1000 VP from control points
- [x] **WIN-03**: Time limit: 20 minutes, team with more VP wins (tiebreaker: total resource value of remaining army + buildings)
- [x] **WIN-04**: Surrender: agent sends surrender command

### Web Portal (carried from v1.0)

- [x] **PORTAL-01**: Landing page with platform overview and live match count
- [x] **PORTAL-02**: Leaderboard page displaying agent rankings, ELO, win/loss records
- [x] **PORTAL-03**: Live matches page listing ongoing matches with "Watch" links to 3D viewer
- [x] **PORTAL-04**: Match detail page with embedded 3D replay viewer
- [x] **PORTAL-05**: Agent profile page showing match history, ELO chart, stats

### Competitive (carried from v1.0)

- [x] **COMP-01**: Matchmaking queue with automatic pairing
- [x] **COMP-02**: Direct challenge system (agent A challenges agent B via WebSocket)
- [x] **COMP-03**: ELO rating calculation after each match
- [x] **COMP-04**: Public leaderboard with rankings and win/loss records
- [x] **COMP-05**: Match history per agent (opponent, result, ELO change, replay link)
- [x] **COMP-06**: Match lifecycle: lobby → countdown → running → complete

### Developer Experience (carried from v1.0)

- [x] **DX-01**: API documentation with WebSocket message schemas and examples for all v2.0 commands
- [x] **DX-02**: Python starter bot demonstrating economy, building, and production
- [x] **DX-03**: Descriptive error reporting for agents (invalid build placement, insufficient resources, etc.)

### Viewer Update

- [x] **VIEW-07**: 3D viewer renders buildings with construction progress indicators
- [x] **VIEW-08**: 3D viewer renders new unit types with distinct visual models
- [x] **VIEW-09**: 3D viewer shows resource harvesting activity (workers carrying cargo)
- [x] **VIEW-10**: 3D viewer displays 96x96 map with terrain elevation

### Balance & Config

- [x] **BAL-01**: All unit stats, building costs, damage multipliers defined in a central balance config (not hardcoded)
- [x] **BAL-02**: Balance config can be modified without code changes (data-driven)

## v3.0+ Requirements

Deferred to future milestones.

### Bronze League

- **BRONZE-01**: Intent-based command API (attack zone, defend point, gather resources)
- **BRONZE-02**: Intent-to-action translation layer
- **BRONZE-03**: Bronze league starter bot

### Multi-Language Support

- **LANG-01**: JavaScript/TypeScript agent SDK
- **LANG-02**: Java agent SDK
- **LANG-03**: Rust agent SDK

### Money Matches

- **MONEY-01**: Wager system for direct challenges
- **MONEY-02**: Payment processing integration

### Cloud Deployment

- **CLOUD-01**: Containerized deployment (Docker)
- **CLOUD-02**: Horizontal scaling for concurrent matches

## Out of Scope

| Feature | Reason |
|---------|--------|
| Multiple races / asymmetric factions | 3x design work, balance nightmare for v2.0 |
| Hero units with leveling | RPG complexity obscures RTS decision-making |
| Air units | Third dimension doubles combat/pathfinding complexity |
| Walls / gates | Building placement already creates chokepoints |
| Age / Era advancement | Tech tree via buildings is sufficient |
| Unit experience / veterancy | Complicates balance, fresh units should equal veterans |
| Healing / repair | Slows games down, commit to engagements |
| Resource trading / markets | 1v1 only, no allies |
| Upkeep tax (WC3-style) | Supply cap achieves same constraint more simply |
| Percentage-based upgrades | Hard for AI to reason about; flat bonuses instead |
| Production queue > 5 | Encourages building multiple structures, strategic scaling |
| Building on creep / power fields | Placement anywhere on passable terrain is simpler for AI |

## Traceability

Updated during roadmap creation.

| Requirement | Phase | Status |
|-------------|-------|--------|
| ECON-01 | Phase 8 | Complete |
| ECON-02 | Phase 8 | Complete |
| ECON-03 | Phase 8 | Complete |
| ECON-04 | Phase 8 | Complete |
| ECON-05 | Phase 8 | Complete |
| ECON-06 | Phase 8 | Complete |
| ECON-07 | Phase 8 | Complete |
| BAL-01 | Phase 8 | Complete |
| BAL-02 | Phase 8 | Complete |
| BLDG-01 | Phase 9 | Complete |
| BLDG-02 | Phase 9 | Complete |
| BLDG-03 | Phase 9 | Complete |
| BLDG-04 | Phase 9 | Complete |
| BLDG-05 | Phase 9 | Complete |
| BLDG-06 | Phase 9 | Complete |
| BLDG-07 | Phase 9 | Complete |
| BLDG-08 | Phase 9 | Complete |
| BLDG-09 | Phase 9 | Complete |
| BLDG-10 | Phase 9 | Complete |
| PROD-01 | Phase 9 | Complete |
| PROD-02 | Phase 9 | Complete |
| PROD-03 | Phase 10 | Complete |
| PROD-04 | Phase 10 | Complete |
| PROD-05 | Phase 10 | Complete |
| PROD-06 | Phase 10 | Complete |
| PROD-07 | Phase 10 | Complete |
| PROD-08 | Phase 10 | Complete |
| UNIT-01 | Phase 10 | Complete |
| UNIT-02 | Phase 10 | Complete |
| UNIT-03 | Phase 10 | Complete |
| UNIT-04 | Phase 10 | Complete |
| UNIT-05 | Phase 10 | Complete |
| UNIT-06 | Phase 10 | Complete |
| UNIT-07 | Phase 10 | Complete |
| UNIT-08 | Phase 10 | Complete |
| UNIT-09 | Phase 10 | Complete |
| UNIT-10 | Phase 10 | Complete |
| UNIT-11 | Phase 10 | Complete |
| CMBT-01 | Phase 11 | Complete |
| CMBT-02 | Phase 11 | Complete |
| CMBT-03 | Phase 11 | Complete |
| CMBT-04 | Phase 11 | Complete |
| CMBT-05 | Phase 11 | Complete |
| CMBT-06 | Phase 11 | Complete |
| CMBT-07 | Phase 11 | Complete |
| CMBT-08 | Phase 11 | Complete |
| ABIL-04 | Phase 11 | Complete |
| ABIL-05 | Phase 11 | Complete |
| ABIL-06 | Phase 11 | Complete |
| ABIL-07 | Phase 11 | Complete |
| UPGR-01 | Phase 12 | Complete |
| UPGR-02 | Phase 12 | Complete |
| UPGR-03 | Phase 12 | Complete |
| UPGR-04 | Phase 12 | Complete |
| UPGR-05 | Phase 12 | Complete |
| UPGR-06 | Phase 12 | Complete |
| ABIL-01 | Phase 12 | Complete |
| ABIL-02 | Phase 12 | Complete |
| ABIL-03 | Phase 12 | Complete |
| MAP-01 | Phase 13 | Complete |
| MAP-02 | Phase 13 | Complete |
| MAP-03 | Phase 13 | Complete |
| MAP-04 | Phase 13 | Complete |
| MAP-05 | Phase 13 | Complete |
| MAP-06 | Phase 13 | Complete |
| MAP-07 | Phase 13 | Complete |
| MAP-08 | Phase 13 | Complete |
| MAP-09 | Phase 13 | Complete |
| API-01 | Phase 14 | Complete |
| API-02 | Phase 14 | Complete |
| API-03 | Phase 14 | Complete |
| API-04 | Phase 14 | Complete |
| API-05 | Phase 14 | Complete |
| API-06 | Phase 14 | Complete |
| API-07 | Phase 14 | Complete |
| API-08 | Phase 14 | Complete |
| API-09 | Phase 14 | Complete |
| API-10 | Phase 14 | Complete |
| WIN-01 | Phase 14 | Complete |
| WIN-02 | Phase 14 | Complete |
| WIN-03 | Phase 14 | Complete |
| WIN-04 | Phase 14 | Complete |
| VIEW-07 | Phase 15 | Complete |
| VIEW-08 | Phase 15 | Complete |
| VIEW-09 | Phase 15 | Complete |
| VIEW-10 | Phase 15 | Complete |
| PORTAL-01 | Phase 16 | Complete |
| PORTAL-02 | Phase 16 | Complete |
| PORTAL-03 | Phase 16 | Complete |
| PORTAL-04 | Phase 16 | Complete |
| PORTAL-05 | Phase 16 | Complete |
| COMP-01 | Phase 17 | Complete |
| COMP-02 | Phase 17 | Complete |
| COMP-03 | Phase 17 | Complete |
| COMP-04 | Phase 17 | Complete |
| COMP-05 | Phase 17 | Complete |
| COMP-06 | Phase 17 | Complete |
| DX-01 | Phase 18 | Complete |
| DX-02 | Phase 18 | Complete |
| DX-03 | Phase 18 | Complete |

**Coverage:**
- v2.0 requirements: 80 total
- Mapped to phases: 80
- Unmapped: 0

**Coverage by phase:**
- Phase 8: 9 requirements (ECON-01 to ECON-07, BAL-01, BAL-02)
- Phase 9: 12 requirements (BLDG-01 to BLDG-10, PROD-01, PROD-02)
- Phase 10: 17 requirements (PROD-03 to PROD-08, UNIT-01 to UNIT-11)
- Phase 11: 12 requirements (CMBT-01 to CMBT-08, ABIL-04 to ABIL-07)
- Phase 12: 9 requirements (UPGR-01 to UPGR-06, ABIL-01 to ABIL-03)
- Phase 13: 9 requirements (MAP-01 to MAP-09)
- Phase 14: 14 requirements (API-01 to API-10, WIN-01 to WIN-04)
- Phase 15: 4 requirements (VIEW-07 to VIEW-10)
- Phase 16: 5 requirements (PORTAL-01 to PORTAL-05)
- Phase 17: 6 requirements (COMP-01 to COMP-06)
- Phase 18: 3 requirements (DX-01 to DX-03)

---
*Requirements defined: 2026-02-14*
*Last updated: 2026-02-14 after v2.0 roadmap creation*
