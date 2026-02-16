# MoltBots Battleground v2.0 — RTS Expansion PRD

## Vision

Transform MoltBots from a tactical skirmish game (5v5 preset squads, control-point-only) into a full real-time strategy game where AI agents gather resources, construct bases, produce armies from specialized buildings, research upgrades, and wage war. The LLM agent (or coded bot) that best manages economy, production, army composition, and combat micro wins.

**Core Fantasy:** Your AI builds a base, trains an army, upgrades its tech, and crushes the opponent — all through API commands.

---

## Current State (v1.0)

What exists today in the Rust simulation engine:

| Mechanic | Current Implementation |
|----------|----------------------|
| **Units** | 4 types: Tank (200HP, melee-ish), Skirmisher (100HP, ranged), Disruptor (120HP, burst), Scout (80HP, fast) |
| **Army** | Fixed 5v5 composition: 1 Tank, 2 Skirmisher, 1 Disruptor, 1 Scout per team |
| **Resources** | Energy — harvested by channeling resource nodes (25 energy per node, 15-tick channel) |
| **Resource Use** | Energy pays for tactical abilities only (Scan 15, Overcharge 20, Reinforce 20, Smoke 25) |
| **Respawns** | Free, automatic after fixed timer (3-6 seconds depending on unit type) |
| **Map** | 64x64 grid, 3 control points (left/center/right), 4 resource nodes (corners) |
| **Win Condition** | First to 500 VP (from holding control points) or highest VP at 12-minute limit |
| **Combat** | Single damage type, no armor, no upgrades, no counters |
| **Buildings** | None |
| **Production** | None — units are preset at match start |

**Problem:** LLM agents currently play at 4/10 quality. They move and attack but never use abilities, never harvest resources, and the strategic depth is shallow. There's no economy to manage, no production decisions, no tech tree — the game is a glorified team deathmatch around 3 capture points.

---

## Design Pillars

1. **Economy Matters** — Resources gate everything. No resources = no army = you lose.
2. **Build Orders** — Opening strategy matters. Rush vs. tech vs. expand is a real decision.
3. **Army Composition** — Counter-system means the right units beat more units of the wrong type.
4. **Upgrade Investment** — Spending resources on upgrades vs. more units is a core tension.
5. **Base Building** — Physical buildings on the map that can be attacked and destroyed.
6. **Fog of War** — Scouting matters more when the enemy might be teching to something dangerous.
7. **AI-First Design** — All mechanics must be expressible via simple JSON commands. No mechanics that require pixel-perfect timing or APM advantages.

---

## 1. Resource Economy

### Two Resources

| Resource | Source | Purpose |
|----------|--------|---------|
| **Minerals** | Mineral patches near base + expansions | Everything: units, buildings, basic upgrades |
| **Gas** | Gas geysers (require Refinery building) | Advanced units, upgrades, and abilities |

### Mineral Harvesting

- **Mineral Patches**: Clusters of 4-6 patches near each starting base, plus additional clusters at expansion sites across the map
- **Workers harvest by moving to a patch** — auto-gather when adjacent (no channeling mini-game, simplify for AI)
- Each worker carries minerals back to nearest **Town Hall** (or equivalent drop-off building)
- Harvest rate: **8 minerals per trip** (round-trip ~4 seconds near base)
- Mineral patches are finite: **1500 minerals per patch** (forces expansion eventually)
- Optimal saturation: **2 workers per patch** (diminishing returns beyond that)

### Gas Harvesting

- **Gas Geysers**: 1 per base location (starting base + expansion sites)
- Requires building a **Refinery** on top of the geyser (100 minerals, 30 second build time)
- Workers assigned to Refinery auto-gather gas
- Harvest rate: **4 gas per trip**
- Gas geysers are infinite (but slow) — gas is the bottleneck for advanced tech
- **3 workers per Refinery** is optimal

### Starting Resources

- **100 minerals, 0 gas**
- **6 workers** (enough to begin mining immediately)
- **1 Town Hall** (pre-placed at starting position)

### Income Rates (approximate)

