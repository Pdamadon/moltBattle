# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-14)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** v2.0 RTS Expansion — MILESTONE COMPLETE

## Current Position

Phase: 18 of 18 (Developer Experience) — COMPLETE
Plan: 2 of 2 complete
Status: MILESTONE COMPLETE
Last activity: 2026-02-16 — Phase 18 complete, v2.0 milestone finished

Progress: [██████████] 100% (of v2.0 milestone — 50/50 plans)

## Performance Metrics

**v1.0 Velocity:**
- Total plans completed: 21
- Average duration: 8.5 min
- Total execution time: 2.96 hours

**By Phase (v1.0):**

| Phase | Plans | Total  | Avg/Plan |
|-------|-------|--------|----------|
| 01    | 7     | 54m    | 7.7m     |
| 02    | 5     | 91m    | 18.2m    |
| 03    | 3     | 17m    | 5.7m     |
| 04    | 6     | 17m    | 2.8m     |

**v2.0 Velocity:**
- Total plans completed: 45
- Average duration: 4.6 min
- Total execution time: 3.54 hours

**By Phase (v2.0):**

| Phase | Plans | Total  | Avg/Plan |
|-------|-------|--------|----------|
| 08    | 4     | 16m    | 4.0m     |
| 09    | 4     | 26m    | 6.5m     |
| 10    | 4     | 27m    | 6.8m     |
| 11    | 4     | 25m    | 6.3m     |
| 12    | 6     | 35m    | 5.8m     |
| 13    | 4     | 58m    | 14.5m    |
| 14    | 3     | 13m    | 4.3m     |
| 15    | 6     | 14m    | 2.3m     |
| 16    | 4     | 9.4m   | 2.4m     |
| 17    | 3     | 18.4m  | 6.1m     |
| 18    | 2     | 7m     | 3.5m     |

**Recent Trend:**
- v2.0 execution in progress
- Plans 08-01 to 18-02: 2min, 3min, 5.5min, 5min, 2min, 6min, 5min, 13min, 6min, 7.5min, 8min, 5min, 4min, 7min, 9min, 5min, 4min, 7min, 3min, 11min, 7min, 3min, 2min, 5min, 6min, 45min, 4min, 4min, 5min, 3min, 2min, 2min, 2min, 1.5min, 1.6min, 1.5min, 2min, 2.5min, 2.9min, 7min, 6min, 5.4min, 4min, 3min
- Trend: TDD plans take longer (45min for test+implementation), standard plans 2-13min, viewer plans 1.5-3min (no logic), backend API plans 2min (simple wiring), database foundation 7min, database integration 6min, matchmaking 5.4min, docs 4min, starter bot 3min
- Phase 8 complete ✅, Phase 9 complete ✅, Phase 10 complete ✅, Phase 11 complete ✅, Phase 12 complete ✅, Phase 13 complete ✅, Phase 14 complete ✅, Phase 15 complete ✅, Phase 16 complete ✅, Phase 17 complete ✅, Phase 18 complete ✅

*Will update after each plan completion*

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Key architectural decisions from v1.0 that carry forward:

