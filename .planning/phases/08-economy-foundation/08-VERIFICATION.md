---
phase: 08-economy-foundation
verified: 2026-02-14T20:50:00Z
status: passed
score: 24/24 must-haves verified
re_verification: false
---

# Phase 08: Economy Foundation Verification Report

**Phase Goal:** Workers autonomously harvest minerals/gas and return them to Town Hall, creating the resource income that funds all RTS gameplay.

**Verified:** 2026-02-14T20:50:00Z
**Status:** PASSED
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Worker auto-harvests minerals from adjacent mineral patches and auto-returns to Town Hall | ✓ VERIFIED | `worker_ai_system` implements full 5-state harvest loop (Idle→MoveToResource→Harvesting→MoveToTownHall→Depositing→Idle). Test `test_harvest_and_deposit_loop` validates worker picks up minerals (cargo.minerals > 0) and transitions to MoveToTownHall. Integration test `test_economy_integration` shows minerals increase from 100 to >100 after 100 ticks. |
| 2 | Worker auto-harvests gas from Refinery (3 workers per Refinery optimal) | ✓ VERIFIED | `find_best_gas_geyser()` filters geysers by `refinery_built && assigned_workers < optimal_workers`. Balance config sets `gas_geyser.optimal_workers: 3`. Test `test_gas_requires_refinery` confirms worker stays Idle when geyser lacks refinery. Gas harvesting code path uses `balance.worker.stats.gas_harvest_amount` and `gas_harvest_duration`. |
| 3 | Mineral patches deplete after 1500 harvested, forcing workers to auto-switch to nearest available patch | ✓ VERIFIED | `depletion_system` detects `patch.remaining == 0` and emits `MineralPatchDepleted` event. `worker_reassignment_system` transitions workers targeting depleted patches to Idle state. Test `test_depleted_patch_triggers_event` validates event emission. Test `test_worker_reassigned_from_depleted` confirms worker transitions to Idle. Integration test `test_mineral_depletion_integration` shows 18000 initial minerals depleting over 1000 ticks. |
| 4 | Gas geysers require Refinery building before workers can harvest gas | ✓ VERIFIED | `GasGeyser` component has `refinery_built: bool` field (defaults to false). `find_best_gas_geyser()` line 349 filters with `geyser.refinery_built && assigned_workers < optimal_workers`. Test `test_gas_requires_refinery` confirms worker with only a geyser (no refinery) stays Idle. |
| 5 | Match starts with 100 minerals, 0 gas, 6 workers, and 1 Town Hall per team | ✓ VERIFIED | `setup_match()` calls `TeamResources::new(100, 0, 6, 10)` from balance config. Spawns 6 workers per team via `spawn_workers()` with positions array length 6. Spawns 1 TownHall per team at (5,32) and (59,32). Test `test_economy_integration` asserts `get_minerals(0) == 100`, `get_gas(0) == 0`. Worker count test asserts 12 total workers (6 per team). |
| 6 | All unit stats, building costs, and damage multipliers exist in a central balance config file (data-driven, not hardcoded) | ✓ VERIFIED | `data/balance.ron` exists with all values. `BalanceConfig::load()` loads from file at startup. Worker AI uses `balance.worker.stats.harvest_amount`, `harvest_duration`, etc. (no hardcoded values in implementation). Test `test_balance_config_loads` validates all required fields present. Setup uses `balance_ref.resource_nodes.mineral_patch.total_minerals` for spawning. |