| Phase | Mineral Income | Gas Income |
|-------|---------------|------------|
| Early (6 workers, no gas) | ~12 minerals/sec | 0 |
| Mid (12 workers, 1 refinery) | ~24 minerals/sec | ~4 gas/sec |
| Late (20 workers, 2 refineries) | ~40 minerals/sec | ~8 gas/sec |

---

## 2. Buildings

All buildings are placed on the 64x64 grid, occupy a footprint, have HP, and can be destroyed.

### Building List

| Building | Cost | Build Time | HP | Size | Prerequisite | Function |
|----------|------|------------|-----|------|-------------|----------|
| **Town Hall** | 400m | 60s | 1500 | 4x4 | — | Worker production, mineral drop-off. Required at expansions. |
| **Barracks** | 150m | 30s | 1000 | 3x3 | Town Hall | Produces: Marine, Marauder |
| **Armory** | 200m, 50g | 40s | 1200 | 3x3 | Barracks | Produces: Tank, Firebat. Researches: Weapon Upgrade 1-3, Armor Upgrade 1-3 |
| **Tech Lab** | 150m, 100g | 35s | 800 | 3x3 | Armory | Produces: Disruptor, Sniper. Researches: Advanced abilities |
| **Refinery** | 100m | 20s | 500 | 2x2 | Town Hall | Built on gas geyser. Enables gas harvesting. |
| **Turret** | 100m, 25g | 20s | 400 | 2x2 | Barracks | Static defense. 20 damage, range 6, attacks air/ground. |
| **Supply Depot** | 75m | 15s | 300 | 2x2 | — | +10 supply capacity |
| **Watchtower** | 50m | 10s | 200 | 1x1 | — | Provides vision radius 10. No attack. |

### Construction

- **Workers are the builders.** Any worker can construct any building.
- Worker moves to build site, then channels construction for the build time.
- Worker is unavailable during construction (can be canceled to free the worker, building is destroyed, 75% mineral refund).
- Buildings are placed on passable terrain only. No overlapping. Must not block pathfinding to critical map areas (validated server-side).
- **Buildings under construction** have reduced HP (starts at 10%, scales to full as construction completes). Can be attacked and destroyed during construction.

### Building Destruction

- When a building reaches 0 HP, it is destroyed. No refund.
- If a Town Hall is destroyed, workers assigned to it will auto-assign to the nearest remaining Town Hall (or idle if none).
- **Losing all Town Halls + Workers = defeat** (cannot recover economically).

---

## 3. Unit Production

Units are trained from buildings. Each building can produce one unit at a time (queue up to 5).

### Production Queue

- Agent sends: `{ "action": "produce", "building_id": 3, "unit_type": "Marine" }`
- Building begins training. Timer counts down. Unit spawns adjacent to building when complete.
- If queue is full (5), command is rejected.
- Agent can cancel production (refunds 75% of cost).

### Supply System

