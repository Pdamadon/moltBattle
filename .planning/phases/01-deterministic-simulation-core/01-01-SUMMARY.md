---
phase: 01-deterministic-simulation-core
plan: 01
subsystem: foundation
tags: [rust, bevy-ecs, fixed-point, determinism, rng, seeded-rng]

dependency-graph:
  requires: []
  provides:
    - fixed-point-math-types
    - deterministic-rng
    - tick-execution-model
    - stable-entity-ids
  affects:
    - 01-02 # Will use Position/Velocity types
    - 01-03 # Will use UnitId and combat types
    - 01-04 # Will use SimRng for random events
    - 01-05 # Will use TickCounter for timing
    - 01-06 # Will use Simulation::tick()

tech-stack:
  added:
    - bevy_ecs@0.18.0 # ECS framework with World/Schedule
    - fixed@1.30.0 # Fixed-point arithmetic (with serde)
    - rand_chacha@0.10.0 # ChaCha8 seeded RNG
    - pathfinding@4.14.0 # For future pathfinding
    - indexmap@2.13.0 # Deterministic ordered maps
    - serde@1.0 # Serialization framework
    - bincode@2.0 # Binary serialization
  patterns:
    - fixed-point-only # I20F12 for positions, I16F16 for combat
    - seeded-rng-resource # ChaCha8Rng wrapped in SimRng ECS resource
    - tick-based-simulation # TickCounter increments, Schedule runs systems
    - stable-ids # UnitId (team, index) NOT bevy Entity IDs

key-files:
  created:
    - Cargo.toml # Project config with 8 pinned dependencies
    - Cargo.lock # Locked dependency versions
    - src/lib.rs # Crate root re-exporting modules
    - src/math/mod.rs # Math module exports
    - src/math/position.rs # FixedPos/FixedVel with I20F12
    - src/math/combat.rs # Hp/Dmg/Energy with I16F16
    - src/types/mod.rs # Types module exports
    - src/types/ids.rs # UnitId/TeamId/ObjectiveId
    - src/simulation/mod.rs # Simulation module exports
    - src/simulation/rng.rs # SimRng resource wrapping ChaCha8Rng
    - src/simulation/tick.rs # Simulation struct, TickCounter, MatchConfig
  modified: []

decisions:
  - what: Use I20F12 for positions (±524k range, 1/4096 precision)
    why: Sufficient for 512x512 map with sub-pixel precision
    alternatives: I16F16 (too small range), I24F8 (less precision)
  - what: Use I16F16 for combat values (±32k range, 1/65536 precision)
    why: Handles health pools up to 32k with fine-grained damage
    alternatives: I20F12 (overkill), I8F24 (insufficient range)
  - what: Pin all simulation-critical dependencies with = prefix
    why: Guarantees determinism across builds and environments
    alternatives: Caret versions (risks non-deterministic updates)
  - what: Wrap RNG in SimRng resource instead of direct ChaCha8Rng usage
    why: Enforces single source of randomness, prevents accidental ThreadRng
    alternatives: Pass RNG as system parameter (verbose, error-prone)

metrics:
  duration: 3.5 min
  completed: 2026-02-13
---

# Phase 01 Plan 01: Rust Project Foundations

**One-liner:** Rust library crate with pinned dependencies, fixed-point math (I20F12/I16F16), ChaCha8 seeded RNG, and tick-based ECS simulation proving determinism

## What Was Built

### Core Infrastructure
- **Rust library crate** with 8 pinned dependencies (bevy_ecs, fixed, rand_chacha, pathfinding, indexmap, serde, bincode)
- **Module structure** organizing code into `math`, `simulation`, and `types` namespaces
- **Zero floats, zero HashMaps, zero non-deterministic RNG** in entire codebase

### Fixed-Point Math Types
- **Position/Velocity (I20F12)**: ±524,288 range with 1/4096 precision
  - `FixedPos { x: Pos, y: Pos }` - 2D position component
  - `FixedVel { dx: Vel, dy: Vel }` - 2D velocity component
  - `distance_squared()` method for range checks without sqrt
- **Combat Values (I16F16)**: ±32,768 range with 1/65536 precision
  - `Hp` - health points type
  - `Dmg` - damage values type
  - `Energy` - energy/mana type
  - Convenience constructors: `hp()`, `dmg()`, `energy()`

### Stable Entity Identifiers
- **UnitId (team: u8, index: u16)**: Deterministic, human-debuggable unit IDs (NOT bevy Entity)
- **TeamId(u8)**: Team identifier (0 or 1)
- **ObjectiveId(u8)**: Control point / resource node identifier

