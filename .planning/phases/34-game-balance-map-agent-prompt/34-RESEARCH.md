# Phase 34: Game Balance, Map & Agent Prompt - Research

**Researched:** 2026-02-20
**Domain:** Rust simulation tuning, map generation, LLM prompt engineering
**Confidence:** HIGH

## Summary

Phase 34 covers five requirements across three domains: simulation speed tuning (BALN-01), map resource randomization (MAP-01, MAP-02), and LLM agent prompt enrichment (AGNT-01, AGNT-02). All work modifies existing code -- no new crates, no new Python dependencies.

The simulation already runs at 10Hz with a 100ms tick delay. BALN-01 requires slowing unit movement and combat by adjusting numeric values in hardcoded stats (`UnitType::stats()` in `src/components/unit.rs`) and the RON balance config (`data/balance.ron`). Movement speeds are expressed as `Vel::from_num(X)` where X is grid-cells-per-tick, and attack cooldowns are integer tick counts.

Resource randomization (MAP-01, MAP-02) requires replacing the hardcoded mineral/gas positions in `src/simulation/setup.rs` with seeded-RNG placement using the existing `SimRng` (ChaCha8). The map already has the infrastructure: `GameMap` with walkability, elevation, and building footprint registration. The key constraint is maintaining mirror symmetry (Team 0 positions mirrored for Team 1 at `95 - x`).

The agent prompt (AGNT-01, AGNT-02) is a single function `build_system_prompt()` in `agents/llm_agent.py`. It currently contains abbreviated unit stats and an incorrect win condition mentioning VP tiebreaker. The complete reference card must cover all 9 unit types (including Worker), their stats from `data/balance.ron`, costs, damage types, armor classes, counter relationships from `damage_multiplier()`, tech prerequisites, abilities, build orders, and available commands.

**Primary recommendation:** Halve all `move_speed` values and increase all `attack_cooldown` values by 50% in `unit.rs` (keep `balance.ron` `move_speed_thousandths` in sync). Randomize mineral/gas positions within expansion zones using `SimRng` with mirror symmetry. Rewrite `build_system_prompt()` with a comprehensive game reference card derived from the actual balance data.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rand_chacha (ChaCha8Rng) | existing | Seeded deterministic RNG for map generation | Already in use via `SimRng`, reproducible across platforms |
| fixed (I16F16) | existing | Fixed-point arithmetic for speeds/positions | Already in use via `Vel`, `Pos`, `Hp`, `Dmg` types |
| RON (balance.ron) | existing | Balance configuration file | Already loaded by `BalanceConfig::load()` |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| rand::Rng trait | existing | `.gen_range()` for random placement | Use via `SimRng.rng` for mineral/gas position generation |
| pathfinding | existing | A* validation of generated positions | Optional: verify resource positions are reachable |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hardcoded speed reduction | Global speed multiplier resource | Multiplier approach is cleaner but touches more systems (movement, combat, chase); direct value changes are simpler and more transparent |
| Random positions in setup.rs | Map config file (RON) | Config file adds indirection; random generation is simpler since positions vary per seed anyway |

## Architecture Patterns

### Current File Locations
```
src/
├── components/unit.rs           # UnitType::stats() - move_speed, attack_cooldown
├── simulation/setup.rs          # setup_match() - mineral/gas spawn positions
├── simulation/rng.rs            # SimRng (ChaCha8Rng) - deterministic RNG
├── resources/balance.rs         # BalanceConfig - RON deserialization
├── resources/map.rs             # GameMap - walkability, elevation
├── math/combat.rs               # damage_multiplier() - counter table
data/
└── balance.ron                  # Editable balance values
agents/
├── llm_agent.py                 # build_system_prompt() - LLM system prompt
└── world_model.py               # WorldModel - win condition handling
```

### Pattern 1: Speed Reduction via Value Changes (BALN-01)
**What:** Reduce `move_speed` values in `UnitType::stats()` and `move_speed_thousandths` in `balance.ron`, increase `attack_cooldown` values.
**When to use:** When the simulation tick rate (10Hz) and tick delay (100ms) should remain unchanged.
**Rationale:** The tick rate is deeply embedded in the system (event timing, gap log, income rate calculation `/ 10.0`, `ScreenRenderer._render_header` uses `/ 10.0`, agent `decision_interval` in ticks). Changing the tick rate would cascade through dozens of files. Changing unit speeds is isolated and safe.

