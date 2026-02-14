# Domain Pitfalls: RTS Economy/Building/Production Expansion

**Domain:** Adding RTS mechanics (economy, buildings, production) to existing deterministic simulation
**Project:** MoltBots Battleground v2.0
**Context:** SUBSEQUENT MILESTONE — Expanding from 5v5 tactical skirmish to full RTS with resource harvesting, base building, unit production
**Researched:** 2026-02-14
**Confidence:** HIGH (based on StarCraft/Age of Empires/Warcraft research + existing v1.0 deterministic foundation)

## Executive Summary

Adding RTS economy/building/production to an **existing working deterministic system** introduces unique pitfalls that differ from building from scratch. The core danger is **breaking determinism that already works** while adding complex interdependent systems (pathfinding with dynamic obstacles, production queues, building placement validation).

The three critical failure modes specific to RTS expansion:

1. **Pathfinding Performance Cliff**: A* with 50 units works fine on 64x64, but 96x96 with buildings as dynamic obstacles causes 10Hz tick budget blowout
2. **Production Queue Desync**: Non-deterministic ordering when multiple buildings produce simultaneously, especially with supply cap edge cases
3. **Balance Dead-on-Arrival**: Rush timing so fast that games end before economy matters, invalidating the entire expansion

These pitfalls are **preventable** but require testing with realistic unit counts and map sizes from day 1. **Don't optimize prematurely, but DO budget-test early.**

---

## Critical Pitfalls (RTS-Specific)

Mistakes that invalidate the RTS expansion or break existing determinism.

### Pitfall 1: Pathfinding Performance Cliff with Dynamic Building Obstacles

**What goes wrong:**
A* pathfinding works fine with 10 units on empty 64x64 grid. Expansion to 96x96 with ~50 units + 20 buildings as obstacles causes pathfinding to consume >100ms per tick (budget is 100ms for entire 10Hz tick). Game becomes unplayable, stutters visible in viewer.

```rust
// BROKEN: naive per-unit A* with no caching, no spatial partitioning
for unit in units.iter_mut() {
    if unit.has_move_target() {
        // Rebuilds obstacle map from ALL buildings every time
        let obstacles = build_obstacle_map(&buildings); // O(n)
        let path = astar(unit.pos, unit.target, &obstacles); // O(map_size^2)
        // 50 units * 100ms = 5000ms per tick = DEATH
    }
}
```

**Why it happens:**
- v1.0 tested with 5v5 (10 units total), no buildings. Performance seemed fine.
- v2.0 scales to 50 units/team (100 total) + 20-30 buildings per team as obstacles
- A* cost grows with map size (64x64 = 4096 cells, 96x96 = 9216 cells = 2.25x cost)
- Buildings change obstacle map dynamically (construction, destruction), invalidating caches
- No performance budgeting before implementing features

**Consequences:**
- Game runs at <1 FPS instead of 10Hz
- Determinism tests pass but game is unplayable
- Entire pathfinding system needs rewrite (hierarchical A*, flow fields, spatial partitioning)
- 2-3 week delay to fix performance

**Prevention:**
1. **Budget pathfinding cost BEFORE implementing RTS features**
   - Assume 50 units/team will need paths simultaneously
   - Measure A* on 96x96 with 30 obstacle buildings
   - Budget: max 50ms for all pathfinding per tick (half the tick budget)
2. **Spatial partitioning for obstacle queries**
   - Grid-based spatial hash: 16x16 sectors, query only local obstacles
   - Buildings register with sector on placement, unregister on destruction