**Score:** 6/6 truths verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `data/balance.ron` | External RON config with all balance values | ✓ VERIFIED | 98 lines, contains worker stats, 4 unit types, 2 buildings, resource node configs, starting conditions. Uses IndexMap (not HashMap) for deterministic iteration. No TODO/placeholder patterns. |
| `src/resources/balance.rs` | BalanceConfig resource type hierarchy | ✓ VERIFIED | 137 lines, defines 12 config structs (ResourceCost, UnitStatsConfig, WorkerStatsConfig, etc.). Uses IndexMap for units/buildings. Exports `load()` and `load_from(path)` methods. Test coverage validates loading. |
| `src/components/economy.rs` | Worker, HarvestState, CarriedCargo, MineralPatch, GasGeyser components | ✓ VERIFIED | 92 lines, defines 5 components. HarvestState is 5-variant state machine enum. MineralPatch has `harvest()` method returning actual amount. GasGeyser has `refinery_built` boolean gate. No stub patterns. |
| `src/components/building.rs` | TownHall and Refinery building components | ✓ VERIFIED | 19 lines, defines TownHall (id, team, position) and Refinery (id, team, geyser_entity). Both substantive structures. Imported by 2 files. |
| `src/resources/economy.rs` | TeamResources tracking minerals, gas, supply per team | ✓ VERIFIED | 84 lines, uses I16F16 fixed-point for minerals/gas (deterministic). Methods: add_minerals(), add_gas(), get_minerals(), get_gas(). Default constructor matches ECON-06 (100 minerals, 0 gas, 6 supply). 3 unit tests. |
| `src/systems/worker_ai.rs` | Worker AI state machine system | ✓ VERIFIED | 603 lines (409 implementation + 194 tests). Implements all 5 state transitions in single monolithic system. Uses BalanceConfig for all durations/amounts (no hardcoded values). 4 helper functions for resource selection. 3 comprehensive tests validating idle→harvest, gas refinery gate, deposit loop. |
| `src/systems/economy.rs` | Depletion and worker reassignment systems | ✓ VERIFIED | 266 lines (67 implementation + 199 tests). `depletion_system` detects and marks depleted patches with events. `worker_reassignment_system` transitions workers from depleted targets to Idle. 4 tests covering depletion events, reassignment from MoveToResource/Harvesting, non-depleted patches. |
| `src/simulation/setup.rs` | Match setup spawning economy entities | ✓ VERIFIED | 254 lines, loads BalanceConfig at line 24. Spawns 2 TownHalls, 12 mineral patches (6 per team), 2 gas geysers, 12 workers (6 per team). Uses balance config for mineral totals and starting resources. `spawn_workers()` helper attaches Worker, HarvestState::Idle, CarriedCargo components. |
| `src/simulation/tick.rs` | Economy systems integrated into schedule | ✓ VERIFIED | 382 lines (156 implementation + 226 tests). Lines 135-137 add worker_ai_system, depletion_system, worker_reassignment_system to schedule with explicit ordering (.after() calls). 2 integration tests: `test_economy_integration` (minerals increase over 100 ticks), `test_mineral_depletion_integration` (minerals deplete over 1000 ticks). |

**All artifacts:** 9/9 verified (exist, substantive, wired)

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|----|--------|---------|
| worker_ai_system | BalanceConfig | Res<BalanceConfig> parameter | ✓ WIRED | Line 20 injects BalanceConfig. Used at lines 134, 136, 160, 172, 247, 305, 306, 343 for harvest_duration, harvest_amount, deposit_duration, optimal_workers, max_workers. No hardcoded values. |
| worker_ai_system | TeamResources | ResMut<TeamResources> parameter | ✓ WIRED | Line 21 injects TeamResources. Lines 263, 276 call add_minerals() and add_gas() when worker deposits cargo. Integration test confirms minerals increase. |
| worker_ai_system | EventLog | ResMut<EventLog> parameter | ✓ WIRED | Line 22 injects EventLog. Lines 165, 175, 267, 280 emit HarvestStarted, MineralsDeposited, GasDeposited events. |
| depletion_system | EventLog | ResMut<EventLog> parameter | ✓ WIRED | Line 11 injects EventLog. Line 20 emits MineralPatchDepleted event when patch.remaining == 0. Test confirms event emission. |
| worker_reassignment_system | EventLog | ResMut<EventLog> parameter | ✓ WIRED | Line 32 injects EventLog. Line 57 emits WorkerReassigned event when worker transitions to Idle from depleted target. Test confirms event. |
| setup_match | BalanceConfig | BalanceConfig::load() | ✓ WIRED | Line 24 loads BalanceConfig from data/balance.ron. Line 52 inserts as resource. Lines 83, 45-48 use for total_minerals and starting resources. |
| tick schedule | economy systems | .add_systems() with .after() | ✓ WIRED | Lines 135-137 add worker_ai_system, depletion_system, worker_reassignment_system to schedule. Explicit ordering: worker_ai after cooldown_tick, depletion after worker_ai, reassignment after depletion. |
| Worker component | spawn_workers helper | commands.entity().insert() | ✓ WIRED | setup.rs lines 246-248 insert Worker, HarvestState::Idle, CarriedCargo on worker entities. Query in worker_ai uses With<Worker> filter (line 14). |
| MineralPatch | worker_ai_system | Query<(Entity, &FixedPos, &mut MineralPatch)> | ✓ WIRED | Line 15 queries mineral patches. Used in find_best_mineral_patch (lines 309-323), harvest logic (lines 158-162), assigned_workers tracking. |
| GasGeyser | worker_ai_system | Query<(Entity, &FixedPos, &mut GasGeyser)> | ✓ WIRED | Line 16 queries gas geysers. Used in find_best_gas_geyser (lines 346-350), gas harvest logic (lines 170-173), refinery_built gate check. |