**Current speeds (grid-cells-per-tick at 10Hz):**
| Unit | move_speed | attack_cooldown | balance.ron move_speed_thousandths |
|------|-----------|----------------|-------------------------------------|
| Worker | 0.4 | 10 | 400 |
| Marine | 0.4 | 7 | 400 |
| Marauder | 0.32 | 10 | 320 |
| Tank | 0.25 | 10 | 250 |
| Firebat | 0.36 | 8 | 360 |
| Scout | 0.75 | 5 | 750 |
| Disruptor | 0.28 | 15 | 280 |
| Sniper | 0.28 | 20 | 280 |

**Recommended new speeds (halved movement, +50% cooldown):**
| Unit | move_speed | attack_cooldown | balance.ron move_speed_thousandths |
|------|-----------|----------------|-------------------------------------|
| Worker | 0.2 | 15 | 200 |
| Marine | 0.2 | 11 | 200 |
| Marauder | 0.16 | 15 | 160 |
| Tank | 0.125 | 15 | 125 |
| Firebat | 0.18 | 12 | 180 |
| Scout | 0.375 | 8 | 375 |
| Disruptor | 0.14 | 23 | 140 |
| Sniper | 0.14 | 30 | 140 |

**Also adjust:**
- `harvest_duration`: 10 -> 15 (slower harvesting to match pace)
- `deposit_duration`: 4 -> 6
- `gas_harvest_duration`: 12 -> 18
- `build_time` values: increase by ~50% across all buildings and units
- `upgrade research_time` values: increase by ~50%

**Important:** The `max_ticks` default is 24000 (40 min at 10Hz). Since tick rate is unchanged, game duration stays 40 minutes. But with slower units, games may take longer to reach a decisive state. Consider whether `max_ticks` should increase to 36000 (60 min) -- this is a design decision for the planner.

### Pattern 2: Seeded Resource Randomization (MAP-01, MAP-02)
**What:** Replace hardcoded mineral/gas positions in `setup_match()` with RNG-generated positions within defined zones.
**When to use:** When resources should vary per match seed while maintaining fairness (mirror symmetry).

**Current resource layout (hardcoded in setup.rs):**
- Main base minerals (6 patches per team): clustered at x=5-6, y=44-50 (Team 0) / mirrored (Team 1)
- Natural expansion minerals (6 patches): at x=19-20, y=32-38 (Team 0) / mirrored
- Third expansion minerals (6 patches): at x=21-22, y=68-74 (Team 0) / mirrored
- Gas geysers: 1 per expansion tier (3 per team), at fixed positions

**Randomization approach:**
1. Define "resource zones" as bounding boxes (e.g., main base zone, natural zone, third zone, and NEW mid-map zones for MAP-02)
2. For each zone, use `SimRng.rng.gen_range()` to place mineral patches at random positions within the zone
3. Apply mirror symmetry: generate Team 0 positions, then mirror_x for Team 1
4. Ensure patches don't overlap with building footprints, cliffs, or each other (min distance check)
5. Place 2-4 mineral patches in mid-map zones (new, for MAP-02 scouting requirement)

**Resource zone definitions for MAP-02 (resources beyond starting areas):**
- Mid-map north zone: x=35-60, y=20-35 (between lanes)
- Mid-map south zone: x=35-60, y=60-75 (between lanes)
- These require scouting to discover and expanding to exploit

**Gas geyser randomization:**
- Keep gas geysers at one per expansion tier (3 per team) but randomize exact position within the expansion zone
- Add 1-2 mid-map gas geysers in the contested zones

**Determinism constraint:** All randomization MUST use `SimRng` exclusively. The RNG is consumed in `setup_match()` before the simulation loop begins. Currently `spawn_resource_nodes()` is called with hardcoded positions -- this also needs updating if energy nodes are randomized (though energy nodes are a separate concern from mineral/gas).

### Pattern 3: Complete Game Reference Card (AGNT-01)
**What:** Rewrite `build_system_prompt()` in `llm_agent.py` with a comprehensive reference card.
**When to use:** When the LLM needs complete game knowledge to make informed decisions.

**Current prompt deficiencies:**
1. Unit stats are abbreviated and some are wrong (e.g., "Marine: 60HP" should be "85HP")
2. Missing damage type / armor class system
3. Missing counter relationships (which units beat which)
4. Missing ability details (StimPack, SiegeMode, Cloak, DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup)
5. Missing tech prerequisites (Armory needs Barracks, TechLab needs Armory)
6. Win condition mentions VP tiebreaker (incorrect -- should be draw)
7. Missing upgrade details (weapon/armor levels, ability research costs)