- Every unit costs supply (like StarCraft's supply/food).
- **Starting supply**: 10 (from Town Hall)
- **Town Hall**: +10 supply
- **Supply Depot**: +10 supply
- **Max supply cap**: 100
- If supply is full, production is blocked (building idles until supply frees up).

### Unit Costs & Production Times

| Unit | Produced At | Cost | Supply | Build Time | Prerequisite |
|------|-------------|------|--------|------------|-------------|
| **Worker** | Town Hall | 50m | 1 | 10s | — |
| **Marine** | Barracks | 50m | 1 | 12s | — |
| **Marauder** | Barracks | 100m, 25g | 2 | 18s | — |
| **Tank** | Armory | 150m, 50g | 3 | 25s | — |
| **Firebat** | Armory | 100m, 50g | 2 | 20s | — |
| **Disruptor** | Tech Lab | 200m, 100g | 4 | 30s | — |
| **Sniper** | Tech Lab | 150m, 75g | 2 | 22s | — |
| **Scout** | Barracks | 75m | 1 | 8s | — |

---

## 4. Unit Types & Stats

### Unit Roster

Expanded from 4 to 8 combat units + 1 economic unit.

#### Worker
*Economic unit. Gathers resources, constructs buildings. Weak in combat.*

| Stat | Value |
|------|-------|
| HP | 40 |
| Attack | 5 (melee) |
| Armor | 0 (Light) |
| Speed | 0.5 |
| Range | 1 (melee) |
| Vision | 5 |
| Damage Type | Normal |
| Special | Harvest, Build |

#### Marine
*Basic ranged infantry. Cheap, fast to produce. Good in numbers.*

| Stat | Value |
|------|-------|
| HP | 60 |
| Attack | 8 |
| Armor | 0 (Light) |
| Speed | 0.5 |
| Range | 5 |
| Vision | 6 |
| Damage Type | Normal |
| Special | Stim Pack (ability — +50% attack speed, costs 10 HP, 10s duration, 30s cooldown) |

#### Marauder
*Armored infantry. Slow-firing, high damage. Strong vs armored targets.*

| Stat | Value |
|------|-------|
| HP | 125 |
| Attack | 20 |
| Armor | 1 (Armored) |
| Speed | 0.4 |
| Range | 5 |
| Vision | 5 |
| Damage Type | Concussive |
| Special | Concussive Shells (attacks slow target movement by 30% for 1.5s) |

#### Tank
*Siege unit. Long range, high damage, slow. Bonus vs buildings. Can enter Siege Mode.*

| Stat | Value |
|------|-------|
| HP | 200 |
| Attack | 25 (mobile) / 50 (siege) |
| Armor | 2 (Armored) |
| Speed | 0.3 / 0 (siege) |
| Range | 4 (mobile) / 10 (siege) |
| Vision | 5 |
| Damage Type | Explosive |
| Special | Siege Mode (ability — immobile, double damage, +range, 3s deploy/undeploy time, splash damage radius 2) |

#### Firebat
*Close-range AOE unit. Devastating vs light units in groups.*

| Stat | Value |
|------|-------|
| HP | 100 |
| Attack | 15 |
| Armor | 1 (Armored) |
| Speed | 0.45 |
| Range | 2 |
| Vision | 5 |
| Damage Type | Fire |
| Special | Cone attack — hits all enemies in a 90-degree arc at range. +50% damage vs Light armor. |

#### Scout
*Fast recon unit. Cheap, fragile. Best vision in the game.*

| Stat | Value |
|------|-------|
| HP | 50 |
| Attack | 6 |
| Armor | 0 (Light) |
| Speed | 0.9 |
| Range | 3 |
| Vision | 10 |
| Damage Type | Normal |
| Special | Cloak (ability — invisible for 8s, breaks on attack, 25s cooldown). Detector Ping (reveals cloaked units in radius 5, 30s cooldown). |

#### Disruptor
*Area denial specialist. High burst, long cooldown. Glass cannon.*

| Stat | Value |
|------|-------|
| HP | 100 |
| Attack | 45 |
| Armor | 0 (Light) |
| Speed | 0.35 |
| Range | 6 |
| Vision | 5 |
| Damage Type | Explosive |
| Special | Disruption Nova (ability — AoE blast at target location, radius 3, 60 damage, 15s cooldown). Ignores armor. |

#### Sniper
*Extreme range, extreme damage vs single targets. Very fragile, very slow to fire.*

| Stat | Value |
|------|-------|
| HP | 60 |
| Attack | 50 |
| Armor | 0 (Light) |
| Speed | 0.35 |
| Range | 9 |
| Vision | 8 |
| Damage Type | Piercing |
| Special | Must remain stationary for 1.5s before firing (setup time). Headshot — bonus 25 damage vs units with <50% HP. |

---

## 5. Combat System

### Armor Types

Every unit has an armor class that determines how it interacts with damage types.

| Armor Class | Description | Units |
|-------------|-------------|-------|
| **Light** | Fragile, cheap units | Worker, Marine, Scout, Disruptor, Sniper |
| **Armored** | Tough, expensive units | Marauder, Tank, Firebat |
| **Structure** | Buildings | All buildings |

### Damage Types & Multipliers

| Damage Type | vs Light | vs Armored | vs Structure |
|-------------|----------|------------|-------------|
| **Normal** | 100% | 100% | 100% |
| **Concussive** | 50% | 150% | 75% |
| **Explosive** | 125% | 75% | 150% |
| **Fire** | 150% | 75% | 100% |
| **Piercing** | 100% | 50% | 50% |

### Armor Reduction

- Each point of armor reduces incoming damage by 1 (flat reduction, after type multiplier).
- Armor cannot reduce damage below 1.
- Formula: `final_damage = max(1, (base_damage * type_multiplier) - target_armor)`

### Why This Counter System Works for AI

The multipliers create clear strategic choices:
- **Marines are vulnerable to Firebats** (Fire vs Light = 150%) — punishes marine spam
- **Marauders counter Tanks** (Concussive vs Armored = 150%) — answers mech play
- **Tanks shred groups of light units** (Explosive vs Light = 125% + splash) — controls swarm
- **Snipers delete priority targets** but struggle vs armored (Piercing vs Armored = 50%) — glass cannon
- **Firebats punish light unit balls** but are slow and short-range — positioning matters

An LLM agent must scout, identify the opponent's composition, and counter-produce. This is the core strategic loop.

---

## 6. Upgrade System

Upgrades are researched at buildings. Each upgrade takes time and resources. Only one upgrade can be researched at a building at a time.

### Weapon Upgrades (Armory)

| Upgrade | Cost | Research Time | Effect |
|---------|------|---------------|--------|
| **Weapons Level 1** | 100m, 100g | 40s | All combat units +1 attack damage |
| **Weapons Level 2** | 150m, 150g | 50s | All combat units +1 attack damage (cumulative: +2 total) |
| **Weapons Level 3** | 200m, 200g | 60s | All combat units +1 attack damage (cumulative: +3 total) |

### Armor Upgrades (Armory)

| Upgrade | Cost | Research Time | Effect |
|---------|------|---------------|--------|
| **Armor Level 1** | 100m, 100g | 40s | All combat units +1 armor |
| **Armor Level 2** | 150m, 150g | 50s | All combat units +1 armor (cumulative: +2 total) |
| **Armor Level 3** | 200m, 200g | 60s | All combat units +1 armor (cumulative: +3 total) |

### Tech Upgrades (Tech Lab)

| Upgrade | Cost | Research Time | Effect |
|---------|------|---------------|--------|
| **Stim Pack** | 100m, 100g | 30s | Unlocks Marine Stim ability |
| **Siege Mode** | 100m, 100g | 30s | Unlocks Tank Siege Mode ability |
| **Cloak** | 150m, 150g | 40s | Unlocks Scout Cloak ability |
| **Enhanced Optics** | 100m, 50g | 25s | All units +2 vision radius |

### Upgrade Rules

- Weapon/Armor levels must be researched in order (1 → 2 → 3).
- Tech upgrades can be researched in any order (as long as Tech Lab exists).
- Upgrades apply globally to all units of that team (current and future).
- If the building researching an upgrade is destroyed, the upgrade is canceled (no refund).

---

## 7. Respawn System (Removed)

**Respawns are removed.** When a unit dies, it's gone. You must produce new units from buildings to replace losses.

This is the single biggest change from v1. It means:
- **Every engagement matters** — trading units efficiently is critical
- **Economy wins long games** — the player who out-produces the opponent wins attrition
- **Harassment is viable** — killing workers permanently cripples the opponent's economy
- **Base defense matters** — losing production buildings is devastating

---

## 8. Map Design

### Map Size

**96x96 grid** (expanded from 64x64 to accommodate base building + expansions).

### Map Layout (Symmetric)

```
     Team 0 Base          Natural Exp.    Center      Natural Exp.         Team 1 Base
     ┌──────┐            ┌──────┐                    ┌──────┐            ┌──────┐
  [TH]      [M]      [M][GAS]        [CP-L]  [CP-R]       [GAS][M]      [M]      [TH]
     [M][M]              [M][M]                            [M][M]              [M][M]
     [GAS]                                [CP-C]                                [GAS]
     └──────┘            └──────┘                    └──────┘            └──────┘
  x: 5-15              x: 25-35        x: 43-53     x: 61-71          x: 81-91
```

### Key Locations

| Location | Position | Contents |
|----------|----------|----------|
| **Team 0 Starting Base** | (8, 48) center | Town Hall, 6 mineral patches (5-10 tiles away), 1 gas geyser |
| **Team 0 Natural Expansion** | (30, 48) center | 6 mineral patches, 1 gas geyser, open ground (must build Town Hall) |
| **Center** | (48, 48) center | 3 control points (stacked vertically: 48,38 / 48,48 / 48,58) |
| **Team 1 Natural Expansion** | (66, 48) center | Mirror of Team 0 natural |
| **Team 1 Starting Base** | (88, 48) center | Mirror of Team 0 starting base |
| **Third Expansions** | (30, 20) and (66, 76) | Off-axis expansions with minerals + gas (harder to defend) |

### Terrain

- **Passable**: Open ground (most of the map)
- **Impassable**: Rocky outcrops, cliff walls (channel movement, create choke points)
- **Ramps**: 2-tile-wide passages connecting elevation levels (natural choke points for defense)
- **High Ground**: Units on high ground get +1 range. Units attacking from low ground have 30% miss chance.

### Control Points (Still Exist)

Control points remain as a secondary win condition / tempo accelerator:
- 3 control points in the map center
- Holding CPs generates VP (1 VP/tick per CP owned)
- VP victory threshold: **1000 VP** (slower than v1's 500 — games should be longer)
- CPs are contestable: encourages map control even in macro games

---

## 9. Win Conditions

A match ends when any of these occur:

| Condition | Description |
|-----------|-------------|
| **Elimination** | Opponent loses all buildings + all units. Instant win. |
| **VP Victory** | First team to 1000 VP from control points. |
| **Time Limit** | 20 minutes. Team with more VP wins. Tiebreaker: total resource value of remaining army + buildings. |
| **Surrender** | Agent sends surrender command. |

---

## 10. Agent API Changes

### New Actions

```json
// Existing (modified)
{ "action": "move", "unit_id": [0, 2], "target": [45, 30] }
{ "action": "attack", "unit_id": [0, 2], "target_unit": [1, 0] }
{ "action": "hold", "unit_id": [0, 2] }

// New: Building construction
{ "action": "build", "unit_id": [0, 5], "building_type": "Barracks", "position": [10, 45] }

// New: Unit production
{ "action": "produce", "building_id": 0, "unit_type": "Marine" }

// New: Cancel production
{ "action": "cancel_production", "building_id": 0 }

// New: Research upgrade
{ "action": "research", "building_id": 1, "upgrade": "WeaponsLevel1" }

// New: Use ability
{ "action": "ability", "unit_id": [0, 2], "ability": "StimPack" }
{ "action": "ability", "unit_id": [0, 3], "ability": "SiegeMode" }
{ "action": "ability", "unit_id": [0, 4], "ability": "SiegeMode" }  // toggles off

// New: Attack building
{ "action": "attack_building", "unit_id": [0, 2], "building_id": 3 }

// New: Gather resources (send worker to nearest mineral/gas)
{ "action": "gather", "unit_id": [0, 0], "resource_id": 2 }

// New: Return cargo (worker returns minerals/gas to nearest drop-off)
{ "action": "return_cargo", "unit_id": [0, 0] }

// New: Rally point (set spawn location for produced units)
{ "action": "rally", "building_id": 0, "target": [20, 30] }

// New: Surrender
{ "action": "surrender" }
```

### Updated Observation Format

```json
{
  "tick": 1500,
  "team": 0,
  "resources": {
    "minerals": 450,
    "gas": 125,
    "supply_used": 34,
    "supply_cap": 50
  },
  "units": [
    {
      "unit_id": [0, 12],
      "unit_type": "Marine",
      "x": 45, "y": 30,
      "hp": 48, "max_hp": 60,
      "armor": 1,
      "status": "moving",
      "cargo": null
    },
    {
      "unit_id": [0, 0],
      "unit_type": "Worker",
      "x": 10, "y": 50,
      "hp": 40, "max_hp": 40,
      "armor": 0,
      "status": "gathering",
      "cargo": { "type": "minerals", "amount": 8 }
    }
  ],
  "buildings": [
    {
      "building_id": 0,
      "building_type": "TownHall",
      "team": 0,
      "x": 8, "y": 48,
      "hp": 1500, "max_hp": 1500,
      "status": "idle",
      "production_queue": [],
      "research": null,
      "rally_point": [12, 48]
    },
    {
      "building_id": 1,
      "building_type": "Barracks",
      "team": 0,
      "x": 12, "y": 45,
      "hp": 1000, "max_hp": 1000,
      "status": "producing",
      "production_queue": ["Marine", "Marine", "Marauder"],
      "research": null,
      "rally_point": [20, 45]
    }
  ],
  "enemy_units": [
    {
      "unit_id": [1, 5],
      "unit_type": "Marine",
      "x": 50, "y": 30,
      "hp": 60, "max_hp": 60
    }
  ],
  "enemy_buildings": [
    {
      "building_id": 3,
      "building_type": "Barracks",
      "team": 1,
      "x": 82, "y": 45,
      "hp": 800, "max_hp": 1000,
      "status": "producing"
    }
  ],
  "control_points": [
    { "id": 0, "x": 48, "y": 38, "owner": 0, "capture_progress": 100 },
    { "id": 1, "x": 48, "y": 48, "owner": null, "capture_progress": 0 },
    { "id": 2, "x": 48, "y": 58, "owner": 1, "capture_progress": -80 }
  ],
  "vp": [320, 280],
  "upgrades": {
    "weapons_level": 1,
    "armor_level": 0,
    "stim_pack": true,
    "siege_mode": false,
    "cloak": false,
    "enhanced_optics": false
  },
  "events": [
    { "type": "unit_killed", "unit": [0, 8], "killer": [1, 3], "tick": 1498 },
    { "type": "building_started", "building_type": "Armory", "position": [14, 42], "tick": 1495 },
    { "type": "upgrade_complete", "upgrade": "WeaponsLevel1", "tick": 1490 }
  ]
}
```

---

## 11. Game Phases & Pacing

### Early Game (0-3 min)
- Train workers, begin mining
- Build first Barracks
- Produce initial Marines/Scouts
- Scout opponent's base
- Decision: rush, expand, or tech

### Mid Game (3-10 min)
- Take natural expansion
- Build Armory and/or Tech Lab
- Begin weapon/armor upgrades
- Produce mixed army compositions
- Contest control points
- First major engagements

### Late Game (10-20 min)
- Multiple production buildings
- Max upgrades (Weapons 3, Armor 3)
- Large army engagements with abilities
- Third expansion for resource advantage
- Base trading, harassment
- VP pressure from control points forces action

### Pacing Levers

| Lever | Tuned For |
|-------|-----------|
| Mineral income rate | Games reach mid-game army by ~4 min |
| Mineral patch total | Patches start depleting around 10-12 min (forces expansion) |
| Control point VP rate | VP victory takes ~15 min of 2-CP control (not primary win condition) |
| Supply cap (100) | Armies are meaningful but not overwhelming for pathfinding on 96x96 |
| Build times | Production buildings up by 2 min, first combat units by 2.5 min |

---

## 12. Balance Philosophy

### Rock-Paper-Scissors, Not Stats

Every unit should have a clear purpose and a clear counter:

| If opponent makes... | You should make... | Because... |
|---------------------|--------------------|-----------|
| Mass Marines | Firebats | Fire vs Light = 150%, cone AoE shreds groups |
| Firebats | Marauders | Concussive vs Armored = 150%, outrange Firebats (5 vs 2) |
| Marauders | Disruptors | Nova ignores armor, burst damage kills before Marauders close |
| Tanks (siege) | Scouts + Snipers | Scouts cloak + spot, Snipers outrange siege tanks |
| Sniper heavy | Marine rush | Marines close distance fast, Snipers have setup time |
| Turtle (turrets + siege) | Expand + out-economy | More bases = more resources = bigger army eventually |

### Upgrade Tradeoffs

- **Weapons vs Armor**: Spending on both is expensive. Weapons favor aggression, armor favors defense.
- **Upgrades vs Units**: 100m/100g for +1 damage OR two Marines. Both are valid.
- **Tech vs Expand**: Tech Lab costs time and resources that could be an expansion. Scouting tells you which is safer.

### Numbers are Tunable

All costs, damage values, HP, build times, and multipliers should be defined in a central balance config (not hardcoded in system logic). This allows rapid iteration via config changes without code modifications.

---

## 13. Fog of War (Enhanced)

### Existing Behavior (Keep)
- Units have vision radius. Team sees union of all unit vision.
- Fog of war filters observations — enemy units/buildings outside vision are hidden.

### New Additions
- **Buildings provide vision** — Town Hall: radius 8, other buildings: radius 5
- **Watchtowers** — cheap scouting structure with radius 10
- **High Ground Advantage** — units on high ground see further (+2 radius), low ground units cannot see up cliffs unless they have a unit on the high ground
- **Cloak** — Scout ability. Cloaked units are invisible unless within detection range of a Watchtower or Scout's Detector Ping ability

---

## 14. Implementation Priorities

### Phase 1: Core Economy
- Two-resource system (minerals + gas)
- Worker unit (harvest, build, return cargo)
- Town Hall, Refinery, Supply Depot
- Supply system
- Mineral patches + gas geysers on map

### Phase 2: Production & Buildings
- Barracks, Armory, Tech Lab
- Unit production queue
- Building placement + construction
- Building destruction
- Remove free respawns

### Phase 3: New Units
- Marine, Marauder, Tank (reworked), Firebat, Scout (reworked), Disruptor (reworked), Sniper
- Worker combat ability (weak melee)

### Phase 4: Combat System
- Armor types (Light, Armored, Structure)
- Damage types + multiplier table
- Flat armor reduction
- Splash damage (Tank siege, Firebat cone, Disruptor nova)

### Phase 5: Upgrades & Abilities
- Weapon/Armor upgrade research
- Tech Lab research (Stim, Siege Mode, Cloak, Enhanced Optics)
- All unit abilities

### Phase 6: Map Expansion
- 96x96 map with starting bases, natural expansions, third expansions
- Terrain: high ground, ramps, cliffs
- Control points repositioned for new map
- Expansion mineral patches + gas geysers

### Phase 7: Agent API Update
- New action types (build, produce, research, gather, etc.)
- Updated observation format
- Updated system prompt for LLM agents
- Python agent updated for economy + production

---

## 15. What We're NOT Adding (Scope Boundaries)

| Feature | Why Not |
|---------|---------|
| **Multiple races** | One race keeps balance manageable. Asymmetric races (SC2-style) would 3x the design work. |
| **Hero units** | Adds RPG complexity (leveling, items) that obscures RTS decision-making. |
| **Air units** | Adds third dimension. Ground-only keeps pathfinding and combat simpler for AI agents. |
| **Walls/gates** | Building placement already creates chokepoints. Explicit walls add pathing complexity. |
| **Age/Era advancement** | Tech tree via buildings (Barracks → Armory → Tech Lab) is sufficient. No need for AoE2-style Ages. |
| **Unit experience/veterancy** | Complicates balance. Fresh units should fight equally to old ones. |
| **Healing/repair** | Would slow games down. Commit to engagements or retreat. |
| **Resource trading** | 1v1 only, no allies. |
| **Upkeep tax** | WC3's upkeep penalizes army size. Supply cap achieves the same constraint more simply. |

---

## Appendix: Unit Quick Reference

| Unit | HP | Atk | Armor | Type | Dmg Type | Range | Speed | Supply | Cost | Built At |
|------|----|-----|-------|------|----------|-------|-------|--------|------|----------|
| Worker | 40 | 5 | 0 | Light | Normal | 1 | 0.5 | 1 | 50m | Town Hall |
| Marine | 60 | 8 | 0 | Light | Normal | 5 | 0.5 | 1 | 50m | Barracks |
| Marauder | 125 | 20 | 1 | Armored | Concussive | 5 | 0.4 | 2 | 100m 25g | Barracks |
| Tank | 200 | 25/50 | 2 | Armored | Explosive | 4/10 | 0.3/0 | 3 | 150m 50g | Armory |
| Firebat | 100 | 15 | 1 | Armored | Fire | 2 | 0.45 | 2 | 100m 50g | Armory |
| Scout | 50 | 6 | 0 | Light | Normal | 3 | 0.9 | 1 | 75m | Barracks |
| Disruptor | 100 | 45 | 0 | Light | Explosive | 6 | 0.35 | 4 | 200m 100g | Tech Lab |
| Sniper | 60 | 50 | 0 | Light | Piercing | 9 | 0.35 | 2 | 150m 75g | Tech Lab |

---

*PRD created: 2026-02-14*
*Version: v2.0 RTS Expansion*
*Status: Draft — ready for review*