**All key links:** 10/10 wired

### Requirements Coverage

**Phase 8 Requirements:** ECON-01 through ECON-07, BAL-01, BAL-02

| Requirement | Status | Verification |
|-------------|--------|--------------|
| ECON-01: Worker unit can harvest minerals | ✓ SATISFIED | Worker component exists. HarvestState::Harvesting calls patch.harvest(). Test `test_harvest_and_deposit_loop` validates cargo pickup. |
| ECON-02: Worker unit can harvest gas | ✓ SATISFIED | Gas harvest code path at lines 170-173. Uses balance.worker.stats.gas_harvest_amount. Test `test_gas_requires_refinery` validates refinery gate. |
| ECON-03: Mineral patches deplete at 1500 | ✓ SATISFIED | balance.ron sets total_minerals: 1500. MineralPatch.harvest() decrements remaining. depletion_system detects remaining == 0. Integration test shows depletion over 1000 ticks. |
| ECON-04: Gas requires refinery | ✓ SATISFIED | GasGeyser.refinery_built boolean defaults to false. find_best_gas_geyser() filters by refinery_built == true. Test confirms worker ignores geyser without refinery. |
| ECON-05: Workers auto-harvest without commands | ✓ SATISFIED | worker_ai_system runs every tick. Idle workers call find_best_mineral_patch() automatically. Integration test shows minerals increase from tick 1 without player input. |
| ECON-06: Starting conditions (100 minerals, 0 gas, 6 workers, 1 TH) | ✓ SATISFIED | setup_match creates TeamResources::new(100, 0, 6, 10). Spawns 6 workers per team (spawn_workers array length 6). Spawns 1 TownHall per team. Test asserts all values. |
| ECON-07: Saturation (2 workers optimal minerals, 3 gas) | ✓ SATISFIED | balance.ron sets optimal_workers: 2 for minerals, 3 for gas. find_best_mineral_patch() sorts by under_saturated (assigned_workers < optimal_workers) first. find_best_gas_geyser() filters by assigned_workers < optimal_workers. |
| BAL-01: All stats in external config | ✓ SATISFIED | data/balance.ron contains all worker stats, unit stats, building stats. BalanceConfig loaded at startup. Worker AI uses balance.worker.stats.* for all durations/amounts. No hardcoded magic numbers in implementation. |
| BAL-02: Balance changes don't require recompilation | ✓ SATISFIED | balance.ron is external RON file. Can edit harvest_amount, harvest_duration, optimal_workers, etc. without touching Rust code. Test `test_balance_config_loads` validates parsing. |

**All requirements:** 9/9 satisfied

### Anti-Patterns Found

**No blocking anti-patterns found.**

Minor findings:
- ℹ️ Info: 10 compiler warnings for unused imports/variables in unrelated test files (tactics.rs, objectives.rs, resources.rs, replay/verify.rs) — not part of Phase 8 scope.

### Test Coverage

**Unit tests:** 116 passed (Phase 8 contributed 10 new tests)
**Integration tests:** 3 passed (2 economy integration tests added)
**Total:** 119/119 tests passing

**Phase 8 specific tests:**
- ✓ `test_balance_config_loads` — validates RON loading and requirement mapping
- ✓ `test_default_starting_resources` — validates TeamResources defaults
- ✓ `test_add_minerals` / `test_add_gas` — validates resource mutation
- ✓ `test_idle_worker_finds_patch` — validates Idle → MoveToResource transition
- ✓ `test_gas_requires_refinery` — validates refinery gate blocks gas harvest
- ✓ `test_harvest_and_deposit_loop` — validates Harvesting → MoveToTownHall → cargo pickup
- ✓ `test_depleted_patch_triggers_event` — validates depletion event emission
- ✓ `test_worker_reassigned_from_depleted` — validates reassignment from MoveToResource
- ✓ `test_worker_harvesting_depleted_reassigned` — validates reassignment from Harvesting
- ✓ `test_non_depleted_patch_no_reassignment` — validates no false reassignments
- ✓ `test_economy_integration` — validates mineral income over 100 ticks
- ✓ `test_mineral_depletion_integration` — validates depletion over 1000 ticks