**Reference card sections needed:**
1. Map overview (96x96, high ground, lanes, ramps)
2. Win condition (building elimination only, time limit = draw)
3. All 9 unit types with FULL stats from `data/balance.ron` and `unit.rs`
4. Damage type system: Normal, Concussive, Explosive, Fire, Piercing
5. Armor class system: Light, Armored, Structure
6. Counter matrix: damage_multiplier table
7. All 8 building types with costs, build times, what they produce, prerequisites
8. All upgrades with costs and research times
9. All abilities (StimPack, SiegeMode, Cloak, DetectorPing, DisruptionNova, ConcussiveShells, SniperSetup)
10. Available commands (complete action format reference)

### Pattern 4: Win Condition Correction (AGNT-02)
**What:** Fix win condition in agent prompt and verify WorldModel.
**When to use:** Eliminate VP/control-point references from agent-facing text.

**Current state of win condition in code:**
- Server: `win_check_system` in `tick.rs` correctly implements building elimination only. Time limit = draw. No VP logic.
- Agent prompt (`build_system_prompt`): Line says "If time runs out (tick 12000), team with more buildings+units wins." This is WRONG on two counts:
  1. Max ticks is 24000, not 12000
  2. Time limit = draw, not buildings+units comparison
- WorldModel: Still has `self.vp`, `self.control_points`, and `ControlPointState` class. These are vestigial but the model still ingests them from observations.
- ScreenRenderer: Has `_format_cp_changed()` method for gap log. Vestigial.

**Changes needed:**
1. Fix win condition text in `build_system_prompt()`: "Destroy ALL enemy buildings to win. Time limit = DRAW (no winner)."
2. Remove VP/control-point mentions from system prompt
3. Optionally clean up WorldModel vestigial VP/CP code (though Phase 27 may have already cleaned server-side)

### Anti-Patterns to Avoid
- **Don't change the tick rate (10Hz):** Too many systems depend on it (income rate calculation, event timing, header rendering, gap log staleness, adaptive cadence delays). The tick rate is effectively a global constant.
- **Don't use non-SimRng randomness:** Map generation MUST use the seeded `SimRng` for deterministic replay. Using `thread_rng()` or `OsRng` would break determinism.
- **Don't duplicate balance data in the prompt:** The prompt should reflect actual game values. If speeds change in `unit.rs`, the prompt must match.
- **Don't randomize main base mineral positions too aggressively:** Workers start near the TownHall and need to reach minerals quickly. Main base minerals should stay within the high-ground zone.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Random number generation | Custom RNG | `SimRng` (ChaCha8Rng) | Determinism across platforms, already seeded |
| Mirror symmetry | Manual coordinate math | Existing `mirror_x` lambda in setup.rs | Already defined as `let mirror_x = \|x: usize\| 95 - x` |
| Balance data source-of-truth | Hardcoded values in prompt | Read from `data/balance.ron` at prompt construction | Prevents prompt/game divergence |
| Position validation | Manual bounds checking | `GameMap::is_walkable()` and `GameMap::in_bounds()` | Already handles bounds and obstacles |

**Key insight:** The balance data already lives in `data/balance.ron`. The agent prompt should derive its reference card from this data (or at minimum, the prompt author should verify all numbers against it). Hardcoding stats in the prompt string independently from the balance config guarantees drift.

## Common Pitfalls

### Pitfall 1: Speed Values Out of Sync
**What goes wrong:** `unit.rs::stats()` speeds don't match `balance.ron` `move_speed_thousandths`.
**Why it happens:** Two sources of truth for the same data. `balance.ron` is loaded by `BalanceConfig` but unit stats in `UnitType::stats()` are hardcoded. The `balance.ron` values are used by production system build times but NOT by the movement system (which reads `UnitType::stats().move_speed`).
**How to avoid:** Update BOTH files. Run `cargo test test_balance_config_loads` to verify `balance.ron` parses. Add a cross-validation test comparing `UnitType::stats()` against `BalanceConfig`.
**Warning signs:** Tests pass but units move at unexpected speeds in-game.