3. **Pathfinding cache with smart invalidation**
   - Cache paths for static terrain (never invalidates)
   - Invalidate cached paths only when buildings added/removed in path's sectors
   - Reference: [Smart caching for 20x speedups](https://www.sciencedirect.com/science/article/abs/pii/S0921889020304358)
4. **Hierarchical A* or Flow Fields for groups**
   - If >5 units moving to same target, use flow field (amortizes cost)
   - Reference: [RTS Pathfinding 1 – Flowfields](https://www.jdxdev.com/blog/2020/05/03/flowfields/)
5. **Cap pathfinding work per tick**
   - Process max 20 path requests per tick, defer rest to next tick
   - Stale paths still work (unit moves toward old target), fresh paths come later
6. **Test with realistic scale early**
   - Create test scenario: 100 units, 30 buildings, all units pathfinding
   - Run at 10Hz, measure tick time
   - If >80ms, optimize BEFORE building more features

**Detection:**
- Profiling shows pathfinding consuming >50% of tick time
- Frame time spikes when many units move simultaneously
- Game stutters after buildings are constructed (obstacle map changes)
- 96x96 map is noticeably slower than 64x64

**Phase mapping:** Phase 1 (Pathfinding + Buildings) — Architecture decision, measure early
**Recovery cost:** HIGH - Requires algorithmic change (hierarchical A*, flow fields, spatial partitioning)

**Sources:**
- [RTS Pathfinding 1 – Flowfields](https://www.jdxdev.com/blog/2020/05/03/flowfields/)
- [Group Pathfinding & Movement in RTS Style Games](https://www.gamedeveloper.com/programming/group-pathfinding-movement-in-rts-style-games)
- [An efficient RRT cache method in dynamic environments](https://www.sciencedirect.com/science/article/abs/pii/S0921889020304358)

---

### Pitfall 2: Production Queue Non-Deterministic Ordering

**What goes wrong:**
Multiple buildings produce units simultaneously. Supply cap is 49/50. Building A and Building B both complete production on same tick. Which unit spawns first determines who hits supply cap. Order is non-deterministic (depends on HashMap iteration or ECS query order). Replays desync.

```rust
// BROKEN: non-deterministic production completion order
for building in buildings.iter_mut() {
    if building.production_complete(tick) {
        if supply.current < supply.cap {
            spawn_unit(building.rally_point);
            supply.current += unit.supply_cost;
        } else {
            // Building A or B? Depends on iteration order!
            building.production_blocked = true;
        }
    }
}
```

**Why it happens:**
- ECS query order is non-deterministic unless explicitly sorted
- Multiple buildings complete production on same tick (common in RTS)
- Supply cap edge case: only one unit can spawn, which one?
- Production system processes buildings in query order, not deterministic order

**Consequences:**
- Replays desync when production completes
- Desync is inconsistent (depends on which building completes first)
- Hard to debug: "replay works sometimes, fails other times"
- Community loses trust: "replays are broken"

**Prevention:**
1. **Sort all production processing by deterministic key**
   ```rust
   let mut buildings: Vec<_> = building_query.iter().collect();
   buildings.sort_by_key(|b| b.building_id); // Deterministic order

   for building in buildings {
       if building.production_complete(tick) {
           attempt_spawn(building);
       }
   }
   ```
2. **Explicit tie-breaking for supply cap edge cases**
   - If multiple buildings complete on same tick with insufficient supply:
     - Sort by building_id (lowest ID gets priority)
     - Or: both units enter "waiting for supply" state, spawn in ID order when supply frees
3. **Use BTreeMap for buildings (not HashMap)**
   - BTreeMap iteration is deterministic (sorted by key)
   - Matches existing v1.0 pattern (all collections are BTreeMap/IndexMap)
4. **Test supply cap edge cases explicitly**
   ```rust
   #[test]
   fn test_production_supply_cap_determinism() {
       // Barracks ID=0, Armory ID=1 both complete Marine on tick 100
       // Supply: 49/50
       // Expected: Barracks (lower ID) spawns Marine, Armory blocks
       let seed = 12345;
       let result1 = run_sim_until_tick(seed, 101);
       let result2 = run_sim_until_tick(seed, 101);
       assert_eq!(result1.units.len(), result2.units.len());
       assert_eq!(result1.units[0].spawned_from_building, 0); // Deterministic
   }
   ```
5. **Separate "production complete" from "unit spawn"**
   - Tick 100: buildings add completed units to "spawn queue"
   - Spawn queue sorts by (building_id, unit_type) — deterministic
   - Tick 100 (late phase): drain spawn queue in order, check supply
   - Prevents query iteration order from mattering

**Detection:**
- Replay desync when production completes
- Desync only occurs when multiple buildings finish on same tick
- Desync point correlates with supply cap reaching limit
- Different buildings spawn units in different order across runs

**Phase mapping:** Phase 2 (Production System) — Core system design
**Recovery cost:** MEDIUM - Refactor production processing to use sorted order

**Sources:**
- Existing v1.0 PITFALLS.md (Pitfall 1: HashMap iteration non-determinism)
- Production queue best practices: sort before processing

---

### Pitfall 3: Building Placement Validation Order Breaks Determinism

**What goes wrong:**
Agent sends build commands for two buildings on same tick. Both placements are valid in isolation, but overlap if processed in wrong order. Validation order depends on command arrival order (network timing), not deterministic game state.

```rust
// BROKEN: validate commands as they arrive (network order)
fn handle_build_command(cmd: BuildCommand) {
    if is_placement_valid(cmd.position, cmd.building_type) {
        start_construction(cmd); // First command wins
    } else {
        reject_command("placement blocked");
    }
}
// Agent A's command arrives 2ms before Agent B's → non-deterministic
```

**Why it happens:**
- Commands arrive via WebSocket at different wall-clock times
- Validation checks current game state (which buildings exist)
- Command processing order affects which placements succeed
- Network jitter causes different arrival orders across runs

**Consequences:**
- Live game: Agent A's Barracks built, Agent B's rejected
- Replay: Agent B's command processed first, Agent A's rejected
- Replay desyncs immediately on building placement
- Can't reproduce competitive matches

**Prevention:**
1. **Buffer all commands for tick, process in deterministic order**
   ```rust
   // Phase 1: Collect commands (non-deterministic timing)
   let mut tick_commands = Vec::new();
   for agent in agents.iter() {
       if let Some(cmd) = agent.get_command_before_deadline() {
           tick_commands.push((agent.team_id, agent.agent_id, cmd));
       }
   }

   // Phase 2: Sort by deterministic key
   tick_commands.sort_by_key(|(team_id, agent_id, _)| (*team_id, *agent_id));

   // Phase 3: Process in deterministic order
   for (team_id, agent_id, cmd) in tick_commands {
       process_command(team_id, cmd); // Deterministic order
   }
   ```
2. **Validate placements in same deterministic order**
   - Validation happens during command processing (after sort)
   - First command (by team_id, agent_id) occupies grid cells
   - Second command sees first command's building as obstacle
3. **Reject overlapping placements explicitly**
   - If two buildings from same team overlap: reject second (by ID order)
   - If buildings from different teams overlap: reject both? Or first-come-first-serve?
   - Document tie-breaking rules clearly
4. **Test concurrent build commands**
   ```rust
   #[test]
   fn test_overlapping_build_determinism() {
       // Both agents build Barracks at (10, 10) on tick 50
       // Expected: Team 0's command processed first (lower team_id)
       let seed = 12345;
       let game1 = run_with_concurrent_builds(seed);
       let game2 = run_with_concurrent_builds(seed);
       assert_eq!(game1.buildings.len(), game2.buildings.len());
       assert_eq!(game1.buildings[0].team_id, 0); // Team 0 wins tie
   }
   ```
5. **Separate command collection from simulation**
   - Agent manager collects commands (non-deterministic, external)
   - Simulation receives sorted command list (deterministic, internal)
   - Matches existing v1.0 architecture (timeout handling outside sim)

**Detection:**
- Replay desyncs on building placement
- Desync occurs when multiple agents build on same tick
- Desync point correlates with overlapping build locations
- Different agents' buildings succeed/fail across runs

**Phase mapping:** Phase 2 (Building System) — Command processing architecture
**Recovery cost:** MEDIUM - Refactor command processing to sort before validation

**Sources:**
- Existing v1.0 PITFALLS.md (Pitfall 3: timeout handling, separate agent manager from sim)
- Lockstep networking in RTS: [OpenSAGE Networking Issue](https://github.com/OpenSAGE/OpenSAGE/issues/34)

---

### Pitfall 4: Balance Dead-on-Arrival — Rush Timing Kills Economy Gameplay

**What goes wrong:**
Marine rush hits opponent's base at 90 seconds. Defender has 4 workers, no Barracks, no army. Attacker has 6 Marines. Defender loses 100% of games. Economy/tech/upgrades are irrelevant because games end before they matter.

**Why it happens:**
- Build times tuned too fast (Barracks 15s, Marine 8s)
- Starting minerals too high (can afford Barracks + Marines immediately)
- Map too small (rush distance is 30 seconds of travel)
- No early game defense options (workers deal 5 damage, Marines deal 8)

**Consequences:**
- "Solved" meta: everyone rushes, no one expands or techs
- Strategic depth collapses: RTS becomes tactical skirmish
- Community abandons game: "whoever proxies Barracks wins"
- All work on economy/upgrades/late-game wasted

**Prevention:**
1. **Playtest rush timings BEFORE implementing all features**
   - Scenario: "6-Marine rush"
     - Worker builds Barracks at base (15s + walk time)
     - Barracks produces 6 Marines (6 * 8s = 48s)
     - Marines walk to enemy base (30s)
     - Total: ~90 seconds from game start
   - Scenario: "Defender response"
     - Worker builds Barracks (15s + walk time)
     - Barracks produces 3 Marines (3 * 8s = 24s)
     - Total: ~45 seconds to have 3 Marines
     - Can defender have 4+ Marines when 6-Marine rush arrives? **NO = rush is too strong**
2. **Balance levers to slow rush timing**
   - Increase Barracks build time (30s instead of 15s)
   - Increase Marine production time (12s instead of 8s)
   - Reduce starting minerals (50 instead of 100) — forces mining before building
   - Increase map size (96x96 with longer rush distance)
   - Add early defense option: starting Turret, or workers deal more damage
3. **Test "naked expansion" viability**
   - Scenario: "Expand before army"
     - Worker walks to natural expansion (20s)
     - Builds Town Hall (60s)
     - Total: 80s to have second base
     - Can player hold rush with economy advantage? **If NO = expansion is unviable**
4. **Reference successful RTS timings**
   - StarCraft 2: 6-Marine rush hits at ~3:00, defender has 12 workers + 4 Marines
   - Age of Empires 2: Feudal rush hits at ~10:00, defender has walled + army
   - Warcraft 3: Grunt rush hits at ~4:00, defender has heroes + units
   - MoltBots target: rush hits at ~2:00, defender has 8 workers + 5 Marines
5. **Iterative balance testing**
   - Week 1: Implement economy, test rush timing (likely broken)
   - Week 2: Adjust build times, test again
   - Week 3: Adjust starting resources, test again
   - Don't launch until rush/expand/tech are all viable strategies

**Detection:**
- Playtests show 100% win rate for rusher
- No player ever reaches mid-game (upgrades, tech lab, etc.)
- Games end in <3 minutes
- Economy features are unused (no one expands, no one mines gas)

**Phase mapping:** Phase 1 (Economy) + Phase 2 (Production) — Balance testing after MVP
**Recovery cost:** MEDIUM - Requires tuning constants, but no code changes (if constants are externalized)

**Sources:**
- [Dev Journal: The Challenge of Balancing an RTS](https://www.stardock.com/games/article/487949/dev-journal-the-challenge-of-balancing-an-rts)
- [RTS-balancing-research](https://valdiviadev.github.io/RTS-balancing-research/)
- [Steam Community: RTS Basics: Eco, Rush, and Turtle](https://steamcommunity.com/sharedfiles/filedetails/?id=1586986260)
- Example of DOA balance: "Crossfire: Legion had an all-time peak of 268 during a free weekend" due to rushes being "virtually impossible to scout in time to defend against"

---

### Pitfall 5: Map Expansion Memory/Performance Blowout

**What goes wrong:**
64x64 grid uses 4KB for visibility map (1 byte per cell). 96x96 uses 9KB (2.25x). Fog-of-war recalculated every tick for every unit. 100 units * 9KB = 900KB per tick. Memory bandwidth saturates, performance tanks.

```rust
// BROKEN: full map visibility recalculation per unit
for unit in units.iter() {
    let mut visibility_map = vec![false; MAP_WIDTH * MAP_HEIGHT]; // 9KB alloc
    for cell in visibility_map.iter_mut() {
        if distance(unit.pos, cell) <= unit.vision_radius {
            *cell = true; // O(map_size) per unit
        }
    }
}
// 100 units * 9216 cells = 921,600 distance checks per tick
```

**Why it happens:**
- v1.0 tested on 64x64, visibility cost was acceptable
- v2.0 scales map to 96x96 (2.25x cells) + 100 units (10x units)
- Fog-of-war complexity: O(units * map_size)
- No spatial partitioning, no incremental updates

**Consequences:**
- Memory allocations dominate tick time (allocation is expensive)
- CPU cache thrashing (visibility map doesn't fit in L1/L2)
- Game runs at 3 FPS instead of 10Hz
- Larger maps are unplayable

**Prevention:**
1. **Reuse visibility map allocation (don't allocate per unit)**
   ```rust
   // GOOD: single shared visibility map, updated incrementally
   struct VisibilityMap {
       cells: Vec<u8>, // Reference-counted visibility per cell
   }

   impl VisibilityMap {
       fn add_vision(&mut self, pos: (i32, i32), radius: i32) {
           for cell in cells_in_radius(pos, radius) {
               self.cells[cell] += 1; // Increment ref-count
           }
       }

       fn remove_vision(&mut self, pos: (i32, i32), radius: i32) {
           for cell in cells_in_radius(pos, radius) {
               self.cells[cell] -= 1; // Decrement ref-count
           }
       }
   }
   ```
2. **Incremental visibility updates (only update when units move)**
   - Reference-counted cells: multiple units can see same cell
   - When unit moves: remove_vision(old_pos), add_vision(new_pos)
   - Only update cells that changed (not entire map)
   - Reference: [RTS Fog of War with reference-counted cells](https://www.jdxdev.com/blog/2022/06/08/rts-fog-of-war/)
3. **Spatial partitioning for vision queries**
   - Grid-based sectors (16x16 tiles per sector)
   - Track which units are in which sectors
   - Only recalculate vision for sectors with moving units
4. **Lazy visibility updates**
   - Update visibility every 2-3 ticks (not every tick)
   - Players won't notice 200ms delay in fog-of-war reveal
   - Reduces computational cost by 50-66%
5. **Use bitpacking for visibility map**
   - 1 bit per cell (visible/hidden) instead of 1 byte
   - 96x96 = 9216 bits = 1152 bytes (8x smaller)
   - Fits in CPU cache, faster to iterate
6. **Test map scaling early**
   - Create 96x96 test map with 100 units
   - All units moving simultaneously (worst case)
   - Measure tick time with profiler
   - If visibility >20ms, optimize BEFORE adding more features

**Detection:**
- Profiling shows visibility calculation consuming >30% of tick time
- Memory allocator shows high allocation rate (MB/s)
- Performance degrades with more units (not map size alone)
- 96x96 map is significantly slower than 64x64

**Phase mapping:** Phase 1 (Map Expansion) — Performance testing before building RTS features
**Recovery cost:** MEDIUM - Refactor visibility system to use reference counting + incremental updates

**Sources:**
- [RTS Fog of War – jdxdev](https://www.jdxdev.com/blog/2022/06/08/rts-fog-of-war/)
- [Implementing Dynamic Fog of War in Unity for RTS Games 2025](https://successknocks.com/implementing-dynamic-fog-of-war-in-unity-for-rts/)
- Reference-counted cells: "only update cells around units that have crossed a fog cell boundary"

---

### Pitfall 6: Agent API Complexity Explosion

**What goes wrong:**
v1.0 API had 3 commands: move, attack, hold. v2.0 adds: build, produce, cancel_production, research, gather, return_cargo, rally, ability, attack_building, surrender. Agent developers are overwhelmed. LLM agents can't decide which command to use. API usage collapses.

```json
// v2.0 API: 13 command types, each with different parameters
{ "action": "build", "unit_id": [0, 5], "building_type": "Barracks", "position": [10, 45] }
{ "action": "produce", "building_id": 0, "unit_type": "Marine" }
{ "action": "research", "building_id": 1, "upgrade": "WeaponsLevel1" }
{ "action": "ability", "unit_id": [0, 2], "ability": "StimPack" }
// LLM agent context window fills with command examples, no room for strategy
```

**Why it happens:**
- RTS features naturally add complexity (economy, buildings, production, upgrades)
- Each feature adds 1-3 new commands to API
- API design mirrors implementation (one command per system)
- No abstraction layer for common patterns

**Consequences:**
- LLM agents perform worse than v1.0 (too many options, paralysis)
- Agent developers complain: "API is too complicated"
- System prompt grows to 5000 tokens (mostly command documentation)
- Agents use <30% of available commands (waste of development effort)

**Prevention:**
1. **Group related commands into high-level abstractions**
   ```json
   // GOOD: abstract "economy" command
   { "action": "economy", "mode": "gather_minerals", "worker_ids": [[0,0], [0,1]] }
   { "action": "economy", "mode": "build_refinery", "worker_id": [0, 2], "position": [12, 10] }

   // GOOD: abstract "production" command
   { "action": "production", "building_id": 0, "queue": ["Marine", "Marine", "Marauder"] }

   // Instead of 13 separate commands, 6 high-level commands
   ```
2. **Default behaviors reduce command burden**
   - Workers auto-return minerals when cargo full (no "return_cargo" command needed)
   - Buildings auto-rally to front line (no "rally" command needed unless custom)
   - Units auto-attack nearby enemies when idle (no "attack" command for every engagement)
   - Agent only commands **deviations from defaults**, not every action
3. **Tiered API: simple vs advanced**
   - **Bronze tier**: move, attack, build, produce (4 commands, good enough for 60% win rate)
   - **Silver tier**: + gather, research, rally (7 commands, 75% win rate)
   - **Gold tier**: + abilities, cancel, attack_building (13 commands, 90% win rate)
   - LLM agents start with Bronze, unlock features incrementally
4. **Command documentation as schema, not prose**
   - Use JSON schema for validation (machine-readable)
   - Generate examples programmatically (no manual docs)
   - LLM agents can query schema on-demand (not in system prompt)
5. **Test API usability with real LLM agents**
   - Week 1: Bronze tier only, test LLM performance
   - Week 2: Add Silver tier, measure if performance improves
   - Week 3: Add Gold tier, measure if performance improves
   - If each tier doesn't improve win rate by 10%+, commands are too complex

**Detection:**
- LLM agents send invalid commands frequently (>10% error rate)
- LLM agents use only 3-4 commands out of 13 available
- Agent developers complain about complexity in feedback
- System prompt exceeds 3000 tokens (excessive documentation)

**Phase mapping:** Phase 3 (Agent API Update) — API design before implementation
**Recovery cost:** MEDIUM - Requires API redesign, backwards compatibility concerns

**Sources:**
- [Building an RTS where you issue orders to AI agents](https://www.seangoedecke.com/wargame-agents/)
- [Real-Time Strategy games and AI interfaces](https://www.proofofconcept.pub/p/real-time-strategy-games-and-ai-interfaces)
- [Radical Simplicity for Building AI Agents](https://www.agentbase.sh/blog/radical-simplicity-for-ai-agents)
- AgentCraft API philosophy: "order-based game API uses two endpoints: /state and /order"

---

### Pitfall 7: Observer Message Size Blowout

**What goes wrong:**
v1.0 observation: 10 units * 100 bytes = 1KB per tick. v2.0 observation: 100 units + 30 buildings + 20 resource patches + production queues + upgrades = 15KB per tick. At 10Hz, that's 150KB/s per spectator. 10 spectators = 1.5MB/s. WebSocket buffer overflows, spectators disconnect.

```json
// v2.0 observation (unoptimized)
{
  "tick": 1500,
  "units": [ /* 100 units * 150 bytes = 15KB */ ],
  "buildings": [ /* 30 buildings * 200 bytes = 6KB */ ],
  "resources": [ /* 20 patches * 50 bytes = 1KB */ ],
  "events": [ /* 50 events * 100 bytes = 5KB */ ],
  "visibility_map": [ /* 9216 cells * 1 byte = 9KB */ ]
}
// Total: ~36KB per tick = 360KB/s per spectator
```

**Why it happens:**
- RTS adds many observable entities (buildings, resources, production queues)
- Events system captures everything (unit_spawned, building_started, etc.)
- Visibility map sent every tick (even if unchanged)
- No delta compression (full state every tick)

**Consequences:**
- WebSocket buffer overflows for slow connections
- Spectators disconnect mid-game (poor UX)
- Server bandwidth saturates with 10+ spectators
- Replay files are huge (36KB * 600 ticks/min * 20 min = 432MB)

**Prevention:**
1. **Delta compression for spectator updates**
   ```rust
   // GOOD: send only changes since last tick
   struct DeltaUpdate {
       tick: u32,
       units_added: Vec<Unit>,
       units_removed: Vec<UnitId>,
       units_changed: Vec<(UnitId, UnitDelta)>, // Only changed fields
       buildings_added: Vec<Building>,
       buildings_changed: Vec<(BuildingId, BuildingDelta)>,
   }
   // Typical delta: 2-3KB instead of 36KB
   ```
2. **Visibility map sent only when changed**
   - Track visibility map hash
   - If hash unchanged since last send, skip visibility_map field
   - Reduces 9KB to 0KB for most ticks
3. **Event system with Level-of-Detail (already in v1.0)**
   - Keep existing LOD system (LOW/MEDIUM/HIGH)
   - Spectators get HIGH detail, replays get ALL events
   - Reduces event payload for spectators
4. **Compress observations with zstd**
   - JSON is highly compressible (lots of repetition)
   - zstd can achieve 5-10x compression on JSON
   - 36KB → 4-7KB per tick
   - Already using zstd for replays, reuse for spectators
5. **Test with realistic spectator count**
   - Run game with 10 WebSocket spectators
   - Measure bandwidth per spectator (KB/s)
   - Target: <50KB/s per spectator (acceptable for most connections)
   - If >100KB/s, optimize BEFORE adding more features
6. **Use binary serialization for spectators (not JSON)**
   - JSON overhead: field names, whitespace, quotes
   - Binary (postcard/bincode): field values only
   - 36KB JSON → 10KB binary
   - Already using postcard for replays, reuse for spectators

**Detection:**
- Spectators disconnect frequently (WebSocket timeout)
- Server logs show high egress bandwidth (MB/s)
- Replay files are huge (>100MB for 10-minute game)
- Network profiler shows 10Hz spikes in outbound data

**Phase mapping:** Phase 3 (Spectator Updates) — Optimize after RTS features working
**Recovery cost:** LOW - Add delta compression + binary serialization (existing tools)

**Sources:**
- Existing v1.0 architecture (Event LOD system, postcard binary serialization, zstd compression)
- [Observer pattern performance](https://www.gameprogrammingpatterns.com/observer.html)
- Delta compression best practices: only send changes

---

### Pitfall 8: Replay v2.0 Incompatible with v1.0 Format

**What goes wrong:**
v1.0 replay format stores: seed, actions, events. v2.0 adds: building_placement, production_queue, upgrades, resource_harvesting. Old replays can't be played in v2.0 engine (missing data). New replays can't be played in v1.0 engine (unknown action types).

```rust
// v1.0 replay format
struct ReplayV1 {
    seed: u64,
    actions: Vec<Action>, // Only Move/Attack/Hold
    events: Vec<Event>,
}

// v2.0 replay format (INCOMPATIBLE)
struct ReplayV2 {
    seed: u64,
    actions: Vec<Action>, // Move/Attack/Build/Produce/etc. (unknown to v1)
    events: Vec<Event>,   // BuildingPlaced/UnitProduced (unknown to v1)
    // v1 replays missing this data
}
```

**Why it happens:**
- RTS expansion adds new action types, event types, game state
- Replay format assumed to be stable (didn't version)
- Simulation code changed (building system, production system)
- Old replays reference actions/events that don't exist in new engine

**Consequences:**
- v1.0 competitive matches become unplayable (can't verify)
- Historical replays are lost (community backlash)
- Can't compare v1.0 vs v2.0 agent performance (no shared replays)
- Legal/competitive issues (can't prove match results)

**Prevention:**
1. **Version replay format explicitly**
   ```rust
   #[derive(Serialize, Deserialize)]
   struct Replay {
       format_version: u16, // 1 for v1.0, 2 for v2.0
       sim_version: (u16, u16, u16), // (major, minor, patch)
       seed: u64,
       actions: Vec<Action>,
       events: Vec<Event>,
   }
   ```
2. **Replay playback checks version, uses correct sim**
   ```rust
   match replay.format_version {
       1 => run_sim_v1(replay.seed, replay.actions),
       2 => run_sim_v2(replay.seed, replay.actions),
       _ => return Err("Unsupported replay version"),
   }
   ```
3. **Keep v1.0 sim code available (feature flag or separate binary)**
   ```rust
   // Cargo.toml
   [features]
   sim_v1 = []
   sim_v2 = []

   // main.rs
   #[cfg(feature = "sim_v1")]
   mod sim_v1;
   #[cfg(feature = "sim_v2")]
   mod sim_v2;
   ```
4. **Migration tool: convert v1.0 replays to v2.0 format**
   - Read v1.0 replay (seed, actions, events)
   - Replay using v1.0 sim engine
   - Capture v2.0-compatible events (fake building_placement, etc.)
   - Save as v2.0 replay (with original_version: 1 marker)
   - Allows v1.0 replays to play in v2.0 viewer (with caveats)
5. **Document breaking changes in CHANGELOG**
   - v2.0 release notes: "Replay format version 2 (incompatible with v1.0)"
   - Provide migration tool download
   - Warn competitive organizers to archive v1.0 replays before upgrading
6. **Test replay compatibility in CI**
   ```rust
   #[test]
   fn test_replay_v1_playback() {
       let v1_replay = load_replay("tests/replays/v1/competitive_match.mbreplay");
       let result = play_replay(v1_replay);
       assert!(result.is_ok(), "v1 replays must still be playable");
   }
   ```

**Detection:**
- v1.0 replay loaded in v2.0 engine → deserialization error or unknown action types
- v2.0 replay loaded in v1.0 engine → deserialization error or unknown action types
- Community reports "my old replays don't work"

**Phase mapping:** Phase 0 (Pre-Development) — Design decision BEFORE implementing RTS features
**Recovery cost:** CRITICAL - Can't recover v1.0 replays if format not versioned

**Sources:**
- Existing v1.0 PITFALLS.md (Pitfall 5: Replay Version Incompatibility)
- [Beyond All Reason: Replays will now download any content needed to launch](https://www.beyondallreason.info/microblogs/137?9f2e8bf2_page=2) - example of versioning solution

---

## Moderate Pitfalls

Mistakes that cause delays or require refactoring, but don't break determinism.

### Pitfall 9: Pathfinding Cache Invalidation Thrashing

**What goes wrong:**
Building under construction. Every tick, construction progress updates. Pathfinding cache invalidates every tick (building's state changed). All cached paths are invalidated 60 times during 60-tick construction. Performance worse than no cache.

**Prevention:**
- **Separate static obstacles from dynamic entities**
  - Static: completed buildings, terrain (never invalidate)
  - Dynamic: units, buildings under construction (don't cache)
- **Cache invalidation by region, not globally**
  - Building at (10, 10) only invalidates paths through sector(10, 10)
  - Paths through distant sectors remain cached
- **Threshold for cache invalidation**
  - Building <50% HP (under construction) → don't cache paths near it
  - Building >50% HP → cache paths (treat as static)

**Phase mapping:** Phase 2 (Pathfinding Optimization) - After basic pathfinding works
**Recovery cost:** LOW - Refine cache invalidation logic

**Sources:**
- [Smart caching for 20x speedups](https://www.sciencedirect.com/science/article/abs/pii/S0921889020304358)

---

### Pitfall 10: Supply Cap Edge Case — Partial Production Refund Desync

**What goes wrong:**
Supply cap is 48/50. Agent queues 3 Marines (3 supply). First Marine completes, supply becomes 49/50. Second Marine completes, supply becomes 50/50. Third Marine blocks (insufficient supply). Agent cancels production (75% refund). But refund calculated on single Marine (37 minerals) vs full queue (112 minerals)? Non-deterministic if implementation is unclear.

**Prevention:**
- **Explicit refund rules**
  - Cancel production: refund 75% of **single unit** cost (not entire queue)
  - Cancel queue: refund 75% of **all units** in queue
- **Test supply cap + cancel edge cases**
  ```rust
  #[test]
  fn test_cancel_production_supply_blocked() {
      // Queue 3 Marines, 2 complete, 1 blocked by supply cap
      // Cancel production → refund 37 minerals (75% of 50)
      let refund = calculate_refund(building.production_queue[2]);
      assert_eq!(refund, 37);
  }
  ```

**Phase mapping:** Phase 2 (Production System) - Edge case testing
**Recovery cost:** LOW - Clarify refund logic, add tests

---

### Pitfall 11: Building Destruction During Production — Lost Units

**What goes wrong:**
Barracks is producing Marine (50% complete, 25 minerals invested). Enemy destroys Barracks. Marine is lost. Player gets no refund. Feels unfair ("I paid for that Marine!").

**Prevention:**
- **Refund invested resources on building destruction**
  ```rust
  if building.is_destroyed() && building.production_queue.len() > 0 {
      let invested = building.production_progress * unit.cost;
      refund_resources(building.team, invested * 0.5); // 50% refund
  }
  ```
- **Or: units under production auto-transfer to nearest building**
  - Barracks destroyed → Marine production continues at other Barracks
  - More complex, but feels better for players
- **Document behavior clearly**
  - PRD states: "Destroying buildings refunds 50% of in-progress production"
  - Or: "Destroying buildings transfers in-progress production to nearest building"

**Phase mapping:** Phase 2 (Production System) - Polish/UX decision
**Recovery cost:** LOW - Add refund logic or transfer logic

---

### Pitfall 12: Worker Harvesting Collision — Multiple Workers Same Patch

**What goes wrong:**
3 workers assigned to same mineral patch (optimal saturation: 2 workers). Workers collide, block each other, harvesting rate drops to 50% efficiency. Players rage: "my workers are stuck!"

**Prevention:**
- **Smart worker assignment**
  - Workers auto-select least-saturated patch within range
  - If patch has 2+ workers, choose different patch
- **Collision avoidance in pathfinding**
  - Workers swap positions if blocking each other
  - Or: workers wait 1 tick if patch is occupied, then try again
- **Visual feedback for saturation**
  - Mineral patch shows "2/2 workers" indicator
  - Agent can see over-saturation and reassign

**Phase mapping:** Phase 1 (Economy) - Worker AI polish
**Recovery cost:** LOW - Improve worker targeting logic

---

### Pitfall 13: Gas Refinery Placement Validation — Overlap with Minerals

**What goes wrong:**
Gas geyser at (10, 10). Mineral patches at (9, 10), (11, 10). Refinery is 2x2, overlaps mineral patches. Placement blocked. Agent can't harvest gas at this expansion.

**Prevention:**
- **Map design: gas geysers don't overlap mineral patches**
  - Verify in map editor: gas geyser + 2x2 Refinery footprint is clear
- **Placement validation allows overlap with resources**
  - Resources are not obstacles (units can walk over them)
  - Refinery can overlap minerals (won't block harvesting)
- **Test placement validation with map generator**
  ```rust
  #[test]
  fn test_refinery_placement_at_expansions() {
      let map = generate_standard_map();
      for expansion in map.expansions {
          let geyser = expansion.gas_geyser;
          assert!(is_placement_valid(geyser, BuildingType::Refinery));
      }
  }
  ```

**Phase mapping:** Phase 1 (Map Design) - Map generation validation
**Recovery cost:** LOW - Adjust map layout or placement rules

---

### Pitfall 14: Upgrade Research During Building Destruction

**What goes wrong:**
Armory is researching Weapons Level 1 (40s, 50% complete, 100 minerals + 100 gas invested). Enemy destroys Armory. Upgrade is lost. Player gets no refund. 200 resources wasted.

**Prevention:**
- **Refund invested resources on building destruction**
  ```rust
  if building.is_destroyed() && building.research_in_progress.is_some() {
      let upgrade = building.research_in_progress.unwrap();
      let invested = building.research_progress * upgrade.cost;
      refund_resources(building.team, invested * 0.5); // 50% refund
  }
  ```
- **Or: research pauses, resumes at any Armory**
  - Team-wide research progress (not building-specific)
  - Destroying one Armory doesn't lose progress
  - More complex, but feels better
- **Document behavior clearly**

**Phase mapping:** Phase 2 (Upgrade System) - Edge case handling
**Recovery cost:** LOW - Add refund logic

---

### Pitfall 15: High Ground Vision Through Cliffs

**What goes wrong:**
Unit on high ground (elevation 1) has vision radius 6. Unit on low ground (elevation 0) is at distance 5, but separated by cliff. High ground unit can see through cliff (no line-of-sight check). Fog-of-war broken.

**Prevention:**
- **Line-of-sight check for elevation changes**
  ```rust
  fn is_visible(viewer: Pos, target: Pos) -> bool {
      let distance = manhattan_distance(viewer, target);
      if distance > viewer.vision_radius { return false; }

      // Check for cliffs blocking LOS
      let ray = bresenham_line(viewer, target);
      for cell in ray {
          if map.elevation(cell) > viewer.elevation && cell != target {
              return false; // Cliff blocks vision
          }
      }
      true
  }
  ```
- **Test cliff vision explicitly**
  ```rust
  #[test]
  fn test_cliff_blocks_vision() {
      let map = Map::with_cliff_at(10, 10);
      let high_unit = Unit::at(5, 10, elevation: 1, vision: 10);
      let low_unit = Unit::at(15, 10, elevation: 0);
      assert!(!is_visible(high_unit.pos, low_unit.pos)); // Blocked by cliff
  }
  ```

**Phase mapping:** Phase 1 (Fog of War) - Elevation mechanics
**Recovery cost:** MEDIUM - Add line-of-sight raycasting

---

## Minor Pitfalls

Mistakes that cause annoyance but are fixable without major refactoring.

### Pitfall 16: Building Construction Animation Desyncs Viewer

**What goes wrong:**
Barracks construction takes 30 seconds (300 ticks). Viewer shows smooth progress bar (0% → 100%). But progress updates only every 10 ticks (server optimization). Progress bar jumps 3.3% every 10 ticks, looks choppy.

**Prevention:**
- **Client-side interpolation**
  - Server sends: construction_start_tick, construction_duration
  - Client interpolates: current_progress = (current_tick - start_tick) / duration
  - Smooth animation even with infrequent updates
- **Already implemented for unit movement in v1.0, reuse for buildings**

**Phase mapping:** Phase 4 (Viewer) - UX polish
**Recovery cost:** LOW - Add interpolation to viewer

---

### Pitfall 17: Production Queue UI Shows Stale Data

**What goes wrong:**
Building has production queue: [Marine, Marine, Marauder]. First Marine completes, queue becomes [Marine, Marauder]. Viewer doesn't update for 1 second (buffering). Player sees stale queue [Marine, Marine, Marauder], issues command to cancel wrong unit.

**Prevention:**
- **Event-driven queue updates**
  - Server sends event: "production_complete, building_id: 0, unit: Marine"
  - Viewer immediately removes first item from queue
  - No waiting for next full state update
- **Already using event system in v1.0, extend for production events**

**Phase mapping:** Phase 4 (Viewer) - Event handling
**Recovery cost:** LOW - Add production events to viewer

---

### Pitfall 18: Resource Counter Overflow (Mineral Cap)

**What goes wrong:**
Player mines 65,000 minerals (u16::MAX = 65,535). Mines 600 more minerals. Counter overflows to 65. Player loses 65,000 minerals.

**Prevention:**
- **Use u32 for resource counters**
  - u32::MAX = 4,294,967,295 (effectively unlimited for 20-minute games)
  - Costs 2 extra bytes per team (negligible)
- **Or: cap resources at 32,767 (u16::MAX / 2)**
  - Display warning: "Resource cap reached"
  - Excess resources wasted (incentivizes spending)
- **Test overflow edge cases**
  ```rust
  #[test]
  fn test_resource_overflow() {
      let mut team = Team { minerals: 65000, gas: 0 };
      team.add_minerals(1000);
      assert!(team.minerals < u32::MAX); // No overflow
  }
  ```

**Phase mapping:** Phase 1 (Economy) - Data type selection
**Recovery cost:** LOW - Change u16 to u32

---

### Pitfall 19: Building Rallies to Invalid Position

**What goes wrong:**
Agent sets Barracks rally point to (50, 50). Later, builds wall at (50, 50). Barracks produces Marine, rallies to (50, 50), but position is blocked. Marine gets stuck.

**Prevention:**
- **Validate rally points when units spawn**
  ```rust
  let rally = building.rally_point;
  let spawn_pos = if is_passable(rally) {
      rally
  } else {
      find_nearest_passable(rally) // Fallback to nearby position
  };
  ```
- **Or: clear rally point when position becomes impassable**
  - When building placed, invalidate rally points overlapping building
  - Agent must re-set rally point

**Phase mapping:** Phase 2 (Production System) - Rally point validation
**Recovery cost:** LOW - Add validation logic

---

### Pitfall 20: Fog-of-War Reveals Building Under Construction

**What goes wrong:**
Enemy starts building Barracks at (50, 50) outside vision. Construction is 10% complete. Player's Scout walks past, sees Barracks for 1 tick, then leaves vision. Player now knows "enemy has Barracks" even though construction is early. Scout should reveal fully-completed buildings, not foundations.

**Prevention:**
- **Buildings invisible until construction >50%**
  - Construction <50%: no vision (can't be seen)
  - Construction >50%: visible (appears in fog-of-war)
- **Or: construction progress visible but building type hidden**
  - "Enemy is constructing something at (50, 50)" (generic)
  - Building type revealed when >50% complete
- **Document behavior in PRD**

**Phase mapping:** Phase 1 (Fog of War) - Design decision
**Recovery cost:** LOW - Adjust visibility rules

---

## Phase-Specific Warnings

| Phase Topic | Likely Pitfall | Mitigation |
|-------------|---------------|------------|
| **Phase 1: Pathfinding** | A* performance cliff on 96x96 + buildings | Budget pathfinding cost early, measure with 100 units + 30 buildings |
| **Phase 1: Economy** | Rush timing too fast, kills strategic depth | Playtest 6-Marine rush vs naked expand, tune build times |
| **Phase 1: Map Expansion** | Visibility map memory/performance blowout | Use reference-counted cells, incremental updates, test 96x96 early |
| **Phase 2: Production Queue** | Non-deterministic ordering with supply cap | Sort buildings by ID before processing production |
| **Phase 2: Building Placement** | Validation order depends on network timing | Buffer commands, sort by (team_id, agent_id), validate in order |
| **Phase 2: Production System** | Building destruction loses in-progress units | Refund 50% of invested resources on destruction |
| **Phase 3: Agent API** | API complexity explosion (13 commands) | Group related commands, provide defaults, tiered API (Bronze/Silver/Gold) |
| **Phase 3: Observer Updates** | Message size blowout (36KB per tick) | Delta compression, binary serialization, only send changes |
| **Phase 0: Pre-Development** | Replay v2.0 incompatible with v1.0 format | Version replay format, keep v1.0 sim available, migration tool |

---

## Cross-Cutting Concerns

### Performance Budgeting Strategy

**Before implementing RTS features, establish performance budgets:**

```rust
// Performance budget for 10Hz tick (100ms)
const TICK_BUDGET_MS: f32 = 100.0;
const PATHFINDING_BUDGET_MS: f32 = 50.0;  // 50% of tick
const VISIBILITY_BUDGET_MS: f32 = 20.0;   // 20% of tick
const PRODUCTION_BUDGET_MS: f32 = 10.0;   // 10% of tick
const COMBAT_BUDGET_MS: f32 = 10.0;       // 10% of tick
const REMAINDER_BUDGET_MS: f32 = 10.0;    // 10% buffer

#[test]
fn test_tick_performance_budget() {
    let start = Instant::now();
    run_tick_with_max_load(); // 100 units, 30 buildings, all moving
    let elapsed = start.elapsed();
    assert!(elapsed.as_millis() < TICK_BUDGET_MS,
            "Tick exceeded budget: {}ms", elapsed.as_millis());
}
```

**Budget testing workflow:**
1. Week 1: Implement pathfinding, measure cost with 100 units
2. Week 2: Implement visibility, measure cost with 96x96 map
3. Week 3: Implement production, measure cost with 30 buildings
4. Each week: if budget exceeded, optimize BEFORE continuing

### Determinism Testing for RTS Features

**Extend existing determinism tests to cover RTS mechanics:**

```rust
#[test]
fn test_determinism_with_production() {
    let seed = 12345;
    let actions = vec![
        Action::Build { unit_id: [0, 0], building_type: Barracks, pos: (10, 10) },
        Action::Produce { building_id: 0, unit_type: Marine },
    ];

    let game1 = run_sim(seed, &actions, 1000);
    let game2 = run_sim(seed, &actions, 1000);

    assert_eq!(game1.final_state(), game2.final_state());
    assert_eq!(game1.buildings.len(), game2.buildings.len());
    assert_eq!(game1.units.len(), game2.units.len());
}

#[test]
fn test_determinism_with_supply_cap_edge_case() {
    // Barracks A and B both complete Marine on tick 100, supply: 49/50
    // Expected: Barracks with lower ID spawns Marine, other blocks
    let seed = 67890;
    let result1 = run_sim(seed, &concurrent_production_actions(), 101);
    let result2 = run_sim(seed, &concurrent_production_actions(), 101);
    assert_eq!(result1.units.len(), result2.units.len());
}

#[test]
fn test_determinism_with_building_placement() {
    // Both teams build Barracks at (50, 50) on tick 50 (overlapping)
    // Expected: Team 0's command processed first (lower team_id)
    let seed = 11111;
    let result1 = run_sim(seed, &overlapping_build_actions(), 51);
    let result2 = run_sim(seed, &overlapping_build_actions(), 51);
    assert_eq!(result1.buildings.len(), result2.buildings.len());
    assert_eq!(result1.buildings[0].team_id, 0); // Deterministic winner
}
```

**Run these tests:**
- On every commit (CI)
- With 100+ random seeds
- Across platforms (x86 Mac, ARM Linux, if targeting multi-platform)

### Balance Testing Workflow

**Iterative balance testing (don't implement all features before testing):**

**Week 1: Economy MVP**
- Implement: workers, minerals, Town Hall
- Test: "Can player reach 12 workers by 2:00?"
- Expected: Yes → economy rate is reasonable

**Week 2: Production MVP**
- Implement: Barracks, Marines
- Test: "6-Marine rush vs naked expand"
  - Rusher: 6 Marines at 2:30
  - Defender: 4 Marines at 2:30 (because spent on expansion)
  - Expected: Defender holds with 50% HP remaining → balanced

**Week 3: Map Expansion**
- Implement: 96x96 map, natural expansion
- Test: "Rush distance timing"
  - Rush distance: 40 seconds of travel
  - Defender prep time: 90 seconds before rush arrives
  - Expected: Defender has 5+ Marines when rush arrives → defendable

**Week 4: Upgrades**
- Implement: Weapons Level 1 (100m, 100g, 40s)
- Test: "Upgrade vs 2 Marines"
  - Upgrade: 200 resources, +1 damage to all units
  - 2 Marines: 100 resources, +16 DPS
  - Expected: Upgrade better for 10+ unit armies → viable choice

**Week 5: Full System Test**
- Test: "Rush vs expand vs tech"
  - Rush: 6-Marine push at 2:30
  - Expand: 12 workers, 4 Marines at 2:30
  - Tech: 6 Marines + Weapons 1 at 3:00
  - Expected: All three strategies win ~33% of games → balanced

---

## Recovery Costs Summary

| Pitfall | Recovery Cost | Reason |
|---------|---------------|---------|
| Pathfinding performance cliff | HIGH | Requires algorithmic change (hierarchical A*, flow fields) |
| Production queue non-determinism | MEDIUM | Refactor processing to sort by ID |
| Building placement order non-determinism | MEDIUM | Refactor command processing architecture |
| Balance dead-on-arrival | MEDIUM | Requires playtesting + tuning (no code change if externalized) |
| Map expansion memory blowout | MEDIUM | Refactor visibility to use reference counting |
| Agent API complexity explosion | MEDIUM | Requires API redesign, backwards compatibility |
| Observer message size blowout | LOW | Add delta compression + binary serialization |
| Replay v2.0 incompatibility | CRITICAL | Can't recover v1.0 replays if not versioned |
| Pathfinding cache thrashing | LOW | Refine cache invalidation logic |
| Supply cap edge cases | LOW | Clarify refund logic, add tests |
| Building destruction during production | LOW | Add refund logic |
| Worker harvesting collision | LOW | Improve worker targeting logic |
| Gas refinery placement | LOW | Adjust map layout or placement rules |
| Upgrade research during destruction | LOW | Add refund logic |
| High ground vision through cliffs | MEDIUM | Add line-of-sight raycasting |

**Critical/High-cost pitfalls must be addressed in Phase 0-1.** Low-cost issues can be deferred to polish phase.

---

## Sources and References

**Primary sources (HIGH confidence):**
- Existing v1.0 PITFALLS.md (determinism, agent API, replay versioning)
- MoltBots v1.0 architecture (bevy_ecs, fixed-point math, BTreeMap, event LOD)
- StarCraft pathfinding: [Patrick Wyatt: The StarCraft path-finding hack](https://www.codeofhonor.com/blog/the-starcraft-path-finding-hack)
- RTS pathfinding research: [Group Pathfinding & Movement in RTS Style Games](https://www.gamedeveloper.com/programming/group-pathfinding-movement-in-rts-style-games)
- Fog-of-war implementation: [RTS Fog of War – jdxdev](https://www.jdxdev.com/blog/2022/06/08/rts-fog-of-war/)

**Secondary sources (MEDIUM confidence):**
- RTS balance challenges: [Dev Journal: The Challenge of Balancing an RTS](https://www.stardock.com/games/article/487949/dev-journal-the-challenge-of-balancing-an-rts)
- Agent API design: [Building an RTS where you issue orders to AI agents](https://www.seangoedecke.com/wargame-agents/)
- Performance optimization: [An efficient RRT cache method in dynamic environments](https://www.sciencedirect.com/science/article/abs/pii/S0921889020304358)

**Tertiary sources (LOW confidence, WebSearch only):**
- Observer pattern: [Observer · Design Patterns Revisited · Game Programming Patterns](https://www.gameprogrammingpatterns.com/observer.html)
- Flow fields: [RTS Pathfinding 1 – Flowfields](https://www.jdxdev.com/blog/2020/05/03/flowfields/)
- Replay versioning: [Beyond All Reason: Replays will now download any content needed](https://www.beyondallreason.info/microblogs/137?9f2e8bf2_page=2)

**Recommended validation:**
- Benchmark pathfinding with Rust `criterion` crate (measure A* cost on 96x96 with obstacles)
- Review StarCraft II/Age of Empires 2 rush timings for balance reference
- Consult Rust game engine docs (`bevy_ecs` 0.18.0) for query ordering guarantees

---

## Conclusion

Adding RTS mechanics to an existing deterministic system is **riskier than building from scratch** because you must preserve existing determinism while adding complex interdependent features. The four non-negotiables:

1. **Performance budgeting from Day 1** (pathfinding will be your bottleneck, measure early)
2. **Deterministic ordering everywhere** (production queues, building placement, command processing)
3. **Balance testing with realistic scale** (100 units, 96x96 map, not 10 units on 64x64)
4. **Replay versioning before v2.0 ships** (can't recover v1.0 replays after the fact)

**Highest priority pitfalls** (must address in Phase 0-1):
- Replay versioning (Phase 0: design before implementing)
- Pathfinding performance budgeting (Phase 1: measure with realistic scale)
- Production queue deterministic ordering (Phase 1: sort by ID)
- Building placement deterministic validation (Phase 1: buffer + sort commands)
- Balance playtesting (Phase 1: test rush timing after economy MVP)

Address these in Phase 0-1 architecture or face expensive rewrites later. **Prevention is 100x cheaper than recovery.**
