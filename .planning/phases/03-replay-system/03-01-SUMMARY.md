---
phase: 03-replay-system
plan: 01
subsystem: replay
tags: [postcard, zstd, blake3, serialization, deterministic-hashing]

# Dependency graph
requires:
  - phase: 01-deterministic-simulation-core
    provides: Deterministic ECS simulation with fixed-point math and seeded RNG
  - phase: 02-agent-api-orchestration
    provides: UnitAction enum and game state resources
provides:
  - Replay file format types (ReplayFile, ReplayHeader, ReplayMetadata, TickFrame, StateSnapshot)
  - Compressed replay file I/O with zstd level 3
  - Deterministic world state hashing with blake3
  - World state snapshot serialization utilities
  - MBRS magic bytes and version checking
affects: [04-viewer-ui, 03-replay-recorder, 03-replay-player, 03-replay-verification]

# Tech tracking
tech-stack:
  added: [postcard, zstd, blake3]
  patterns: [deterministic serialization via sorted collections, snapshot-based state persistence]

key-files:
  created:
    - src/replay/mod.rs
    - src/replay/format.rs
    - src/replay/snapshot.rs
  modified:
    - Cargo.toml
    - src/lib.rs

key-decisions:
  - "Use postcard instead of bincode for deterministic serialization"
  - "zstd level 3 for replay compression (balance of speed and size)"
  - "Sort all ECS collections by ID before serialization for hash determinism"
  - "MBRS magic bytes with version field for file format compatibility"
  - "Raw header (magic+version+compression) before compressed postcard body"

patterns-established:
  - "WorldStateData as serializable representation of ECS world (not direct World serialization)"
  - "Fixed-point types serialized as raw i32 bits via .to_bits() for exact reproduction"
  - "StateSnapshot combines serialized state + blake3 integrity hash"

# Metrics
duration: 4min
completed: 2026-02-14
---

# Phase 03 Plan 01: Replay Foundation Summary

**Replay file format with postcard serialization, zstd compression, and blake3-based deterministic world state hashing**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-14T03:25:10Z
- **Completed:** 2026-02-14T03:29:29Z
- **Tasks:** 3
- **Files modified:** 6

## Accomplishments
- Migrated from bincode to postcard for deterministic serialization
- Created replay file format with MBRS magic bytes and version checking
- Implemented compressed file I/O with zstd level 3
- Built deterministic world state hashing with blake3 (verified with 10-tick identical sim test)
- Established snapshot utilities for world state serialization

## Task Commits

Each task was committed atomically:

1. **Task 1: Migrate dependencies** - `73d5b4f` (chore)
2. **Task 2: Create replay format types** - `752e4ea` (feat)
3. **Task 3: Create snapshot serialization** - `101d519` (feat)

## Files Created/Modified
- `Cargo.toml` - Removed bincode, added postcard, zstd, blake3
- `src/lib.rs` - Added pub mod replay
- `src/replay/mod.rs` - Public replay module API
- `src/replay/format.rs` - ReplayFile, ReplayHeader, ReplayMetadata, TickFrame types with compressed save/load
- `src/replay/snapshot.rs` - StateSnapshot, WorldStateData, hash_world_state(), serialize_world_state()

## Decisions Made

**1. Postcard for serialization (replaces bincode)**
- Rationale: Deterministic, schema evolution support, smaller size, actively maintained
- Impact: All replay types use postcard::to_allocvec and from_bytes

**2. zstd level 3 for compression**
- Rationale: Balance of compression ratio and speed; replays aren't written in hot path
- Impact: ReplayFile::save() compresses with level 3, load() decompresses

**3. Sort all collections by ID before serialization**
- Rationale: ECS entity iteration order is non-deterministic; sorting ensures hash consistency
- Impact: units, control_points, resource_nodes sorted in serialize_world_state()

**4. MBRS magic bytes with version field**
- Rationale: Fast file format detection without decompressing, supports future format upgrades
- Impact: save() writes raw header, load() validates before decompression

**5. Raw header before compressed body**
- Rationale: Version check without deserializing entire file
- Impact: File structure: [magic:4][version:2][compression:1][postcard+zstd body]

**6. WorldStateData as serializable ECS representation**
- Rationale: bevy_ecs::World cannot be directly serialized; need custom types
- Impact: Created MatchStateData, UnitStateData, ControlPointData, ResourceNodeData

**7. Serialize fixed-point as raw i32 bits**
- Rationale: Ensures exact reproduction of fixed-point values when deserializing
- Impact: pos.x.to_bits() in serialization, will use from_bits() in deserialization

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

**1. Borrow checker error in test_snapshot_roundtrip**
- Issue: `sim.world_mut()` and `sim.current_tick()` borrowed simultaneously
- Fix: Extracted tick to variable before world borrow
- Resolution: Test passes, pattern documented for future snapshot tests

**2. Test assertion wrong unit count (expected 8, actual 10)**
- Issue: Test assumed 4 units per team, setup actually spawns 5 per team
- Fix: Updated assertion to expect 10 units
- Resolution: Verified by reading setup.rs spawn configuration

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for Phase 3 Plan 02 (Replay Recorder):**
- ReplayFile format defined and tested
- StateSnapshot utilities ready for periodic snapshots
- WorldStateData serialization working for full ECS state
- TickFrame ready to store per-tick actions
- Deterministic hashing verified (identical simulations produce identical hashes)

**Ready for Phase 3 Plan 03 (Replay Player):**
- ReplayFile::load() tested and working
- deserialize_world_state() ready for snapshot-based seeking
- File format versioning in place for compatibility checks

**Ready for Phase 3 Plan 04 (Replay Verification):**
- hash_world_state() produces deterministic blake3 hashes
- StateSnapshot includes integrity hash for verification
- Snapshot interval constant (SNAPSHOT_INTERVAL = 100) defined

**Blockers:** None

**Concerns:** None - all success criteria met, zero regressions (87/87 tests passing)

---
*Phase: 03-replay-system*
*Completed: 2026-02-14*