### Pitfall 2: Resource Positions Overlapping Obstacles
**What goes wrong:** RNG places mineral patches on cliff walls, building footprints, or out of bounds.
**Why it happens:** Random position generation without collision checking.
**How to avoid:** After generating a position, check `map.is_walkable(x, y)` and verify minimum distance from other placed resources and buildings. Retry if collision detected.
**Warning signs:** Workers pathfind to minerals but can't reach them.

### Pitfall 3: Breaking Determinism with Resource Randomization
**What goes wrong:** Different RNG call ordering produces different maps for the same seed.
**Why it happens:** Adding or reordering `SimRng` calls changes the RNG sequence.
**How to avoid:** All resource randomization must happen in a single, well-defined sequence in `setup_match()` BEFORE the simulation loop. Document the exact RNG consumption order.
**Warning signs:** Same seed produces different replays.

### Pitfall 4: Prompt Too Long for LLM Context
**What goes wrong:** Comprehensive reference card makes the system prompt so long that the LLM's effective reasoning space shrinks.
**Why it happens:** The system prompt competes with the observation for context window.
**How to avoid:** Keep the reference card compact. Use tables and abbreviations. Target ~2000 tokens for the system prompt (current is ~1500 tokens). Avoid redundancy between the reference card and the observation format.
**Warning signs:** LLM starts ignoring parts of the prompt or giving shorter responses.

### Pitfall 5: Agent Prompt Win Condition Still Wrong After Edit
**What goes wrong:** Win condition text is updated but other parts of the prompt still reference VP, control points, or incorrect tick limits.
**Why it happens:** The prompt is a large f-string with multiple references to game mechanics scattered throughout.
**How to avoid:** Search the entire `build_system_prompt()` function for ALL mentions of "VP", "victory", "control", "point", "time", "tick", "12000", "wins" and verify each one.
**Warning signs:** LLM makes decisions based on incorrect game rules.

### Pitfall 6: Existing Tests Break Due to Speed Changes
**What goes wrong:** Tests that assert specific positions after N ticks fail because units now move slower.
**Why it happens:** Tests like `test_unit_moves_along_path`, `test_unit_speed_varies_by_type`, `test_mineral_depletion_integration`, `test_economy_integration` have hardcoded tick counts and expected positions.
**How to avoid:** Update test tick counts proportionally. For movement tests, increase iterations. For economy tests, increase tick counts to account for slower harvesting.
**Warning signs:** `cargo test` fails with position/timing assertions.

## Code Examples

### BALN-01: Speed Value Change in unit.rs
```rust
// In src/components/unit.rs, UnitType::stats() match arms
// BEFORE:
UnitType::Marine => UnitStats {
    max_health: Hp::from_num(85),
    move_speed: Vel::from_num(0.4),
    attack_damage: Dmg::from_num(8),
    attack_range: Pos::from_num(5),
    attack_cooldown: 7,
    vision_radius: 6,
    armor_value: 0,
},

// AFTER:
UnitType::Marine => UnitStats {
    max_health: Hp::from_num(85),
    move_speed: Vel::from_num(0.2),       // halved for slower gameplay
    attack_damage: Dmg::from_num(8),
    attack_range: Pos::from_num(5),
    attack_cooldown: 11,                   // +50% for slower combat
    vision_radius: 6,
    armor_value: 0,
},
```

### MAP-01: Seeded Resource Placement in setup.rs
```rust
// In src/simulation/setup.rs, setup_match()
// Replace hardcoded mineral positions with:

fn random_positions_in_zone(
    rng: &mut ChaCha8Rng,
    zone: (usize, usize, usize, usize), // (min_x, min_y, max_x, max_y)
    count: usize,
    min_distance: usize,
    map: &GameMap,
) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();
    let (min_x, min_y, max_x, max_y) = zone;
    let mut attempts = 0;
    while positions.len() < count && attempts < 100 {
        let x = rng.gen_range(min_x..=max_x);
        let y = rng.gen_range(min_y..=max_y);
        if map.is_walkable(x, y) && positions.iter().all(|&(px, py): &(usize, usize)| {
            let dx = x.abs_diff(px);
            let dy = y.abs_diff(py);
            dx + dy >= min_distance
        }) {
            positions.push((x, y));
        }
        attempts += 1;
    }
    positions
}

// Usage in setup_match:
let mut rng = world.resource_mut::<SimRng>();
let main_zone_t0 = (3, 42, 10, 52);
let main_minerals_t0 = random_positions_in_zone(
    &mut rng.rng, main_zone_t0, 6, 2, &map
);
// Mirror for team 1
let main_minerals_t1: Vec<_> = main_minerals_t0.iter()
    .map(|&(x, y)| (95 - x, y))
    .collect();
```