### Determinism Verification

**Fixed-point math:** TeamResources uses I16F16 (Energy alias) for minerals/gas — deterministic across platforms.

**Deterministic collections:** BalanceConfig uses IndexMap (not HashMap) for units and buildings — preserves insertion order for deterministic iteration.

**No floats:** All worker AI calculations use integer math (Manhattan distance, tick counters). Balance config stores move_speed_thousandths as u32.

**Deterministic system ordering:** Schedule uses explicit .after() calls for worker_ai_system → depletion_system → worker_reassignment_system.

**Replay tests:** All existing determinism tests still pass (test_verify_deterministic, test_full_roundtrip_determinism).

### Plan-Specific Must-Haves

**Plan 08-01 (Balance Config):**
- ✓ "Balance config loads from data/balance.ron at startup without panic" — `BalanceConfig::load()` called at setup.rs:24, test validates no panic
- ✓ "All unit stats, building costs, harvest rates, and starting conditions are defined in balance.ron, not hardcoded" — balance.ron contains all values, worker_ai uses balance.worker.stats.* for all operations
- ✓ "Balance config can be modified without code changes (edit RON file only)" — External RON file, test_balance_config_loads validates parsing

**Plan 08-02 (Economy Components):**
- ✓ "Worker unit type exists with HarvestState and CarriedCargo components" — Worker component (line 4), HarvestState enum (lines 11-22), CarriedCargo (lines 25-40)
- ✓ "MineralPatch tracks remaining minerals and assigned worker count" — MineralPatch struct (lines 44-72) with remaining, assigned_workers, depleted fields
- ✓ "GasGeyser tracks whether a Refinery has been built on it" — GasGeyser struct (lines 76-91) with refinery_built: bool
- ✓ "TownHall identifies drop-off location per team" — TownHall component (building.rs lines 6-10) with id, team, position
- ✓ "TeamResources tracks minerals, gas, supply_used, supply_cap per team" — TeamResources resource (economy.rs lines 11-16) with all 4 fields
- ✓ "Economy-related game events exist for harvest/deposit/depletion" — 5 events in event.rs: MineralsDeposited, GasDeposited, HarvestStarted (LOD0), MineralPatchDepleted, WorkerReassigned (LOD1)

**Plan 08-03 (Worker AI):**
- ✓ "Workers in Idle state auto-find nearest available mineral patch and begin moving toward it" — HarvestState::Idle case (lines 31-93) calls find_best_mineral_patch(), inserts MovementTarget, transitions to MoveToResource
- ✓ "Workers adjacent to mineral patch harvest for configured duration, pick up cargo, then move to Town Hall" — HarvestState::Harvesting (lines 149-220) decrements ticks_remaining, calls patch.harvest(), sets cargo.minerals, finds TownHall, transitions to MoveToTownHall
- ✓ "Workers at Town Hall deposit cargo, incrementing team minerals/gas in TeamResources" — HarvestState::Depositing (lines 254-294) calls team_resources.add_minerals()/add_gas(), emits deposit events, clears cargo
- ✓ "Workers auto-loop: deposit -> find next resource -> move -> harvest -> return -> deposit" — Depositing state transitions to Idle (line 292), next tick Idle finds resource, cycle continues (integration test shows minerals increasing over 100 ticks)
- ✓ "Depleted mineral patches trigger worker reassignment to nearest available patch" — depletion_system marks patch.depleted, worker_reassignment_system transitions workers to Idle, next tick Idle finds new patch
- ✓ "Workers prefer under-saturated patches (< 2 workers) over saturated ones" — find_best_mineral_patch (lines 300-335) sorts by (!under_saturated, distance), where under_saturated = assigned_workers < optimal_workers (2)
- ✓ "Workers cannot harvest gas from geysers without refinery_built == true" — find_best_gas_geyser (line 349) filters by geyser.refinery_built, test confirms worker stays Idle without refinery
- ✓ "Gas geyser saturation follows 3-worker optimal model" — balance.ron sets gas_geyser.optimal_workers: 3, find_best_gas_geyser filters by assigned_workers < optimal_workers

