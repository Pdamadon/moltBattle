---
phase: 34-game-balance-map-agent-prompt
verified: 2026-02-20T00:00:00Z
status: passed
score: 14/14 must-haves verified
---

# Phase 34: Game Balance, Map & Agent Prompt Verification Report

**Phase Goal:** Slower simulation, randomized resources, complete game reference card
**Verified:** 2026-02-20T00:00:00Z
**Status:** PASSED
**Re-verification:** No — initial verification

---

## Goal Achievement

### Observable Truths

| #  | Truth                                                               | Status     | Evidence                                                                               |
|----|---------------------------------------------------------------------|------------|----------------------------------------------------------------------------------------|
| 1  | All unit move_speed values are halved compared to Phase 33          | VERIFIED   | git diff confirms: Worker 0.4->0.2, Marine 0.4->0.2, Tank 0.25->0.125, Scout 0.75->0.375, Disruptor/Sniper 0.28->0.14, all exact halves |
| 2  | All unit attack_cooldown values are increased ~50%                  | VERIFIED   | Worker 10->15 (+50%), Marine 7->11 (+57%), Marauder 10->15 (+50%), Tank 10->15 (+50%), Firebat 8->12 (+50%), Scout 5->8 (+60%), Disruptor 15->23 (+53%), Sniper 20->30 (+50%) — all within "~50%" spec |
| 3  | Worker harvest/deposit/gas durations increased ~50%                 | VERIFIED   | balance.ron: harvest_duration 10->15 (+50%), deposit_duration 4->6 (+50%), gas_harvest_duration 12->18 (+50%) |
| 4  | Unit and building build_time values increased ~50%                  | VERIFIED   | Worker 100->150, Marine 120->180, Marauder 180->270, Tank 250->380 (52%, rounded), Firebat 200->300, Scout 80->120, Disruptor 300->450, Sniper 220->330; buildings TownHall 100->150, Barracks 60->90, Armory 80->120, TechLab 100->150, Refinery 40->60, Turret 40->60, SupplyDepot 50->75, Watchtower 30->45 |
| 5  | Upgrade research_time values increased ~50%                         | VERIFIED   | balance.ron: weapon/armor[0] 400->600, [1] 500->750, [2] 600->900; StimPack 300->450, SiegeMode 300->450, Cloak 400->600 |
| 6  | balance.ron move_speed_thousandths sync with unit.rs * 1000        | VERIFIED   | All 8 values confirmed: Worker=200, Marine=200, Marauder=160, Tank=125, Firebat=180, Scout=375, Disruptor=140, Sniper=140 — all exact matches |
| 7  | Mineral patches randomized within zones using SimRng (ChaCha8)      | VERIFIED   | setup.rs lines 245-259: random_positions_in_zone called with &mut sim_rng.rng for 5 zone sets; SimRng wraps ChaCha8Rng seeded from u64 |
| 8  | Gas geyser positions randomized within zones using SimRng           | VERIFIED   | setup.rs lines 261-276: gas positions generated after minerals, passing mineral positions as `existing` for min-distance 3 |
| 9  | Team 1 resource positions are mirror-symmetric to Team 0 (95 - x)  | VERIFIED   | setup.rs line 282: `let mirror = \|pos: &(usize, usize)\| (95 - pos.0, pos.1);` — used for all team-specific resources |
| 10 | Mid-map contested resource zones exist with mineral patches         | VERIFIED   | setup.rs lines 241-242: mid_north_zone=(40,24,56,34), mid_south_zone=(40,62,56,72), each spawns 3 mineral patches + 1 gas geyser, NOT mirrored |
| 11 | System prompt has complete stats for all 8 unit types               | VERIFIED   | Unit reference table confirmed: HP, Spd, Dmg, Rng, Cool, Vis, Cost, Sup, Armor, DmgType all correct vs unit.rs; Tank/Scout speeds rounded intentionally (0.125->0.13, 0.375->0.38) |
| 12 | System prompt includes damage type matrix and tech tree             | VERIFIED   | Damage multiplier table present (Normal/Concussive/Explosive/Fire/Piercing vs Light/Armored/Structure); tech tree: TownHall -> Barracks -> Armory -> TechLab |
| 13 | System prompt has correct win condition, no VP/CP/tick-12000        | VERIFIED   | "Destroy ALL enemy buildings to win instantly. Time limit (24000 ticks = 40 min) = DRAW with no winner." Zero occurrences of VP, victory point, control point, 12000 ticks |
| 14 | WorldModel and llm_agent.py free of vestigial VP/CP code            | VERIFIED   | grep confirmed zero hits for ControlPointState, control_points, victory_point, final_vp, cp_owners in both agents/world_model.py and agents/llm_agent.py |

**Score:** 14/14 truths verified

---

### Required Artifacts

