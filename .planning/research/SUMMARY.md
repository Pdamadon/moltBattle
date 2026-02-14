# Project Research Summary

**Project:** MoltBots Battleground v2.0 RTS Expansion
**Domain:** AI-first RTS game expansion (economy, buildings, production)
**Researched:** 2026-02-14
**Confidence:** HIGH

## Executive Summary

MoltBots v2.0 adds full RTS economy and production mechanics to an existing tactical battleground with proven deterministic simulation. Research confirms the existing stack (bevy_ecs 0.18, fixed-point math, pathfinding 4.14) is sufficient with targeted additions: cordic for splash damage trigonometry, hierarchical_pathfinding for 96x96 dynamic obstacles, and data-driven balance configuration. The expansion builds on a solid foundation but introduces three critical integration risks.

The recommended approach follows StarCraft 2 and Age of Empires patterns: worker auto-harvest, mineral saturation model (2 workers/patch optimal), finite minerals forcing expansion, and hard damage-type counters (150% multipliers) creating clear scouting rewards. Buildings scale from 10% to 100% HP during construction (attackable mid-build), production queues cap at depth 5 (not infinite), and supply caps at 100 to prevent snowballing. This AI-friendly design emphasizes discrete decision points over continuous micro, with qualitative upgrades (Stim Pack unlocks new behavior) over invisible percentage bonuses.

The three critical failure modes are pathfinding performance cliff (96x96 with dynamic buildings can blow 10Hz tick budget), production queue non-deterministic ordering (supply cap edge cases cause desync), and balance dead-on-arrival (if rush timing is too fast, economy never matters). All three are preventable through early budget testing with realistic scale (100 units, 30 buildings, 96x96 map) and deterministic command processing (sort by building ID before resolving production). Rush timing must be playtested before building all features to ensure expand/tech/rush strategies are all viable.

## Key Findings

### Recommended Stack

The existing stack requires only two additions plus optional optimization. **Core decision: no major rewrites needed.** bevy_ecs 0.18 handles 390 entities (200 units + 40 buildings + 150 resources) well below its 10,000+ entity capacity. Fixed-point math (I20F12 positions, I16F16 combat) maintains determinism. Pathfinding 4.14 stays for single-unit paths, supplemented by hierarchical_pathfinding 0.5 for long-range navigation on 96x96 maps with dynamic building obstacles.

**Required additions:**
- **cordic 0.1.5**: Fixed-point trigonometry for splash damage (Firebat cone attack, Tank siege AoE). Integrates directly with fixed crate's I20F12/I16F16 types. Deterministic CORDIC algorithm provides sin, cos, atan2 needed for angle calculations.
- **hierarchical_pathfinding 0.5**: Handles 96x96 grid with dynamic obstacles (buildings placed/destroyed). Uses chunk-based caching with tiles_changed() API for efficient updates when buildings modify the grid. 10-50x speedup vs naive A* on large maps.

**Optional optimization (defer until profiling shows need):**
- **bevy_spatial 0.10**: Spatial indexing for proximity queries (splash damage, harvesting). Not needed at 200 units (spatial trees shine at 1000+ entities). Add only if splash damage queries exceed 5% of tick budget.

**Critical version requirements:** Exact version pinning (bevy_ecs =0.18.0, fixed =1.30.0) preserves determinism. New additions use caret versions initially, lock after determinism validated.

### Expected Features

Research identified 29 table stakes features (users expect from RTS economy systems), 9 differentiators (what sets MoltBots apart), and 13 anti-features (explicitly avoid). The expansion builds a complete RTS loop: gather resources, build structures, produce units, research upgrades, expand to new bases.

**Must have (table stakes):**
- Worker auto-harvest (move to mineral, harvest when adjacent, auto-return when full)
- Mineral saturation model (2 workers/patch optimal, 3 workers saturated per SC2 standard)
- Gas geyser + Refinery (two-resource economy: minerals common, gas advanced)
- Production queue depth 5 (enough for planning cycles, not infinite spam)
- Supply cap 100 (strategic army size limit, forces economy vs army choice)
- Building placement validation (server-side footprint checks, no overlap)
- Construction channeling (worker builds over time, building scales 10-100% HP)
- Tech prerequisites (Barracks → Armory → Tech Lab linear progression)
- Flat armor reduction (armor subtracts from damage post-multipliers, min damage 1)
- 3-level upgrades (Weapons +1/+2/+3, Armor +1/+2/+3)
- Cancel with 75% refund (allows strategic pivoting)
- Rally points (produced units auto-move to set location)

