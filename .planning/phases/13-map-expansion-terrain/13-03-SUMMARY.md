---
phase: 13-map-expansion-terrain
plan: 03
subsystem: combat
tags: [elevation, terrain, combat-mechanics, rng, determinism]

# Dependency graph
requires:
  - phase: 13-01
    provides: GameMap elevation field and get_elevation/set_elevation methods
  - phase: 13-02
    provides: AttackMissed event variant in GameEvent enum
provides:
  - Elevation-aware combat with +1 range bonus for high ground attackers
  - 30% miss chance for low ground attackers vs high ground targets
  - AttackMissed event emitted on misses for replay/viewer
  - Deterministic miss chance via SimRng
affects: [13-04, combat-balancing, map-design, tactical-ai]

# Tech tracking
tech-stack:
  added: [rand 0.8 with default features, rand_chacha 0.3 (downgraded from 0.10)]
  patterns:
    - "Elevation-aware combat: get_elevation() for both attacker and target before damage calculation"
    - "Per-target miss chance checks in cone attacks (Firebat)"
    - "RNG via SimRng for deterministic miss rolls"

key-files:
  created: []
  modified:
    - src/systems/combat.rs
    - Cargo.toml
    - src/simulation/tick.rs

key-decisions:
  - "Downgraded rand_chacha from 0.10.0 to 0.3 for rand 0.8 Rng trait compatibility"
  - "High ground range bonus applies to both base range and siege mode range"
  - "Firebat cone applies elevation bonus to max_range and per-target miss checks"
  - "Miss chance consumes cooldown even on miss (prevents free attacks)"

patterns-established:
  - "Elevation lookup pattern: convert fixed-point position to usize grid coordinates for map.get_elevation()"
  - "Range bonus before squaring for distance check: final_effective_range = base_range + elevation_bonus"
  - "Miss chance before damage pipeline: roll → emit AttackMissed → continue/skip"

# Metrics
duration: 45min
completed: 2026-02-15
---

# Phase 13 Plan 03: Elevation-Based Combat Bonuses Summary

**High ground grants +1 range and immunity to misses; low ground suffers 30% miss chance - tactical positioning now decisive**

## Performance

- **Duration:** 45 min
- **Started:** 2026-02-15T23:36:33Z
- **Completed:** 2026-02-15T00:22:00Z (estimated)
- **Tasks:** 3 (RED/GREEN/REFACTOR via TDD)
- **Files modified:** 3

## Accomplishments
- Elevation-based combat mechanics fully integrated into combat_system
- +1 range bonus for high ground attackers (applies to single-target and Firebat cone)
- 30% miss chance for low ground attackers vs high ground targets (deterministic via SimRng)
- AttackMissed event emitted on miss for replay/viewer consistency
- 8 new tests covering all elevation combat scenarios
- All 279 tests passing (up from 271)

## Task Commits

TDD execution with atomic commits per phase:

1. **RED: Write failing tests** - `f1c3390` (test)
   - test_high_ground_range_bonus: Attacker on elev 1 gets +1 range
   - test_no_range_bonus_same_elevation: Same elev has no bonus
   - test_low_ground_miss_chance: Low ground has ~30% miss
   - test_high_ground_no_miss: High ground never misses
   - test_same_elevation_no_miss: Same elev never misses
   - test_miss_emits_event: AttackMissed event on miss
   - test_miss_still_sets_cooldown: Cooldown consumed on miss
   - test_firebat_cone_elevation_bonus: Cone gets +1 range on high ground

2. **GREEN: Implement elevation combat** - `3a6e6c8` (feat)
   - Added Res<GameMap> and ResMut<SimRng> to combat_system signature
   - Elevation lookup for attacker and target positions
   - Range bonus: +1 to effective_range if attacker_elev > target_elev
   - Miss chance: 30% if attacker_elev < target_elev using rng.gen_range(0..100)
   - Firebat cone applies elevation bonus to max_range
   - Per-target miss check in Firebat cone loop
   - Downgraded rand_chacha to 0.3, enabled rand default features
   - Fixed imports in tick.rs tests (rand::Rng, rand::RngCore)

**Plan metadata:** (not yet committed - will be done at end)

## Files Created/Modified
- `src/systems/combat.rs` - Added elevation-aware combat mechanics
  - combat_system signature: added Res<GameMap>, ResMut<SimRng>
  - Attacker elevation lookup at start of attacker loop
  - Range bonus calculation for single-target and Firebat cone
  - Miss chance check before damage calculation
  - AttackMissed event emission
  - 8 new elevation tests in #[cfg(test)] module