| Artifact                       | Expected                                  | Status     | Details                                              |
|--------------------------------|-------------------------------------------|------------|------------------------------------------------------|
| `src/components/unit.rs`       | Halved speeds, +50% cooldowns             | VERIFIED   | 447 lines; 8 unit types with confirmed new values     |
| `data/balance.ron`             | Synced speeds, +50% timers                | VERIFIED   | 229 lines; all values confirmed correct               |
| `src/simulation/setup.rs`      | Seeded RNG placement, mirror symmetry     | VERIFIED   | 471 lines; random_positions_in_zone, mirror helper, mid-map zones |
| `agents/llm_agent.py`          | Complete reference card, no VP/CP         | VERIFIED   | 1185 lines; build_system_prompt with 8-section reference card |
| `agents/world_model.py`        | ControlPointState removed                 | VERIFIED   | 567 lines; no CP/VP class or attributes present       |

---

### Key Link Verification

| From                           | To                         | Via                                        | Status   | Details                                                |
|--------------------------------|----------------------------|--------------------------------------------|----------|--------------------------------------------------------|
| `setup.rs` resource placement  | `SimRng` (ChaCha8)         | `world.remove_resource::<SimRng>()`        | VERIFIED | SimRng removed from World, passed to random_positions_in_zone, re-inserted after |
| `random_positions_in_zone`     | `GameMap::is_walkable`     | map reference passed to function           | VERIFIED | Line 41: `if map.is_walkable(x, y) && distance_check` |
| `build_system_prompt`          | unit.rs stats              | hardcoded matching values                  | VERIFIED | All 8 units' HP/DMG/RNG/COOL/VIS match unit.rs exactly |
| `build_system_prompt`          | balance.ron build times    | hardcoded matching values                  | VERIFIED | All 8 buildings' costs/build times match balance.ron exactly |
| `llm_agent.py` import          | `world_model.py`           | `from world_model import WorldModel, ...`  | VERIFIED | Imports WorldModel, UnitState, BuildingState, ProductionQueueState — no ControlPointState |

---

### Requirements Coverage

| Requirement                              | Status     | Notes                                                      |
|------------------------------------------|------------|------------------------------------------------------------|
| Halved unit move speeds                  | SATISFIED  | All 8 units exactly halved; confirmed via git diff         |
| Increased attack cooldowns ~50%          | SATISFIED  | All within expected range; rounding matches plan spec      |
| Increased economy/production timers ~50% | SATISFIED  | Harvest, deposit, gas, build, research all confirmed       |
| balance.ron/unit.rs sync                 | SATISFIED  | move_speed_thousandths = speed * 1000 for all 8 units      |
| Seeded random resource placement         | SATISFIED  | ChaCha8 via SimRng, deterministic from seed                |
| Mirror symmetry for team resources       | SATISFIED  | (95-x, y) formula applied consistently                     |
| Mid-map contested zones                  | SATISFIED  | 2 zones, 3 mineral + 1 gas each, NOT mirrored              |
| Complete agent system prompt             | SATISFIED  | 8 units, damage matrix, tech tree, 8 buildings, 7 abilities, 3-tier upgrades |
| Correct win condition                    | SATISFIED  | Building elimination or draw; no VP/control points         |
| VP/CP code removal                       | SATISFIED  | Zero remnants in agents/world_model.py and agents/llm_agent.py |

---

### Anti-Patterns Found

None. No TODO/FIXME/placeholder patterns found in modified files. No stub implementations detected.

---

### Test Status

- **299 tests pass** (unchanged from end-of-phase report)
- **1 pre-existing failure:** `replay::snapshot::tests::test_unit_serialization` — expects 22 units (10 combat + 12 workers) but setup now spawns only 12 workers (no starting combat units). Documented in STATE.md as a pre-existing failure unrelated to Phase 34 changes. This test was failing before Phase 34 began.

---

### Human Verification Required

None. All phase goals are structurally verifiable in code. No visual, real-time, or external service aspects require human testing for this phase.

---

## Gaps Summary

No gaps. All 14 must-haves are fully verified:

- **34-01 (Balance):** All 8 unit speeds exactly halved; all cooldowns increased ~50% with integer rounding matching plan spec; balance.ron perfectly synced; economy/build/research timers all +50%; 299/300 tests pass (1 pre-existing failure pre-dates Phase 34).

- **34-02 (Map/Resources):** `random_positions_in_zone` helper exists and is wired to `SimRng` (ChaCha8 seeded from match seed); 5 mineral zones + 5 gas zones generated; mirror formula `(95-x, y)` applied to all team-specific resources; mid-map north/south contested zones spawn non-mirrored resources; walkability and min-distance constraints enforced with 100-retry fallback.

- **34-03 (Agent Prompt):** System prompt `build_system_prompt()` contains complete 8-unit reference table with all stats matching `unit.rs`; damage multiplier matrix present; tech tree present; all 8 buildings with correct costs/build times/prereqs/produces; all 7 abilities with research costs; win condition is building elimination only with "DRAW" on time limit; zero VP/CP/tick-12000 references; `ControlPointState` fully removed from `world_model.py`; `llm_agent.py` no longer imports it.

---

_Verified: 2026-02-20T00:00:00Z_
_Verifier: Claude (gsd-verifier)_