**Should have (differentiators):**
- Finite minerals (1500 per patch, forces expansion for map control tension)
- Hard counters via damage types (Fire vs Light = 150%, Concussive vs Armored = 150%)
- High ground advantage (+1 range, 30% miss chance attacking uphill)
- Qualitative ability upgrades (Stim Pack changes unit function, not just +5% stats)
- Splash damage with friendly fire (Tank siege mode hits allies, positioning matters)
- Supply destruction (losing Supply Depots reduces cap, forces unit death if over-cap)
- Watchtowers (cheap static vision, AI-friendly scouting alternative)

**Defer (v2+):**
- Air units (adds third dimension, doubles AI threat assessment complexity)
- Unit veterancy/leveling (snowball mechanic, state complexity)
- Resource trading/markets (AI must predict exchange rates)

**Anti-features (explicitly avoid):**
- Auto-reseed mechanics (AoE2 farms create hidden resource drain)
- Percentage-based upgrades (hard for AI to reason about ROI)
- Micro-dependent abilities (frame-perfect timing not AI-friendly)
- Over-complex counter systems (WC3's 7x6 armor/attack table too overwhelming)

### Architecture Approach

The RTS expansion integrates into bevy_ecs architecture through component mirroring (Building mirrors Unit structure), explicit system ordering (17 systems with .after() chains maintain determinism), and dynamic obstacle tracking (GameMap.buildings Vec updated on placement/destruction). The existing 64x64 map expands to 96x96 with terrain types (Passable, Impassable, HighGround) and elevation grid for high ground mechanics.

**Major components:**
1. **Worker economy system** (harvest_system, return_cargo_system, mineral_depletion_system): Workers query MineralPatch/GasGeyser entities, harvest when adjacent, auto-return to Town Hall, deposit to TeamResources. State machine: Idle → MovingToResource → Harvesting → ReturningCargo → repeat.

2. **Building construction system** (build_system, UnderConstruction component): Buildings exist immediately on placement with UnderConstruction component. HP scales 10% to 100% over build time (attackable during construction). Worker entity referenced in UnderConstruction, freed on completion/cancel. GameMap.place_building() marks footprint cells as occupied for pathfinding.

3. **Production system** (produce_system, ProductionQueue component): Per-building production queue (VecDeque for deterministic ordering), max depth 5. Units spawn adjacent to building when complete, auto-rally if set. Supply checked BEFORE starting production (blocks if insufficient, resumes when freed). Deterministic processing: sort buildings by ID before iterating.

4. **Upgrade system** (research_system, TeamUpgrades resource): ResearchInProgress component on buildings tracks active research. Completion applies to TeamUpgrades resource (global per team). Combat system queries TeamUpgrades to apply damage/armor bonuses. Queue depth 1 per building (forces prioritization).

5. **Dynamic pathfinding** (path_invalidation_system + hierarchical_pathfinding): GameMap.buildings Vec tracks occupied cells. When building placed, path_invalidation_system recalculates MovementTarget paths crossing new footprint. hierarchical_pathfinding handles 96x96 with chunk-based caching (tiles_changed() API updates affected chunks only).

**System ordering (17 systems):** fog_system → harvest_system → return_cargo_system → mineral_depletion_system → build_system → produce_system → research_system → supply_system → path_invalidation_system → movement_system → combat_system → death_system → capture_system → vp_generation_system → buff_tick_system → cooldown_tick_system → win_check_system. Explicit .after() chains ensure deterministic execution (no scheduling ambiguities).

**Protocol expansion:** 7 new ClientMessage variants (Build, Produce, Research, Gather, Rally, AttackBuilding, CancelConstruction). Observe format adds resources (minerals/gas/supply), buildings (own + enemy in vision), mineral_patches, gas_geysers, upgrades. Own buildings always visible, enemy buildings show limited info (type, HP, "busy" status, no queue details).

**Data-driven balance:** BalanceConfig resource loaded from RON file at startup. Contains UnitBalanceData (HP, damage, armor, costs, build times), BuildingBalanceData (HP, footprint, supply provided), DamageMultiplierTable (5 damage types × 3 armor classes = 15 cells). Enables balance iteration without recompilation.

### Critical Pitfalls

Research identified 20 pitfalls (8 critical, 7 moderate, 5 minor) specific to adding RTS mechanics to existing deterministic simulation. Top 5 require Phase 0-1 mitigation or face expensive rewrites.

1. **Pathfinding performance cliff** (Phase 1, HIGH recovery cost): A* works on 64x64 with 10 units but 96x96 + 100 units + 30 building obstacles can blow 10Hz tick budget. Prevention: Budget pathfinding at 50ms (half tick budget), test with realistic scale (100 units all pathfinding), use hierarchical_pathfinding with chunk caching, spatial partitioning for obstacle queries. Cap pathfinding work at 20 requests/tick, defer rest to next tick. Measure early or face algorithmic rewrite.

2. **Production queue non-deterministic ordering** (Phase 2, MEDIUM recovery cost): Multiple buildings complete production same tick at supply cap edge case. Which spawns first depends on ECS query order (non-deterministic). Replays desync. Prevention: Sort buildings by ID before processing production. Use BTreeMap (not HashMap) for deterministic iteration. Test supply cap edge cases explicitly (Barracks ID=0 and Armory ID=1 both complete at 49/50 supply → lower ID wins).

3. **Building placement validation order breaks determinism** (Phase 2, MEDIUM recovery cost): Two agents build overlapping buildings same tick. Validation order depends on network timing (non-deterministic). Prevention: Buffer all commands for tick, sort by (team_id, agent_id), validate in deterministic order. Separate command collection (non-deterministic external) from simulation (deterministic internal). Matches existing v1.0 architecture.

4. **Balance dead-on-arrival** (Phase 1-2, MEDIUM recovery cost): Rush timing too fast (6-Marine rush at 90s, defender has 4 workers and no army). Games end before economy/tech matter, strategic depth collapses. Prevention: Playtest rush scenarios BEFORE implementing all features. Test "6-Marine rush vs naked expand" balance. Reference SC2 timings (rush at 3:00, defender has 12 workers + 4 Marines). Adjust build times, starting resources, map size. Iterative balance testing weekly. Don't launch until rush/expand/tech all viable.

5. **Replay v2.0 incompatible with v1.0 format** (Phase 0, CRITICAL recovery cost): v2.0 adds new action types (Build, Produce, Research) unknown to v1.0 engine. Old replays can't be played in v2.0, new replays can't be played in v1.0. Prevention: Version replay format explicitly (format_version: 2, sim_version: (2,0,0)). Keep v1.0 sim code available via feature flag. Provide migration tool. Test replay compatibility in CI. Must decide before implementing RTS features (can't recover v1.0 replays after format changed).

## Implications for Roadmap

Based on architecture dependencies and pitfall analysis, recommend 4-phase structure with MVP at Phase 2, full feature set at Phase 4.

### Phase 1: Economy Foundation
**Rationale:** Economy is prerequisite for all RTS features. Without resources, can't build buildings or produce units. Worker auto-harvest and mineral saturation create the core economic loop agents must manage.

**Delivers:** Workers harvest minerals/gas, Town Hall resource drop-off, mineral patches (finite 1500), gas geysers + Refinery, supply cap system (100 max), TeamResources tracking.

**Addresses (from FEATURES.md):**
- Worker auto-harvest (table stakes)
- Mineral saturation model (table stakes)
- Gas geyser + Refinery (table stakes)
- Supply cap system (table stakes)
- Finite minerals forcing expansion (differentiator)

**Avoids (from PITFALLS.md):**
- Balance DOA: Test rush timing after economy MVP (can workers reach saturation in reasonable time?)
- Resource counter overflow: Use u32 for minerals/gas (not u16)

**Research flag:** Standard RTS patterns (SC2 worker harvesting well-documented), skip research-phase.

### Phase 2: Buildings & Production (MVP)
**Rationale:** Buildings convert economy into army. This completes the core RTS loop: gather → build → produce → attack. MVP milestone when Barracks can produce Marines.

**Delivers:** Building placement validation, construction channeling (10-100% HP scaling), Barracks/Town Hall/Supply Depot buildings, production queue (depth 5), rally points, Marine/Marauder units.

**Implements (from ARCHITECTURE.md):**
- Building component structure (mirrors Unit)
- ProductionQueue component (per-building state)
- produce_system with deterministic ordering
- GameMap.place_building() dynamic obstacles
- path_invalidation_system

**Avoids (from PITFALLS.md):**
- Production queue non-determinism: Sort buildings by ID before processing
- Building placement order: Buffer commands, sort by (team_id, agent_id)
- Pathfinding performance: Budget test with 30 buildings + 100 units

**Research flag:** Needs deeper research on building placement edge cases (overlapping footprints, blocking paths).

### Phase 3: Combat Depth & Map Expansion
**Rationale:** Counter-system creates composition strategy. Larger map enables expansion gameplay. High ground adds positional tactics.

**Delivers:** Armor types (Light/Armored/Structure), damage types (Normal/Concussive/Explosive/Fire/Piercing), damage multiplier table (15 cells), flat armor reduction, 96x96 map, terrain elevation, high ground advantage (+1 range, 30% miss), all 9 unit types (Marine, Marauder, Tank, Firebat, Disruptor, Sniper, Scout, Worker, plus existing units).

**Uses (from STACK.md):**
- cordic 0.1.5 for splash damage angle calculations (Firebat cone)
- hierarchical_pathfinding 0.5 for 96x96 navigation
- BalanceConfig RON file for damage multipliers

**Avoids (from PITFALLS.md):**
- Map expansion memory blowout: Use reference-counted fog cells, incremental updates
- High ground vision through cliffs: Add line-of-sight raycasting

**Research flag:** Needs research on splash damage geometry (cone AoE calculations) and elevation-based vision.

### Phase 4: Upgrades & Advanced Features
**Rationale:** Upgrades add strategic progression. Advanced buildings (Armory, Tech Lab) unlock tech paths. Abilities differentiate unit usage.

**Delivers:** Armory/Tech Lab buildings, upgrade research system, TeamUpgrades resource, 10 upgrades (Weapons 1/2/3, Armor 1/2/3, Stim, Siege Mode, Cloak, Enhanced Optics), Turret/Watchtower buildings, splash damage (Tank siege, Firebat cone), friendly fire.

**Implements (from ARCHITECTURE.md):**
- ResearchInProgress component
- research_system with queue depth 1
- Ability unlock system (Stim Pack changes attack behavior)

**Avoids (from PITFALLS.md):**
- Agent API complexity explosion: Group related commands (tiered API: Bronze 4 commands, Silver 7, Gold 13)
- Observer message blowout: Delta compression, binary serialization
- Upgrade research during building destruction: 50% refund on invested resources

**Research flag:** Standard RTS upgrade patterns, skip research-phase.

### Phase Ordering Rationale

- **Economy before production:** Can't produce units without resources to pay costs. Workers must gather minerals before Barracks can be afforded.
- **Production before combat depth:** Need basic units (Marines) to test rush timings. Combat depth (damage types, counters) validated with full unit roster.
- **Map expansion after production MVP:** 64x64 sufficient for economy testing. 96x96 needed only when expansions become gameplay element.
- **Upgrades last:** Modify existing combat/production systems (additive). Require full unit roster to test upgrade ROI (is Weapons +1 better than 2 Marines?).

**Milestone breaks:**
- **Milestone 1 (Phase 1):** Workers can harvest, economy loop functional. Playtest: "Can agent reach 12 workers by 2:00?"
- **Milestone 2 (Phase 2, MVP):** Barracks produces Marines, first full RTS loop. Playtest: "6-Marine rush vs naked expand balance."
- **Milestone 3 (Phase 3):** Full unit roster, 96x96 map, counter-system. Playtest: "All strategies viable (rush/expand/tech)?"
- **Milestone 4 (Phase 4):** Upgrades, abilities, polish. Playtest: "Upgrade timing vs additional units?"

### Research Flags

**Needs deeper research during phase planning:**
- **Phase 2:** Building placement edge cases (pathfinding validation to prevent blocking all routes, overlapping footprints, construction site collision)
- **Phase 3:** Splash damage geometry (cone AoE angle calculations, circular AoE radius checks, friendly fire targeting)

**Standard patterns (skip research-phase):**
- **Phase 1:** Worker harvesting (SC2 saturation model documented in Liquipedia, microRTS patterns)
- **Phase 2:** Production queues (SC2 queue depth 5 standard, VecDeque deterministic ordering)
- **Phase 4:** Upgrade research (linear tech tree prerequisites, global team upgrades)

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Existing stack validated at v1.0 scale. cordic/hierarchical_pathfinding well-documented with clear integration paths. Performance budgets calculable from benchmarks. |
| Features | HIGH | SC2/AoE2 patterns extensively documented (Liquipedia, Game Developer articles). Table stakes vs differentiators clear from RTS genre conventions. Anti-features validated by AI agent research (microRTS, SC2LE). |
| Architecture | HIGH | Verified against existing v1.0 codebase. Component mirroring patterns match current Unit/Health structure. System ordering extends existing 12-system chain. Protocol expansion follows v1.0 Observe format. |
| Pitfalls | HIGH | Drawn from v1.0 PITFALLS.md (determinism lessons learned) + RTS-specific research (pathfinding performance, production ordering). Balance pitfalls validated by RTS postmortems (Crossfire: Legion DOA balance). |

**Overall confidence:** HIGH

Research synthesizes official documentation (bevy_ecs, StarCraft mechanics), validated community patterns (microRTS for AI-friendly design), and project-specific learnings (v1.0 determinism requirements). Critical unknowns (pathfinding performance on 96x96, exact rush timings) testable during Phase 1-2 implementation.

### Gaps to Address

**Performance validation needed:** Pathfinding and visibility budgets are theoretical calculations from benchmarks. Must validate with realistic workload during Phase 1. Create test scenario: 100 units, 30 buildings, all units pathfinding simultaneously on 96x96 map. Measure tick time. If >80ms, optimize before Phase 2.

**Balance tuning iteration:** Rush timing estimates (6-Marine rush at 2:30) derived from SC2 scaled to MoltBots parameters. Actual timings require playtesting during Phase 2. Plan weekly balance iteration: adjust build times, starting resources, map size until rush/expand/tech all viable.

**Splash damage geometry:** Cone AoE calculations (Firebat 90-degree arc) require cordic integration testing. Verify atan2, sin, cos work with I20F12 fixed-point. Validate angle calculations match expected behavior during Phase 3.

**Agent API complexity:** Tiered API (Bronze/Silver/Gold) untested with LLM agents. Must validate during Phase 4 that additional commands improve win rates. If Bronze tier (4 commands) achieves 75% win rate and Gold tier (13 commands) only achieves 78%, complexity not justified.

## Sources

### Primary (HIGH confidence)
- **bevy_ecs 0.18 documentation** (docs.rs/bevy_ecs) — Component, Resource, System patterns verified against existing codebase
- **fixed crate 1.30 documentation** (docs.rs/fixed) — I20F12/I16F16 types, deterministic math
- **cordic 0.1.5 documentation** (docs.rs/cordic) — CordicNumber trait integration with fixed crate
- **hierarchical_pathfinding 0.5 documentation** (docs.rs/hierarchical_pathfinding) — tiles_changed() API, chunk-based caching
- **StarCraft 2 Liquipedia** (liquipedia.net/starcraft2) — Worker saturation model (2-3 workers/patch), high ground mechanics, supply cap
- **microRTS GitHub** (github.com/Farama-Foundation/MicroRTS) — AI-focused RTS design principles, simplified mechanics for agents
- **pysc2 GitHub** (github.com/google-deepmind/pysc2) — SC2 Learning Environment, economy/production patterns for AI
- **MoltBots v1.0 codebase** — Existing determinism requirements, component structure, system ordering, protocol format

### Secondary (MEDIUM confidence)
- **Game Developer: RTS Upgrades** (gamedeveloper.com) — Qualitative vs quantitative upgrade design, depth vs complexity tradeoffs
- **Game Developer: Hard Counters** (gamedeveloper.com) — Counter system philosophy, damage multiplier tables
- **Wayward Strategy: Economic Processes** (waywardstrategy.com) — Worker automation vs manual control design patterns
- **RTS Pathfinding 1 – Flowfields** (jdxdev.com) — Flow field pathfinding for many-units-one-goal scenarios
- **RTS Fog of War** (jdxdev.com) — Reference-counted visibility cells, incremental updates
- **Stardock Dev Journal: RTS Balance** (stardock.com) — Balance testing workflow, rush timing validation

### Tertiary (LOW confidence, needs validation)
- **ZetaGlest armor types** (zetaglest.github.io) — Example damage multiplier table structure
- **Various community forums** (GameDev.net, Unity forums) — RTS production queue patterns, armor type discussions (cross-validated with primary sources)

---

*Research completed: 2026-02-14*
*Ready for roadmap: yes*