### Tick Execution Model
- **Simulation struct**: Owns ECS World and Schedule, runs deterministic ticks
- **TickCounter resource**: Logical time counter (starts at 0, increments each tick)
- **MatchConfig resource**: 10Hz tick rate, 7200 max ticks (12 minutes)
- **SimRng resource**: Wraps ChaCha8Rng, enforces single seeded randomness source

### Determinism Guarantees
- **3 passing tests** proving tick increments and deterministic RNG behavior
- **Critical test**: `test_deterministic_rng` generates 100 random u64 values from two simulations with same seed (42), verifies identical sequences
- **Verification**: Same seed → same RNG output → replay-safe foundation

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Added serde feature to fixed crate**
- **Found during:** Task 2 (implementing fixed-point types)
- **Issue:** Fixed-point types (I20F12, I16F16) couldn't derive Serialize/Deserialize - missing serde support
- **Fix:** Changed `fixed = "=1.30.0"` to `fixed = { version = "=1.30.0", features = ["serde"] }` in Cargo.toml
- **Files modified:** Cargo.toml, Cargo.lock
- **Commit:** ba3ebe2 (included in Task 2 commit)
- **Why critical:** Serialization is required for state snapshots, replays, and network transmission

**2. [Rule 1 - Bug] Fixed incorrect import paths and trait usage**
- **Found during:** Task 3 (building tick runner)
- **Issue:** Used wrong import path `bevy_ecs::system::Resource` (should be `bevy_ecs::prelude::Resource`), and wrong trait `rand::RngCore` (deprecated, should use `rand_core::Rng`)
- **Fix:** Updated imports to `bevy_ecs::prelude::Resource` and `rand_chacha::rand_core::Rng`
- **Files modified:** src/simulation/rng.rs, src/simulation/tick.rs
- **Commit:** 9e7e59d (included in Task 3 commit)
- **Why bug:** Code wouldn't compile - blocking issue

## Tests Added

### Tick Execution Tests
1. **test_tick_increments**: Verifies TickCounter increments correctly (0 → 10 after 10 ticks)
2. **test_deterministic_rng**: Proves same seed produces identical RNG sequences (100 u64 values match)
3. **test_different_seeds_differ**: Verifies different seeds produce different sequences

**All tests pass.** The determinism test is the critical foundation for replay verification.

## Key Links Established

### SimRng → Simulation
- **Pattern**: `world.insert_resource(SimRng::new(seed))` in `Simulation::new()`
- **Location**: src/simulation/tick.rs:62
- **Purpose**: Single source of randomness, deterministic across runs

### FixedPos/FixedVel → ECS Components
- **Pattern**: `#[derive(Component, ...)]` on struct definitions
- **Location**: src/math/position.rs:11, 35
- **Purpose**: Ready for ECS usage in entity spawning (Plan 01-03)

### UnitId → ECS Component
- **Pattern**: `#[derive(Component, ...)]` on UnitId struct
- **Location**: src/types/ids.rs:5
- **Purpose**: Stable identifiers that survive replay and network sync

## Verification Results

✅ **cargo check**: Zero errors, zero warnings
✅ **cargo test**: 3 tests pass (tick increment, deterministic RNG, different seeds)
✅ **No floats**: `grep -r "f32\|f64" src/` returns zero results
✅ **No HashMaps**: `grep -r "HashMap" src/` returns zero results
✅ **No non-deterministic RNG**: Only ChaCha8Rng with seeded initialization

## Next Phase Readiness

### Ready for Plan 01-02 (Movement Systems)
- ✅ FixedPos/FixedVel types exist and are ECS components
- ✅ Simulation::tick() runs systems (even if schedule is currently empty)
- ✅ TickCounter tracks logical time for velocity integration

### Ready for Plan 01-03 (Unit Spawning)
- ✅ UnitId provides stable identifiers
- ✅ Hp/Dmg types ready for health components
- ✅ Simulation::world_mut() allows entity spawning

### Ready for Plan 01-04+ (Combat/Orders/Replay)
- ✅ SimRng provides deterministic randomness for damage rolls, spawns, pathfinding
- ✅ MatchConfig defines tick rate and duration constraints
- ✅ Schedule ready to accept systems with ordering constraints

### No blockers or concerns.

Foundation is solid. Determinism test proves the core guarantee: **same seed = same game**.