### MAP-02: Mid-Map Resource Zones
```rust
// Add resource patches in contested mid-map areas
let mid_north_zone = (38, 22, 58, 32);
let mid_south_zone = (38, 62, 58, 72);

// These zones are symmetric around x=48, so generate once and mirror
let mid_north_minerals = random_positions_in_zone(
    &mut rng.rng, mid_north_zone, 3, 3, &map
);
let mid_south_minerals = random_positions_in_zone(
    &mut rng.rng, mid_south_zone, 3, 3, &map
);
// Mid-map resources are NOT mirrored per team -- they're shared contested resources
```

### AGNT-01: Reference Card Structure (in build_system_prompt)
```python
# Complete unit reference card
UNIT_REFERENCE = """
=== UNIT REFERENCE CARD ===
| Unit      | HP  | Spd | Dmg | Rng | CoolD | Vis | Cost        | Sup | Built At | Armor | DmgType    |
|-----------|-----|-----|-----|-----|-------|-----|-------------|-----|----------|-------|------------|
| Worker    |  60 | 0.2 |   5 |   1 |   15  |  5  | 50m         |  1  | TownHall | Light | Normal     |
| Marine    |  85 | 0.2 |   8 |   5 |   11  |  6  | 50m         |  1  | Barracks | Light | Normal     |
| Marauder  | 175 | 0.16|  20 |   5 |   15  |  5  | 100m+25g    |  2  | Barracks | Armor | Concussive |
| Scout     |  70 | 0.38|   6 |   3 |    8  | 10  | 50m+25g     |  1  | Barracks | Light | Normal     |
| Tank      | 280 | 0.13|  25 |   4 |   15  |  5  | 150m+50g    |  3  | Armory   | Armor | Explosive  |
| Firebat   | 140 | 0.18|  15 |   2 |   12  |  5  | 75m+50g     |  2  | Armory   | Armor | Fire       |
| Disruptor | 140 | 0.14|  45 |   6 |   23  |  5  | 100m+100g   |  2  | TechLab  | Light | Explosive  |
| Sniper    |  85 | 0.14|  50 |   9 |   30  |  8  | 75m+75g     |  2  | TechLab  | Light | Piercing   |

=== DAMAGE MULTIPLIERS ===
| DmgType    | vs Light | vs Armored | vs Structure |
|------------|----------|------------|--------------|
| Normal     | 1.0x     | 1.0x       | 1.0x         |
| Concussive | 1.0x     | 1.5x       | 0.5x         |
| Explosive  | 0.5x     | 1.0x       | 1.5x         |
| Fire       | 1.5x     | 1.0x       | 0.5x         |
| Piercing   | 1.0x     | 1.0x       | 1.0x         |

=== COUNTERS (who beats whom) ===
- Firebat SHREDS Marines/Scouts/Snipers (Fire 1.5x vs Light)
- Marauder SHREDS Tanks/Firebats (Concussive 1.5x vs Armored)
- Tank/Disruptor SHREDS buildings (Explosive 1.5x vs Structure)
- Tank/Disruptor WEAK vs Marines/Scouts (Explosive 0.5x vs Light)
- Sniper strong vs ALL (Piercing 1.0x, 50 dmg, range 9)

=== TECH TREE ===
TownHall -> Barracks (needs TownHall) -> Armory (needs Barracks) -> TechLab (needs Armory)

=== ABILITIES (require research at Armory/TechLab) ===
- StimPack (Marine): +50% attack speed for 10s, costs 10 HP. Research: 100m+100g, 300 ticks.
- SiegeMode (Tank): Immobile but +range/damage. Research: 100m+100g, 300 ticks.
- Cloak (Scout): Invisible for 8s, breaks on attack. Research: 150m+150g, 400 ticks.
"""
```