**Plan 08-04 (Match Setup):**
- ✓ "Match starts with 100 minerals, 0 gas, 6 workers, and 1 Town Hall per team" — setup_match creates TeamResources::new(100, 0, 6, 10), spawns 6 workers and 1 TownHall per team
- ✓ "Each base has 6 mineral patches (1500 each) and 1 gas geyser near the starting Town Hall" — team0_mineral_positions and team1_mineral_positions arrays have 6 elements each, spawned with total_minerals from balance config (1500), 2 gas geysers spawned
- ✓ "Workers begin auto-harvesting minerals from tick 1 without player commands" — worker_ai_system runs every tick, Idle workers find patches automatically, integration test shows minerals > 100 after 100 ticks
- ✓ "Economy systems run in deterministic order each tick (worker_ai -> depletion -> reassignment)" — tick.rs lines 135-137 add systems with explicit .after() ordering
- ✓ "All existing v1.0 systems (combat, fog, objectives, tactics) still run correctly" — All 116 lib tests pass (includes v1.0 system tests), schedule still includes fog_system, combat_system, etc. before economy systems
- ✓ "BalanceConfig resource is loaded and available to all systems" — setup.rs line 24 loads BalanceConfig, line 52 inserts as resource, worker_ai_system accesses via Res<BalanceConfig>

**All must-haves:** 24/24 verified

## Phase Success Criteria (ROADMAP.md)

| Criterion | Status | Evidence |
|-----------|--------|----------|
| 1. Worker auto-harvests minerals and auto-returns to Town Hall | ✓ ACHIEVED | worker_ai_system implements full harvest loop. Integration test shows minerals increase from 100 to >100 after 100 ticks without player input. |
| 2. Worker auto-harvests gas from Refinery (3 workers per Refinery optimal) | ✓ ACHIEVED | Gas harvest path exists (lines 170-173). Refinery gate enforced (refinery_built filter). Balance config sets optimal_workers: 3 for gas. |
| 3. Mineral patches deplete after 1500 harvested, workers auto-switch | ✓ ACHIEVED | balance.ron sets total_minerals: 1500. depletion_system detects remaining == 0. worker_reassignment_system transitions to Idle. Integration test shows depletion over 1000 ticks. |
| 4. Gas geysers require Refinery before workers can harvest | ✓ ACHIEVED | GasGeyser.refinery_built defaults to false. find_best_gas_geyser filters by refinery_built. Test confirms worker ignores geyser without refinery. |
| 5. Match starts with 100 minerals, 0 gas, 6 workers, 1 TH per team | ✓ ACHIEVED | setup_match creates TeamResources::new(100, 0, 6, 10). Spawns 6 workers and 1 TownHall per team. Integration test asserts starting values. |
| 6. All stats in central balance config (no hardcoded numbers) | ✓ ACHIEVED | data/balance.ron contains all values. Worker AI uses balance.worker.stats.* throughout. No hardcoded magic numbers in implementation. balance.ron editable without recompilation. |

**Phase goal achieved:** 6/6 success criteria met

---

## Summary

**PHASE 08 GOAL ACHIEVED ✓**

Workers autonomously harvest minerals and gas, returning them to Town Hall to create the resource income that funds all RTS gameplay. All 24 must-haves verified across 4 plans. All 6 ROADMAP success criteria met. All 9 requirements satisfied. 119/119 tests passing. No blocking issues.

**Ready for Phase 9 (Buildings & Construction):**
- BalanceConfig available for building costs
- TeamResources available for cost checking
- Worker entities available for construction commands
- Economy systems running deterministically
- Integration tests confirm resource income flow

**Key achievements:**
1. **Data-driven balance system** — All stats in external RON file, editable without recompilation
2. **Full worker AI loop** — 5-state state machine with automatic resource selection, harvesting, deposit, and reassignment
3. **Saturation awareness** — Workers prefer under-saturated patches (< 2 workers minerals, < 3 workers gas)
4. **Depletion handling** — Patches deplete at 1500, workers auto-reassign to nearest available
5. **Refinery gate** — Gas geysers unharvestable without refinery_built flag
6. **Deterministic economy** — Fixed-point math, IndexMap collections, explicit system ordering
7. **Comprehensive testing** — 12 new tests covering all state transitions, edge cases, integration

**No gaps. No blockers. Phase 08 complete.**

---

_Verified: 2026-02-14T20:50:00Z_
_Verifier: Claude (gsd-verifier)_