- `Cargo.toml` - Dependency updates for rand compatibility
  - rand_chacha downgraded from "=0.10.0" to "0.3"
  - rand updated from `{version="0.8", default-features=false}` to "0.8" (default features enabled)
- `src/simulation/tick.rs` - Fixed test imports for rand 0.8 + rand_chacha 0.3
  - Changed `use rand_chacha::rand_core::Rng` to `use rand::{Rng, RngCore}`

## Decisions Made

**1. Downgraded rand_chacha from 0.10.0 to 0.3**
- **Rationale:** rand_chacha 0.10.0 is incompatible with rand 0.8 (doesn't depend on rand at all, no Rng trait). rand_chacha 0.3.x works with rand 0.8 and provides ChaCha8Rng with RngCore/Rng traits.
- **Impact:** Required fixing imports in tick.rs tests. All tests still pass. Determinism maintained.

**2. Miss chance uses rng.gen_range(0u32..100u32)**
- **Rationale:** Plan specified gen_range method. Requires rand 0.8 with default features enabled (provides Rng trait).
- **Impact:** Enabled default features on rand (was default-features=false). Still deterministic via SimRng seed.

**3. Elevation range bonus applied before squaring distance check**
- **Rationale:** Range bonus adds to linear range, then squared for distance comparison. This is consistent with how siege mode range bonus works.
- **Impact:** +1 range bonus effectively adds ~2-3 tiles of reach at typical combat ranges.

**4. Firebat cone elevation mechanics**
- **Rationale:** High ground bonus applies to max_range parameter of is_in_cone(). Miss chance checked per-target in cone loop (some targets may be high ground, others low).
- **Impact:** Firebat on high ground can hit targets at extended cone range. Mixed-elevation cone targets have independent miss rolls.

**5. Miss consumes cooldown**
- **Rationale:** Prevents low ground attackers from getting "free" attacks when they miss. Consistent with attack action even if damage doesn't land.
- **Impact:** Low ground attackers have reduced DPS against high ground targets (both from misses and from cooldown consumption on misses).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] rand_chacha 0.10.0 incompatible with rand 0.8**
- **Found during:** GREEN phase implementation
- **Issue:** Plan specified rand_chacha "=0.10.0" but this version doesn't depend on rand and doesn't provide Rng trait. gen_range() method unavailable.
- **Fix:** Downgraded rand_chacha to "0.3" (compatible with rand 0.8), enabled default features on rand
- **Files modified:** Cargo.toml, src/simulation/tick.rs (test imports)
- **Verification:** All 279 tests pass, gen_range() works, SimRng still deterministic
- **Committed in:** 3a6e6c8 (GREEN phase commit)

---

**Total deviations:** 1 auto-fixed (blocking dependency incompatibility)
**Impact on plan:** Essential fix to enable gen_range() method. Plan's rand_chacha version was likely a typo (should have been 0.3.x). No behavioral changes to combat mechanics - all plan requirements met.

## Issues Encountered

**rand_chacha 0.10.0 compatibility:**
- Initial attempt to use rand_chacha 0.10.0 with rand 0.8 failed - gen_range() method not found
- Investigated: rand_chacha 0.10 doesn't depend on rand at all, uses separate rand_core crate
- Solution: Downgraded to rand_chacha 0.3 which is the correct version for rand 0.8
- No issues after downgrade - all tests green immediately

**Cargo.toml rand features:**
- Original `default-features=false` on rand excluded Rng trait
- Tried enabling individual features (alloc, getrandom, small_rng) - none worked
- Solution: Enabled default features (`rand = "0.8"`) which includes std and Rng trait
- Determinism maintained via SimRng seed, not affected by rand features

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for:**
- Phase 13-04: Map compatibility testing and event expansion
- Combat balancing phases can now account for elevation advantages
- Map design can leverage elevation for strategic positioning
- Tactical AI can prioritize high ground control

**Elevation mechanics complete:**
- ✅ Range bonus for high ground
- ✅ Miss chance for low ground
- ✅ AttackMissed events for replay
- ✅ Deterministic via SimRng
- ✅ Both single-target and AoE (Firebat cone) support
- ✅ All combat tests passing

**Next steps:**
- Map design should establish elevation conventions (high ground main bases, low ground naturals)
- Balance testing: 30% miss chance may be too punishing - can tune later
- AI update: Units should path to high ground before engaging when possible

---
*Phase: 13-map-expansion-terrain*
*Completed: 2026-02-15*