| Phase | Decision | Rationale |
|-------|----------|-----------|
| v1.0 | I20F12 for positions, I16F16 for combat | Sufficient precision, deterministic |
| v1.0 | BTreeMap/IndexMap everywhere, zero HashMap | Deterministic iteration order |
| v1.0 | bevy_ecs for simulation, tokio+axum for networking | Separation of concerns |
| v1.0 | Fog recalculated from scratch each tick | Simpler, more deterministic |
| v1.0 | A* pathfinding on integer grid | 4-directional, deterministic |
| v1.0 | Events with LOD levels (LOD0/LOD1/LOD2) | Bandwidth optimization |
| v2.0 | Single race, no air units | Keeps balance and pathfinding manageable |
| v2.0 | 96x96 map (expanded from 64x64) | Room for base building + expansions |
| v2.0 | Two resources (minerals + gas) | Gas gates advanced tech |
| v2.0 | No free respawns | Forces economy, every engagement matters |
| 08-01 | IndexMap for unit/building configs | Deterministic iteration order for replay consistency |
| 08-01 | Movement speed as thousandths (u32) | Integer precision without floats |
| 08-01 | Separate WorkerBalanceConfig from UnitBalanceConfig | Different stat structures (harvest vs combat) |
| 08-02 | Worker dual identity (UnitType + marker Component) | Enables efficient ECS queries while maintaining type identity |
| 08-02 | HarvestState uses Entity references for targets | Flexible targeting validated at runtime (Bevy pattern) |
| 08-02 | TeamResources uses I16F16 for minerals/gas | Deterministic arithmetic across platforms |
| 08-02 | MineralPatch.harvest() returns actual amount | Handles partial depletion gracefully |
| 08-03 | Single monolithic worker_ai_system | All 5 state transitions in one system avoids ordering issues |
| 08-03 | Two-tier saturation sorting | Under-optimal patches first, then by distance |
| 08-03 | depleted flag on MineralPatch | Prevents duplicate depletion events |
| 08-03 | Workers lose cargo if TownHall destroyed | No orphaned resources |
| 08-03 | Gas geysers use refinery_built boolean | Simpler filtering than separate component query |
| 08-04 | TownHall positions at (5,32) and (59,32) | Symmetric placement on 64x64 map |
| 08-04 | Workers start at UnitId index 5 | Avoids collision with 5 combat units (indices 0-4) |
| 08-04 | Economy systems run after v1.0 systems | worker_ai → depletion → reassignment, before win_check |
| 08-04 | BuildingId uses single u16 (not team+index) | Different ID convention than UnitId |
| 09-01 | BuildingType enum serde rename_all PascalCase | Matches balance.ron keys automatically |
| 09-01 | ConstructionState tracks constructor Entity | Foundation for multi-worker construction |
| 09-01 | ProductionQueue max 5 items | Standard RTS depth for strategic queue management |
| 09-01 | TownHall/Refinery dual identity preserved | Marker components for economy queries + Building component for construction |
| 09-02 | Build uses unit_id, Produce/CancelBuild use building_id | Different action targets (worker vs building) require separate validation paths |
| 09-02 | Prerequisite validation uses ECS query | Checks for any completed building of required type on team, doesn't disable on destruction |
| 09-02 | GameMap width/height made public | Enables bounds checking in validation without getter methods |
| 09-02 | spend_minerals/spend_gas return bool | True if successful, no mutation if insufficient - prevents partial deductions |
| 09-03 | Building vision_radius stored in component | Avoids BalanceConfig lookups in hot-path fog_system (runs every tick) |
| 09-03 | Under-construction buildings provide reduced vision (radius 2) | Construction site awareness without full type-based vision |
| 09-03 | HP scaling uses i64 intermediate | Prevents fixed-point overflow during construction progress updates |
| 09-04 | Fixed 50-tick default for all unit production | Unit-specific build times not yet in balance.ron, can be added later |
| 09-04 | Clockwise spiral search for adjacent spawning | Deterministic scan order ensures reproducibility |
| 09-04 | NextUnitId counters start at 11 per team | Avoids collision with initial units (5 combat + 6 workers) |
| 09-04 | Build handler extracts config before spawning | Avoids borrow checker issues by dropping references before mutation |
| 09-03 | Building vision from CENTER position | (position + footprint/2) for symmetric vision around buildings |
| 10-01 | Replaced Skirmisher with Marine | v1.0 -> v2.0 PRD unit type transition |
| 10-01 | Worker has attack stats (Atk=5, Range=1) | Weak melee fighter, combat_system already handles any unit with Health+AttackState |
| 10-01 | ArmorClass: Light vs Armored | Light (Worker/Marine/Scout/Disruptor/Sniper), Armored (Marauder/Tank/Firebat) |
| 10-01 | DamageType classification | Normal (Worker/Marine/Scout), Concussive (Marauder), Explosive (Tank/Disruptor), Fire (Firebat), Piercing (Sniper) |
| 10-01 | Removed respawn_ticks and respawn_system | v2.0: no free respawns, units despawn on death |
| 10-01 | Unit-specific build times in balance.ron | 80-300 ticks depending on unit type |
| 10-01 | Building produces field | Maps buildings to unit types they can produce for validation |
| 10-02 | MAX_SUPPLY_CAP set to 100 | Hard limit prevents unbounded army growth, standard RTS resource management |
| 10-02 | supply_used clamped when supply_cap decreases | Prevents deadlock scenario where supply_used > supply_cap blocks production forever |
| 10-02 | Permanent death (no respawns) | v2.0: units despawned on death, forces economy/production to matter |
| 10-02 | Supply freed on death | death_system frees supply before despawn to maintain accurate tracking |
| 10-03 | spawn_unit() returns Entity ID | Enables adding components post-spawn (needed for Worker economy components) |
| 10-03 | Supply blocking retries next tick | Timer stays at 0, allows automatic unblocking when supply freed |
| 10-03 | CancelProduction queue_index semantics | 0=currently producing, 1-4=queued, accounts for current_timer state |
| 10-03 | Supply NOT refunded on production cancellation | Not consumed until unit spawns, only minerals/gas refunded at 75% |
| 10-04 | Rally point can be set anywhere on map | Not restricted to walkable tiles, units pathfind as close as possible |
| 10-04 | Single-waypoint path for rally points | MovementTarget with [rally_position], units pathfind directly |
| 10-04 | Rally point only on production buildings | TownHall, Barracks, Armory, TechLab only (checked via can_produce()) |
| 11-01 | I16F16 literals via from_bits for multipliers | from_num not const, use from_bits(98304) for 1.5, from_bits(32768) for 0.5 |
| 11-01 | Armor reduction after type multiplier | Type effectiveness matters before flat reduction (Tank vs Building gets full 1.5x before armor) |
| 11-01 | Minimum 1 damage clamp | Prevents zero-damage attacks from armor stacking, ensures all attacks have impact |
| 11-01 | Structure armor on all buildings | Unified armor class for all 8 building types (no per-building variation) |
| 11-02 | Deferred splash damage application | Collect damage into Vec before applying to avoid mutable borrow conflicts |
| 11-02 | Cone detection uses dot product with cos²(45°) | Squared comparison avoids sqrt, >= includes 45-degree boundary |
| 11-02 | Stationary units default to east-facing cone | Ensures deterministic behavior for Firebat standing still |
| 11-03 | Ability components attached in spawn_unit | Match on unit_type and insert ability components after spawning base components |
| 11-03 | Single cooldown system for all abilities | One system handles all cooldown decrements, avoids ordering issues |
| 11-03 | SniperSetup tracks velocity for movement | Checks FixedVel.dx != 0 or FixedVel.dy != 0 to detect movement |
| 11-04 | Sniper setup gate checked before attack | Prevents attacks while is_setup is false, simpler than mid-pipeline check |
| 11-04 | Headshot bonus after armor, before ReinforceBuff | Precision shot concept: affected by defensive buffs but not armor |
| 11-04 | Slowed component insert() overwrites existing | Automatic duration refresh, no explicit refresh logic needed |
| 11-04 | Speed reduction via fixed-point percentage | base_speed * (100 - slow_pct) / 100 for deterministic cross-platform behavior |
| 11-04 | ability_cooldown_system after cooldown_tick_system | Groups all cooldown logic, updates before worker_ai decisions |
| 12-01 | Sequential upgrade ordering (can't research Lv2 before Lv1) | can_research() enforces weapon_level/armor_level prerequisites |
| 12-01 | Building-specific upgrades: Armory vs TechLab | Armory for weapon/armor (combat stats), TechLab for abilities (special powers) |
| 12-01 | Research action is building-targeted (no unit_id) | Follows Produce/CancelBuild pattern, validates differently from unit actions |
| 12-01 | UpgradeType enum with 9 variants | WeaponLv1-3, ArmorLv1-3, StimPack, SiegeMode, Cloak covers all upgrade types |
| 12-02 | validate_research_action checks UpgradeState for one-at-a-time | Building with UpgradeState returns UpgradeInProgress error (UPGR-04) |
| 12-02 | Weapon bonus before Overcharge, armor bonus to effective_armor | Pipeline: base+weapon → buff → type → armor(base+bonus) → reinforce |
| 12-02 | upgrade_research_system sorts by BuildingId | Ensures deterministic processing order across all buildings |
| 12-02 | Building destruction cancels upgrade automatically | UpgradeState component removed when entity despawned, no special handling |
| 12-02 | System schedule split into two add_systems calls | Avoids bevy_ecs tuple size limit (21+ systems) |
| 12-03 | Ability components inserted at spawn in inactive state | is_active: false, all timers: 0, unlock checked at activation time |
| 12-03 | Scout has dual abilities | Both DetectorPing (from 11-03) and Cloak components attached at spawn |
| 12-03 | Transform-style abilities use is_transforming flag | SiegeMode blocks attack/move during 20-tick transformation |
| 12-04 | Combat queries abilities with mutable access | Direct state modification via Option<&mut T> instead of deferred writes |
| 12-04 | Cloak break inline not deferred | Commands.remove::<Cloaked>() + cloak.is_active = false in combat loop |
| 12-04 | Siege Mode blocks movement via early return | Movement system skips processing if is_active or is_transforming |
| 12-05 | Research action handler uses inline validation | Cannot call validate_research_action due to &mut World borrow conflicts, replicates validation inline |
| 12-05 | Scoped resource extraction for borrow management | Balance/team_resources extracted in scoped blocks before mutable world operations |
| 12-04 | StimPack cooldown reduction post-pipeline | Applied after attack_cooldown set: cooldown * 50 / 100 |
| 12-06 | StimPack HP check prevents unit suicide | Validates health.current > Hp::from_num(hp_cost) before activation |
| 12-06 | SiegeMode handler starts transformation, system completes toggle | Handler sets is_transforming=true, transform_ticks_remaining=20; ability_system handles toggle |
| 12-06 | Cloak handler inserts Cloaked marker immediately | world.entity_mut(unit_entity).insert(Cloaked) on activation |
| 12-06 | Tank splash damage gated on siege mode active state | Splash only when siege.is_active && !siege.is_transforming (ABIL-02) |
| 13-01 | Elevation stored as Vec<u8> parallel to walkable grid | Indexed by y*width+x, 0=low ground, 1=high ground, 2+=cliff |
| 13-01 | Ramp rule in neighbors() | Only return neighbors where abs_diff(current_elev, neighbor_elev) <= 1 |
| 13-01 | No movement cost penalty for ramps | Cost remains 1 per step, elevation only gates reachability |
| 13-01 | get_elevation() returns 0 for out-of-bounds | Safe default allows queries without separate bounds checking |
| 13-02 | VP threshold increased to 1000 | Larger map needs longer games for strategic depth |
| 13-02 | VP generation 1/tick (was 1/10 ticks) | Faster generation maintains capture incentive on larger map |
| 13-02 | 3-tier expansion system | Main (high ground, pre-built), natural (forward low ground), third (off-axis) |
| 13-02 | Ramp width 2 tiles at y=46..48 | Narrow choke for defensive advantage, connects high ground to low |
| 13-02 | Center 3-lane layout with rock formations | Obstacles at x=36 and x=60 with gaps create strategic lanes |
| 13-02 | Town Halls remain walkable | No obstacle marking, workers must deliver minerals to Town Hall position |
| 13-03 | High ground +1 range, low ground 30% miss | Elevation makes tactical positioning decisive |
| 13-03 | Miss chance uses rng.gen_range(0..100) via SimRng | Deterministic miss rolls for replay consistency |
| 13-03 | Miss consumes cooldown | Prevents free attacks, maintains DPS tradeoff for low ground |
| 13-03 | Firebat cone applies elevation per-target | Each cone target has independent miss roll based on relative elevation |
| 13-03 | rand_chacha downgraded to 0.3 | Compatible with rand 0.8 Rng trait (0.10 incompatible) |
| 14-01 | Gather and AttackBuilding use unit_id field | Follows existing pattern for unit-targeted actions - enables unified validation logic |
| 14-01 | Surrender is ClientMessage not UnitAction | Match-level action, not unit-level - follows Register/Queue pattern |
| 14-01 | Enemy buildings filtered by fog of war | Consistent with unit visibility - own team always visible, enemy only if fog-revealed |
| 14-01 | Production queues only shown for own buildings | Strategic information - agents should not see enemy production plans |
| 14-01 | Production progress = (build_time - timer) * 100 / build_time | Timer counts down from build_time to 0 - progress increases as timer decreases |
| 14-02 | Elimination check priority before time limit | Ensures instant victory when team eliminated, even at tick 12000 |
| 14-02 | Resource value tiebreaker = sum(minerals+gas) | Uses balance.ron cost data for all alive units and buildings |
| 14-02 | Both units AND buildings required for elimination | Team with only buildings or only units is still alive |
| 14-02 | Time limit 20 minutes (12000 ticks) | Changed from 7200 ticks (12 minutes) to match PRD for larger map |
| 15-01 | Index buildings and production queues by building_id | O(1) lookup performance, matches existing pattern for units/control points/resource nodes |
| 15-01 | Provide v2.0 field defaults in ReplayPlayer | Allows v1.0 replays to load without errors, graceful degradation |
| 15-01 | Update default map dimensions to 96x96 | Matches v2.0 server expansion from Phase 13 |
| 15-02 | Hardcode terrain elevation in viewer | Terrain is static (set once at match setup), so hardcoding matches Rust setup.rs exactly |
| 15-02 | Vertex-based elevation with PlaneGeometry | 96x96 vertices manipulated via position.setY(elevation * 0.5) for visual height |
| 15-02 | Vertex colors for terrain features | Low ground/high ground/obstacles use distinct colors without texture mapping |
| 15-03 | Inline geometry for buildings | Avoids R3F geometry sharing/disposal issues with shared refs |
| 15-03 | heightOffset = geometryHeight/2 * scaleY for construction | Ground-level base alignment during Y-axis construction progress |
| 15-03 | Building health bars at centerY + 1.0 | Buildings vary in height (1.0-2.2), use actual center Y + fixed offset |
| 15-04 | Unit geometry selection by role | worker=cube, infantry=box, vehicle=long, tech=octahedron, fast=sphere, sniper=cylinder |
| 15-04 | Map skirmisher -> marine for v1.0 replays | Backwards compatibility for deprecated unit type |
| 15-04 | Silently ignore unknown unit types | Graceful degradation for future unit additions |
| 15-05 | Hardcode resource positions in viewer | Resources static (never move), avoids protocol overhead for 42 unchanging positions |
| 15-05 | Minerals=blue cones, gas=green cylinders | Visually distinct shapes/colors (blue/green) vs terrain (gray) and buildings (team colors) |
| 15-05 | MineralPatches after Terrain, before Buildings | Ensures terrain base renders first, resources visible before structures |
| 15-06 | Production indicators at centerY + 1.6 | Below health bars (centerY + 1.0), avoids overlap |
| 15-06 | Amber (#fbbf24) for production progress | Matches construction glow color for visual consistency |
| 15-06 | Empty production queues render nothing | Reduces clutter, shows only active production |
| 16-02 | Mock data handlers don't use AppState | Return hardcoded JSON for Phase 16, real data in Phase 17 |
| 16-02 | Axum 0.8 uses {id} path syntax not :id | Matches current Axum version conventions |
| 16-02 | REST routes before WebSocket in router chain | Ensures /api/* never fallback to static files |
| 16-02 | ServeDir fallback with not_found_service | Serves index.html for SPA client-side routing |
| 16-03 | useQuery refetch intervals: 15s landing, 10s matches | Landing less critical, balances network traffic |
| 16-03 | TanStack Table column helper with Link in cells | Type-safe column definitions, custom cell rendering |
| 16-03 | Top 3 leaderboard highlighting via CSS gradient | Visual hierarchy for top performers, CSS-only |
| 17-01 | Use sqlx query() with .bind() not query!() macros | Avoids DATABASE_URL compile-time requirement, runtime type checking |
| 17-01 | In-memory SQLite for tests and local matches | Tests isolated, local matches ephemeral, server uses moltbattle.db |
| 17-01 | INSERT OR IGNORE for agent persistence | Reconnecting agents don't fail, idempotent registration |
| 17-01 | ELO K-factor as function parameter | Caller controls rating volatility, typically 32 for standard chess |
| 17-02 | persist_match_result uses transaction | Atomically updates ELO and records match, no race condition |
| 17-02 | serde rename_all = "camelCase" for REST responses | Automatic field conversion to match TypeScript frontend types |
| 17-02 | get_matches merges DB + in-memory live matches | Complete listing includes both completed and currently running matches |
| 17-03 | CHALLENGE_TIMEOUT_SECS = 60 | 1 minute is reasonable for human agents, prevents stale challenges |
| 17-03 | Rate limit: 3 pending challenges per agent | Prevents spam, reasonable for tournament scenarios |
| 17-03 | Lifecycle messages for both queue and challenge matches | Unified agent experience for all match types |
| 17-03 | Cleanup runs every 10 seconds | Balances server load with cleanup latency (acceptable 10s lag) |
| 18-01 | All JSON examples use snake_case type tags | Matches protocol.rs serde format (tag=type, rename_all=snake_case) |
| 18-01 | UnitId serialized as nested object {"team": N, "index": N} | Not flat, matches actual serde output for correct agent implementation |
| 18-01 | Building/unit reference tables show exact balance.ron values | Prevents documentation drift, ensures accuracy |
| 18-01 | Error codes section documents all ValidationError variants | Complete mapping with code strings and remediation steps |
| 18-02 | Starter bot is single-file < 150 lines | Minimal for learning, no LLM/dataclasses/type hints for accessibility |
| 18-02 | Workers auto-harvest so bot doesn't send gather | Educational comment explains this design choice |
| 18-02 | Error messages append guidance to existing text | No structural changes, tests check substring not exact equality |
| 18-02 | Error guidance references docs/API_REFERENCE.md | Points to detailed documentation for deeper information |

### Pending Todos

- Finish Phase 4 Plan 07 (spectator broadcasting from orchestrator) before starting v2.0 execution

### Blockers/Concerns

**Phase 8 (Economy Foundation):**
- ✅ COMPLETE - All requirements met (ECON-01 through ECON-07)
- ✅ Workers auto-harvest from tick 1
- ✅ Mineral patches deplete and trigger reassignment
- ✅ All v1.0 systems still functional

**Phase 9:**
- ✅ COMPLETE - All requirements met (buildings, construction, production)
- ✅ Build/Produce/CancelBuild actions fully implemented
- ✅ All systems wired into tick schedule with deterministic ordering
- ✅ 158 tests passing (up from 149)

**Phase 10 (Production & Unit Types):**
- ✅ COMPLETE - All requirements met
- ✅ 8 unit types with armor classes and damage types
- ✅ Supply system with permanent death
- ✅ Supply-gated production with unit-specific build times
- ✅ Rally points for auto-move after spawn
- ✅ 181 tests passing (up from 176)
- Ready for Phase 11 (Combat balance and tactical gameplay)

**Phase 11 (Combat System):**
- ✅ COMPLETE - All requirements met (CMBT-01 through CMBT-08, ABIL-04 through ABIL-07)
- ✅ 11-01: Damage type/armor class multiplier system with armor reduction
- ✅ 11-02: Splash damage (Tank) and cone attack (Firebat) with 3-tier falloff and facing direction
- ✅ 11-03: Unit ability components (DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup) and cooldown system
- ✅ 11-04: Sniper setup gate, headshot bonus, Marauder slow, movement speed reduction, ability systems in tick schedule
- ✅ Structure armor class added for buildings
- ✅ Damage pipeline: base → buff → type → armor (+ headshot for Sniper) → reinforce
- ✅ AoE mechanics with deferred damage application
- ✅ Debuff mechanics with deferred slow application
- ✅ 218 tests passing (up from 193)

**Phase 12 (Upgrades & Tech):**
- ✅ COMPLETE - All requirements met (UPGR-01 through UPGR-06, ABIL-01 through ABIL-03)
- ✅ 12-01: TeamUpgrades resource, UpgradeType enum, Research action, balance.ron upgrade data
- ✅ 12-02: validate_research_action, upgrade_research_system, weapon/armor bonuses in combat_system
- ✅ 12-03: StimPack, SiegeMode, Cloak components + Cloaked marker, spawn integration
- ✅ 12-04: UseAbility action stub, ability duration/transformation systems, combat/movement integration
- ✅ 12-05: Research action handler, inline validation, upgrade completion, TeamUpgrades mutation
- ✅ 12-06: UseAbility action handler (StimPack, SiegeMode, Cloak activation), siege-gated splash damage
- ✅ Sequential upgrade ordering enforced (can't research Lv2 before Lv1)
- ✅ Building-specific upgrades: Armory (weapon/armor), TechLab (abilities)
- ✅ One upgrade per building at a time (UpgradeState check in validation)
- ✅ Weapon upgrades add +1 attack damage per level to all combat units (UPGR-01)
- ✅ Armor upgrades add +1 armor per level to all units (UPGR-02)
- ✅ Marine Stim Pack: +50% attack speed for 10s, costs 10 HP, 30s cooldown (ABIL-01)
- ✅ Tank Siege Mode: immobile, 2x damage, +4 range, splash damage only when active (ABIL-02)
- ✅ Scout Cloak: invisible 8s, breaks on attack, 25s cooldown (ABIL-03)
- ✅ 264 tests passing (up from 233)
- Ready for Phase 13 (v2.0 completion)

**Phase 13 (Map Expansion & Terrain):**
- ✅ 13-01 COMPLETE - Elevation field and ramp-aware pathfinding
- ✅ GameMap has elevation: Vec<u8> field initialized to all zeros
- ✅ get_elevation() and set_elevation() methods with bounds checking
- ✅ neighbors() enforces ramp rule (elevation diff <= 1)
- ✅ Cliffs (elevation diff > 1) block movement even if walkable
- ✅ 7 new elevation tests, all passing
- ✅ 13-02 COMPLETE - 96x96 map with terrain and 3-tier expansions
- ✅ Map expanded from 64x64 to 96x96 (GameMap::new(96, 96) + TeamVisibility)
- ✅ High ground main bases (elevation 1) with cliff walls and 2-tile ramps
- ✅ 3 expansion tiers per team: main (6 minerals + 1 gas + Town Hall), natural (6m+1g), third (6m+1g)
- ✅ Center terrain obstacles creating 3 lanes with strategic gaps
- ✅ Control points repositioned to map center (32,48), (48,48), (64,48)
- ✅ VP system: 1000 threshold, 1 VP/tick generation
- ✅ 271 tests passing, all economy/simulation integration working on 96x96 map
- ✅ 13-03 COMPLETE - Elevation-based combat bonuses
- ✅ High ground gets +1 range, low ground has 30% miss chance
- ✅ AttackMissed event for replay consistency
- ✅ Both single-target and Firebat cone support elevation mechanics
- ✅ 8 new elevation combat tests, all passing
- ✅ 279 tests passing (up from 271)
- ✅ Phase 13 complete - map expansion and terrain fully integrated

**Future concerns:**
- ✅ Map expansion to 96x96 complete (Phase 13)
- ✅ Elevation-aware pathfinding complete (Phase 13)
- Elevation combat balance: 30% miss chance may need tuning after playtesting
- AI needs update to prioritize high ground positioning before engaging
- Balance DOA risk: rush timing must be playtested before building all features
- Replay format versioning (v2.0 incompatible with v1.0) must be addressed before Phase 18
- MatchEnded event reason codes now 0-4 (was 0-2), affects replay compatibility

## Session Continuity

Last session: 2026-02-16
Stopped at: v2.0 MILESTONE COMPLETE (all 18 phases, 50 plans)
Resume file: None
Next up: /gsd:audit-milestone or /gsd:complete-milestone

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-16 — Phase 18 complete, v2.0 MILESTONE COMPLETE (all 80 requirements satisfied)*

**Phase 14 (Agent API & Win Conditions):**
- ✅ 14-01 COMPLETE - Protocol variants for Gather, AttackBuilding, Surrender
- ✅ 14-02 COMPLETE - Elimination and time limit win conditions
- ✅ 14-03 COMPLETE - Agent action handlers for Gather, AttackBuilding, Surrender
- ✅ VERIFIED - 22/22 must-haves, 296 tests passing, surrender fully wired
- ✅ Gather action handler sets worker HarvestState to target specific resource
- ✅ AttackBuilding action handler moves unit toward enemy building via pathfinding
- ✅ Surrender handling stub in session.rs (full wiring deferred)
- ✅ Map dimensions read from GameMap resource (not hardcoded 64x64)
- ✅ validate_gather_action and validate_attack_building_action with 7 new tests
- ✅ 296 tests passing (up from 285)
- ✅ Phase 14 complete - agent API pipeline functional

**Phase 15 (Viewer Update):**
- ✅ 15-01 COMPLETE - Protocol types and game store updated for v2.0
- ✅ BuildingSnapshot and ProductionQueueSnapshot interfaces added to protocol.ts
- ✅ ObserveMessage extended with minerals, gas, supply, buildings, upgrades, production queues
- ✅ gameStore has buildings/economy/upgrades/production state with indexed lookups
- ✅ ReplayPlayer provides v2.0 field defaults for backwards compatibility
- ✅ TypeScript compiles clean, production build succeeds
- ✅ Map dimensions default to 96x96 (matches Phase 13 expansion)
- ✅ 15-02 COMPLETE - 96x96 terrain mesh with elevation
- ✅ Terrain.tsx component with PlaneGeometry vertex manipulation
- ✅ High ground regions elevated 0.5 units (Team 0 x=2..18, Team 1 x=78..94, y=38..58)
- ✅ Cliff walls with 2-tile ramp openings at y=46..48
- ✅ Center rock walls at x=36 and x=60 with gaps at y=44..52
- ✅ Vertex colors distinguish low ground (#2d3748), high ground (#4a5568), obstacles (#1a1a2e)
- ✅ Viewer.tsx updated: camera [48,70,85], grid 96x96, orbit target [48,0,48], old ground plane removed
- ✅ Battlefield.tsx renders Terrain component as first child
- ✅ TypeScript compiles clean, production build succeeds in 1.93s
- ✅ 15-03 COMPLETE - Buildings.tsx with 8 building types and construction progress
- ✅ All 8 building types have distinct 3D meshes (TownHall, Barracks, Armory, TechLab, Refinery, Turret, SupplyDepot, Watchtower)
- ✅ Team colors (blue/red), Y-axis construction scaling, yellow emissive glow during construction
- ✅ Building health bars via getBuildingCenter helper with heightOffset calculation
- ✅ HealthBars.tsx extended to render both units and buildings
- ✅ Battlefield.tsx renders Buildings after Terrain
- ✅ TypeScript compiles clean, production build succeeds in 1.92s
- ✅ 15-04 COMPLETE - Unit visualization with role-based geometry
- ✅ 8 unit types with distinct geometries (worker=cube, infantry=box, vehicle=long, tech=octahedron, fast=sphere, sniper=cylinder)
- ✅ Team colors (blue/red) applied to unit meshes
- ✅ Unit health bars positioned at mesh top via getUnitCenter helper
- ✅ Skirmisher → Marine mapping for v1.0 replay compatibility
- ✅ TypeScript compiles clean, production build succeeds in 1.91s
- ✅ 15-05 COMPLETE - Mineral patches and gas geysers visualization
- ✅ 36 mineral patches rendered as blue cones at hardcoded positions from setup.rs
- ✅ 6 gas geysers rendered as green cylinders with vent rings
- ✅ MineralPatches.tsx integrated into Battlefield.tsx render order
- ✅ ResourceNodes.tsx kept for v1.0 backwards compatibility
- ✅ TypeScript compiles clean, production build succeeds in 1.93s
- ✅ 15-06 COMPLETE - Production queue visualization on buildings
- ✅ ProductionIndicators.tsx reads productionQueues and buildings from gameStore
- ✅ Amber progress bars (0-100%) show current production progress
- ✅ Abbreviated unit type labels with queue count badges (e.g., "Mar +2")
- ✅ Positioned at centerY + 1.6 (below health bars, no overlap)
- ✅ Empty queues render nothing (clean battlefield, no clutter)
- ✅ Battlefield.tsx renders ProductionIndicators after HealthBars
- ✅ TypeScript compiles clean, production build succeeds in 2.00s
- ✅ Phase 15 complete - viewer fully updated for v2.0 (all 6 plans including gap closure)

**Phase 16 (Web Portal):**
- ✅ 16-01 COMPLETE - TypeScript scaffolding and project structure
- ✅ 16-02 COMPLETE - REST API routes and mock data handlers
- ✅ 16-03 COMPLETE - Leaderboard and match list UI components
- ✅ 16-04 COMPLETE - Match detail view with per-team timeline
- ✅ Phase 16 complete - web portal frontend ready for live data

**Phase 17 (Competitive Infrastructure):**
- ✅ 17-01 COMPLETE - Database foundation (SQLite, ELO, migrations)
- ✅ migrations/001_init.sql with agents/matches tables
- ✅ src/server/competitive/db.rs (create_pool, run_migrations, ensure_agent_exists)
- ✅ src/server/competitive/elo.rs (calculate_elo_change)
- ✅ AppState has db_pool field, tests use in-memory SQLite
- ✅ 17-02 COMPLETE - Match persistence and REST API integration
- ✅ src/server/competitive/persistence.rs (persist_match_result, get_leaderboard, get_match_list, get_match_detail, get_agent_profile)
- ✅ MatchOrchestrator has db_pool field, send_match_end calls persist_match_result
- ✅ REST routes use State(Arc<AppState>) and serde rename_all = "camelCase"
- ✅ All 300 tests passing, web portal now shows real match data
- ✅ 17-03 COMPLETE - Matchmaking queue and direct challenges
- ✅ Challenge protocol messages (Challenge, ChallengeAccept, ChallengeDecline)
- ✅ Challenge handlers with rate limiting (max 3 pending per agent)
- ✅ CHALLENGE_TIMEOUT_SECS=60, background cleanup every 10 seconds
- ✅ Match lifecycle state machine (Lobby → Countdown → Running → Complete)
- ✅ Lifecycle messages sent for both queue-paired and challenge-paired matches
- ✅ All 303 tests passing
- ✅ Phase 17 complete - competitive infrastructure fully operational


**Phase 18 (Developer Experience):**
- ✅ 18-01 COMPLETE - QUICKSTART.md with setup and first match walkthrough
- ✅ 18-02 COMPLETE - Python starter bot and enhanced validation errors
- ✅ agents/starter_bot.py - 133-line minimal bot demonstrating economy loop
- ✅ Bot builds Barracks, produces Marines, sets rally point (no LLM)
- ✅ 17 validation errors enhanced with actionable guidance text
- ✅ Error messages tell agents HOW to fix problems (build X, wait for Y, check Z)
- ✅ All 303 tests passing after error message enhancements
- ✅ DX-02: Python starter bot provides working example for third-party developers
- ✅ DX-03: Descriptive error reporting with guidance for common mistakes