### AGNT-02: Corrected Win Condition
```python
# In build_system_prompt(), replace:
# OLD: "WIN: Destroy ALL enemy buildings to win. If time runs out (tick 12000), team with more buildings+units wins."
# NEW:
f"WIN: Destroy ALL enemy buildings to win instantly. Time limit ({config.max_ticks} ticks = 40 min) = DRAW with no winner."
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| VP/control-point win condition | Building elimination only | Phase 27 (server-side removal) | Agent prompt still references VP -- needs cleanup |
| Fixed mineral positions | Fixed positions (soon: randomized) | Phase 34 | Requires scouting, adds strategic variety |
| 0.5x default playback speed | 2x default playback speed | Phase 33 (BALN-02) | Already done, no further work needed |
| Abbreviated unit stats in prompt | Complete reference card | Phase 34 | LLM can make informed counter decisions |

**Deprecated/outdated:**
- VP (victory points): Removed from server in Phase 27, vestigial in WorldModel
- Control points: Removed from server in Phase 27, vestigial in WorldModel/ScreenRenderer
- Skirmisher unit type: Removed in v2.0, no longer in balance.ron

## Open Questions

1. **Exact speed reduction factor**
   - What we know: Requirement says "slower for LLM reaction times and watchability"
   - What's unclear: Whether halving movement and +50% cooldown is the right ratio, or if a different factor is better
   - Recommendation: Start with 50% movement speed and +50% cooldown. These values can be tuned later by editing `unit.rs` and `balance.ron`. The planner should treat the exact numbers as adjustable.

2. **Mid-map resource quantity**
   - What we know: MAP-02 requires resources "beyond starting areas to require scouting"
   - What's unclear: How many mid-map mineral patches and gas geysers to place
   - Recommendation: 3-4 mineral patches per mid-map zone (north and south), 1 gas geyser per mid-map zone. These are contestable resources, not per-team.

3. **Whether to increase max_ticks (game duration)**
   - What we know: Currently 24000 ticks = 40 minutes. With slower units, games may last longer.
   - What's unclear: Whether the requirement intends games to be shorter (same clock, slower action) or to maintain the same effective game length (longer clock)
   - Recommendation: Keep 24000 ticks (40 min) initially. The slower pace makes the same 40 minutes feel longer and more strategic. If testing shows games frequently reaching the time limit without resolution, the planner can increase to 36000 (60 min).

4. **balance.ron vs unit.rs as source of truth for speeds**
   - What we know: `move_speed_thousandths` in `balance.ron` is NOT read by the movement system. The movement system reads `UnitType::stats().move_speed` which is hardcoded in `unit.rs`.
   - What's unclear: Whether to unify these (make movement system read from BalanceConfig) or keep them separate
   - Recommendation: Update both to match. Unifying them is a larger refactor (would need to pass BalanceConfig to movement system) and is out of scope for this phase. Just keep them in sync manually.

5. **Test update scope**
   - What we know: Several integration tests will break with speed changes (economy timing, movement distance assertions)
   - What's unclear: Exact list of affected tests
   - Recommendation: Run `cargo test` after speed changes and fix all failures. Key tests to update: `test_economy_integration` (increase tick count), `test_mineral_depletion_integration` (increase tick count), `test_unit_moves_along_path` (increase tick count), `test_tank_is_slowest` (verify ordering still holds).

## Sources

### Primary (HIGH confidence)
- `src/components/unit.rs` - UnitType::stats() with all move_speed and attack_cooldown values
- `data/balance.ron` - Complete balance configuration with costs, build times, upgrade costs
- `src/simulation/setup.rs` - Hardcoded mineral/gas positions, map terrain, mirror symmetry
- `src/simulation/rng.rs` - SimRng (ChaCha8Rng) seeded RNG
- `src/resources/map.rs` - GameMap with walkability, elevation, pathfinding
- `src/simulation/tick.rs` - MatchConfig (10Hz, 24000 max ticks), win_check_system
- `src/resources/game_state.rs` - MatchState with building elimination, draw on time limit
- `agents/llm_agent.py` - build_system_prompt() function
- `agents/world_model.py` - WorldModel with vestigial VP/CP code
- `src/math/combat.rs` - damage_multiplier() counter table

### Secondary (MEDIUM confidence)
- Phase 33 SUMMARY confirming BALN-02 (default 2x playback speed) is already done
- Phase 27 confirming VP/CP removal from server

### Tertiary (LOW confidence)
- Speed reduction recommendations (50% movement, +50% cooldown) are design judgment calls, not verified through playtesting

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - all tools already in the codebase, no new dependencies
- Architecture: HIGH - direct inspection of all relevant source files
- Pitfalls: HIGH - identified from actual code patterns and test structure
- Speed values: LOW - recommended numbers are design judgment, need playtesting

**Research date:** 2026-02-20
**Valid until:** 2026-03-20 (stable - no external dependency changes expected)
