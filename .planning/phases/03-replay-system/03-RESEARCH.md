# Phase 3: Replay System - Research

**Researched:** 2026-02-13
**Domain:** Deterministic replay system, event logging, binary serialization, compression
**Confidence:** HIGH

## Summary

Replay systems for deterministic simulations record inputs (seed + agent actions) rather than full state, allowing identical re-execution. The standard approach involves: (1) capturing seed and all agent commands per tick, (2) periodic state snapshots for fast seeking, (3) binary serialization with compression (zstd), (4) version tagging for compatibility, and (5) hash-based verification of deterministic behavior.

**Key architectural insight:** Since the simulation is already deterministic (Phase 1 proven with 100-run tests), replay is straightforward: store seed + action stream, re-run simulation to verify. The challenge is making replays **seekable** (snapshot-based) and **space-efficient** (zstd compression).

**Critical dependency issue:** bincode (currently in Cargo.toml as "2.0") is unmaintained. The crate.io version 3.0.0 is a deprecation notice. Recommended migration to **postcard** (well-maintained, serde-compatible, embedded-focused) or **rkyv** (zero-copy, fastest).

**Primary recommendation:** Use postcard for serialization (drop-in serde replacement), zstd for compression (level 3 default), blake3 for state hashing (verification), and implement periodic full-state snapshots every N ticks for seeking.

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| postcard | 1.x (latest) | Binary serialization | Drop-in serde replacement, maintained, embedded-focused, variable-length encoding |
| zstd | 0.13.3+ | Compression | Industry-standard, excellent ratio/speed, streaming support, 190M+ downloads |
| blake3 | 1.x (latest) | State hashing | Fastest cryptographic hash, incremental updates, deterministic, official Rust impl |
| serde | 1.x | Serialization framework | Already in project, all replay types use `#[derive(Serialize, Deserialize)]` |

**Note on bincode:** The project currently lists `bincode = "2.0"` in Cargo.toml. This must be replaced before Phase 3 implementation:
- bincode 1.x: legacy, uses serde
- bincode 2.0: beta, never released stable
- bincode 3.0.0: deprecation notice (crate unmaintained due to doxxing incident)
- **Migration path:** Replace with postcard (same serde integration, better maintained)

Sources:
- [bincode 3.0.0 deprecation notice](https://docs.rs/crate/bincode/latest)
- [postcard official docs](https://docs.rs/postcard/latest/postcard/)
- [zstd Rust crate](https://docs.rs/zstd/latest/zstd/)
- [blake3 official implementation](https://docs.rs/blake3/latest/blake3/)

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| rkyv | 0.x (latest) | Zero-copy deserialization | Alternative to postcard if seeking performance is critical (faster access to snapshots) |

**Alternatives Considered:**

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| postcard | rkyv | rkyv is faster (zero-copy) but more complex API, requires validation, less embedded-friendly |
| postcard | bincode2 (fork) | bincode2 maintains bincode API but is community fork, less ecosystem support |
| zstd | lz4 | lz4 is faster but lower compression ratio (zstd better for file storage) |
| blake3 | sha256 | sha256 is slower (2x) but more universally available (blake3 better for performance) |

**Installation:**

```bash
# Remove bincode, add postcard + zstd + blake3
cargo remove bincode
cargo add postcard zstd blake3
```

Existing deps already in Cargo.toml: serde, serde_json (for metadata)

## Architecture Patterns

### Recommended Project Structure

```
src/
├── replay/              # New module for Phase 3
│   ├── mod.rs           # Public API
│   ├── recorder.rs      # ReplayRecorder (captures actions during match)
│   ├── player.rs        # ReplayPlayer (re-executes from file)
│   ├── format.rs        # File format structs (header, metadata, frames)
│   ├── snapshot.rs      # Snapshot creation/loading for seeking
│   └── verify.rs        # Determinism verification (hash comparison)
└── server/
    └── orchestrator.rs  # Modified to use ReplayRecorder
```

### Pattern 1: Input Recording (Not State Recording)

**What:** Record seed + agent actions per tick, not full game state. Re-execute simulation to reconstruct state.

**Why:** Deterministic simulations allow this. Much smaller files (actions are tiny compared to full ECS state).

**Example structure:**
```rust
// Source: Based on StarCraft 2 replay format research
// https://sc2reader.readthedocs.io/en/latest/articles/whatsinareplay.html

#[derive(Serialize, Deserialize)]
struct ReplayFile {
    header: ReplayHeader,
    metadata: ReplayMetadata,
    frames: Vec<TickFrame>,
    snapshots: Vec<StateSnapshot>, // Periodic full state
}

#[derive(Serialize, Deserialize)]
struct ReplayHeader {
    magic: [u8; 4],      // "MBRS" (MoltBots Replay System)
    version: u16,        // Format version for compatibility
    compression: u8,     // 0=none, 1=zstd
}

#[derive(Serialize, Deserialize)]
struct ReplayMetadata {
    sim_version: String, // e.g. "0.1.0" (from Cargo.toml)
    seed: u64,
    timestamp: u64,
    duration_ticks: u64,
}

#[derive(Serialize, Deserialize)]
struct TickFrame {
    tick: u64,
    team0_actions: Vec<UnitAction>, // Already defined in protocol.rs
    team1_actions: Vec<UnitAction>,
}

#[derive(Serialize, Deserialize)]
struct StateSnapshot {
    tick: u64,
    state_hash: [u8; 32],     // blake3 hash of full ECS state
    serialized_state: Vec<u8>, // Serialized World state
}
```

**When to use:** Always for deterministic game replays. Only record state when seeking is required.

### Pattern 2: Periodic Snapshots for Seeking

**What:** Store full simulation state every N ticks (e.g., every 100 ticks = 10 seconds at 10Hz).

**Why:** Allows seeking to arbitrary tick without replaying entire match. Trade space for time.

**Example:**
```rust
// Source: Based on undo.io snapshots documentation
// https://docs.undo.io/Snapshots.html

const SNAPSHOT_INTERVAL: u64 = 100; // Every 10 seconds at 10Hz

impl ReplayRecorder {
    pub fn tick(&mut self, tick: u64, world: &World) {
        // Record actions for this tick
        self.frames.push(TickFrame { tick, team0_actions, team1_actions });

        // Create snapshot every N ticks
        if tick % SNAPSHOT_INTERVAL == 0 {
            let snapshot = StateSnapshot {
                tick,
                state_hash: hash_world_state(world),
                serialized_state: serialize_world(world),
            };
            self.snapshots.push(snapshot);
        }
    }
}

impl ReplayPlayer {
    pub fn seek(&mut self, target_tick: u64) {
        // Find nearest snapshot before target
        let snapshot = self.snapshots
            .iter()
            .rev()
            .find(|s| s.tick <= target_tick)
            .unwrap_or(&self.snapshots[0]);

        // Load snapshot state
        self.sim = deserialize_world(&snapshot.serialized_state);

        // Replay forward from snapshot to target tick
        for tick in snapshot.tick..target_tick {
            self.apply_frame(tick);
            self.sim.tick();
        }
    }
}
```

**When to use:** When viewers need to scrub through replays. If only verification is needed (no viewer), can skip snapshots.

**Trade-off:** Snapshots add file size (~100-500KB per snapshot for typical ECS state). Every 100 ticks over 7200-tick match = 72 snapshots = ~7-36MB. Compressed with zstd, likely 2-10MB.

### Pattern 3: Version Tagging and Magic Bytes

**What:** File header includes magic number (4 bytes) and version (2 bytes) for compatibility checking.

**Why:** Allows detecting incompatible replay files early, supports format evolution.

**Example:**
```rust
// Source: Rust file format versioning patterns
// https://users.rust-lang.org/t/matching-an-array-of-bytes-file-headers-precisely/52259

const REPLAY_MAGIC: [u8; 4] = *b"MBRS"; // MoltBots Replay System
const CURRENT_VERSION: u16 = 1;

impl ReplayFile {
    pub fn load(path: &Path) -> Result<Self, ReplayError> {
        let mut file = File::open(path)?;
        let mut header_bytes = [0u8; 6];
        file.read_exact(&mut header_bytes)?;

        // Check magic bytes
        if &header_bytes[0..4] != &REPLAY_MAGIC {
            return Err(ReplayError::InvalidMagic);
        }

        // Check version
        let version = u16::from_le_bytes([header_bytes[4], header_bytes[5]]);
        if version > CURRENT_VERSION {
            return Err(ReplayError::UnsupportedVersion(version));
        }

        // Decompress and deserialize rest of file
        // ...
    }
}
```

**When to use:** Always. Critical for forward compatibility as simulation evolves.

### Pattern 4: Zstd Compression with Framing

**What:** Compress entire replay file with zstd after serialization. Use level 3 (default) for balanced speed/ratio.

**Why:** Replay files can be large (thousands of action frames + snapshots). Zstd achieves 5-10x compression with minimal CPU cost.

**Example:**
```rust
// Source: zstd Rust crate documentation
// https://docs.rs/zstd/latest/zstd/

use zstd::stream::encode_all;
use zstd::stream::decode_all;

impl ReplayRecorder {
    pub fn save(&self, path: &Path) -> Result<(), ReplayError> {
        // Serialize to bytes with postcard
        let serialized = postcard::to_allocvec(&self.replay_file)?;

        // Compress with zstd (level 3 = default)
        let compressed = encode_all(&serialized[..], 3)?;

        // Write to file
        std::fs::write(path, compressed)?;
        Ok(())
    }
}

impl ReplayFile {
    pub fn load(path: &Path) -> Result<Self, ReplayError> {
        // Read compressed file
        let compressed = std::fs::read(path)?;

        // Decompress
        let decompressed = decode_all(&compressed[..])?;

        // Deserialize with postcard
        let replay: ReplayFile = postcard::from_bytes(&decompressed)?;
        Ok(replay)
    }
}
```

**When to use:** Always for file storage. Skip compression for in-memory debugging.

**Compression levels:**
- Level 1: Fastest, lower ratio (~3x)
- Level 3: Default, balanced (~5-7x)
- Level 9-15: Slower, better ratio (~8-10x)
- Level 20+: Very slow, extreme ratio (avoid for real-time use)

Source: [zstd compression levels](https://facebook.github.io/zstd/)

### Pattern 5: Hash-Based Verification

**What:** Compute hash of final simulation state. Compare across multiple replays of same seed+actions to verify determinism.

**Why:** Catch non-determinism bugs. Validate replay file integrity.

**Example:**
```rust
// Source: blake3 incremental hashing
// https://docs.rs/blake3/latest/blake3/

use blake3::Hasher;

fn hash_world_state(world: &World) -> [u8; 32] {
    let mut hasher = Hasher::new();

    // Hash all deterministic components
    // Order matters! Must be consistent.

    // 1. Tick counter
    let tick = world.get_resource::<TickCounter>().unwrap();
    hasher.update(&tick.current.to_le_bytes());

    // 2. Match state (VP, winner, etc.)
    let match_state = world.get_resource::<MatchState>().unwrap();
    hasher.update(&postcard::to_allocvec(match_state).unwrap());

    // 3. All entities (sorted by UnitId for consistency)
    let mut units: Vec<_> = world.query::<&Unit>().iter(world).collect();
    units.sort_by_key(|u| u.id);
    for unit in units {
        hasher.update(&postcard::to_allocvec(&unit).unwrap());
    }

    // ... hash other components

    hasher.finalize().into()
}

#[cfg(test)]
fn test_deterministic_replay() {
    let seed = 42;

    // Run match 100 times
    let mut hashes = Vec::new();
    for _ in 0..100 {
        let mut sim = Simulation::new_with_setup(seed);
        // Apply same actions...
        sim.run_match();
        hashes.push(hash_world_state(sim.world()));
    }

    // All hashes must be identical
    assert!(hashes.iter().all(|h| h == &hashes[0]));
}
```

**When to use:** Always for verification tests. Optionally in snapshot metadata for integrity checks.

### Anti-Patterns to Avoid

- **Recording full state every tick:** Massive file sizes. Use input recording instead (proven deterministic).
- **JSON for replay files:** 10-50x larger than binary formats. Use postcard + zstd.
- **No version tagging:** Breaks replay files when simulation changes. Always include sim version.
- **Forward-only seeking:** Users expect scrubbing. Include periodic snapshots.
- **Ignoring compression:** Replay files can be 50-500MB uncompressed. zstd reduces to 5-50MB with minimal CPU.
- **No verification:** Determinism bugs are subtle. Always hash final state in tests.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Binary serialization | Custom byte packing | postcard | Variable-length encoding, serde integration, well-tested |
| Compression | Custom RLE/delta encoding | zstd | Industry-proven, 5-10x ratio, streaming support |
| Cryptographic hashing | Custom hash function | blake3 | Fastest available, cryptographically secure, incremental updates |
| Seekable archives | Custom indexing | Periodic snapshots + binary search | Simple, proven pattern from debuggers/RTS games |
| Version compatibility | String matching | Magic bytes + u16 version | Standard file format practice |

**Key insight:** Replay systems are deceptively complex. Serialization, compression, seeking, and versioning all have subtle edge cases. Use battle-tested libraries.

## Common Pitfalls

### Pitfall 1: Non-Deterministic Serialization Order

**What goes wrong:** Serializing HashMap/HashSet without sorting produces different bytes each run, causing hash verification to fail.

**Why it happens:** Hash-based collections use randomized iteration order (SipHash seed).

**How to avoid:**
- Use BTreeMap/BTreeSet for deterministic iteration
- Sort Vec before serializing
- For World state: always sort entities by UnitId before hashing

**Warning signs:** Hash verification fails even with identical game logic.

**Example:**
```rust
// BAD: Non-deterministic
let units: Vec<_> = world.query::<&Unit>().iter(world).collect();
hasher.update(&postcard::to_allocvec(&units).unwrap());

// GOOD: Deterministic
let mut units: Vec<_> = world.query::<&Unit>().iter(world).collect();
units.sort_by_key(|u| u.id); // Consistent ordering
hasher.update(&postcard::to_allocvec(&units).unwrap());
```

### Pitfall 2: Forgetting to Bump Version on Format Changes

**What goes wrong:** Old replay files crash or produce garbage when simulation changes.

**Why it happens:** Format version not incremented when adding/removing fields.

**How to avoid:**
- Increment `REPLAY_VERSION` any time ReplayFile/TickFrame/StateSnapshot struct changes
- Increment `sim_version` (in metadata) when simulation logic changes (even if format is same)
- Document version changelog

**Warning signs:** Old replays fail to deserialize or produce wrong results.

**Example:**
```rust
// Before: v1
struct TickFrame {
    tick: u64,
    actions: Vec<UnitAction>,
}

// After: v2 (added per-team actions)
struct TickFrame {
    tick: u64,
    team0_actions: Vec<UnitAction>, // NEW
    team1_actions: Vec<UnitAction>, // NEW
}

// Must increment REPLAY_VERSION from 1 -> 2
const CURRENT_VERSION: u16 = 2; // Was 1
```

### Pitfall 3: Snapshots Without Hashes Fail Silent Corruption

**What goes wrong:** Corrupted snapshot loads successfully but produces wrong replay results.

**Why it happens:** No integrity check on deserialized state.

**How to avoid:**
- Store blake3 hash with every snapshot
- Verify hash after deserialization
- Fail loudly on mismatch

**Warning signs:** Seeking produces different results than full replay.

**Example:**
```rust
#[derive(Serialize, Deserialize)]
struct StateSnapshot {
    tick: u64,
    state_hash: [u8; 32],     // REQUIRED
    serialized_state: Vec<u8>,
}

impl ReplayPlayer {
    fn load_snapshot(&mut self, snapshot: &StateSnapshot) -> Result<(), ReplayError> {
        // Deserialize state
        let world: World = postcard::from_bytes(&snapshot.serialized_state)?;

        // Verify hash
        let actual_hash = hash_world_state(&world);
        if actual_hash != snapshot.state_hash {
            return Err(ReplayError::CorruptedSnapshot {
                tick: snapshot.tick,
                expected: snapshot.state_hash,
                actual: actual_hash,
            });
        }

        self.sim.world = world;
        Ok(())
    }
}
```

### Pitfall 4: Uncompressed Replay Files Fill Disk

**What goes wrong:** 1000 matches = 50GB of replay files (uncompressed).

**Why it happens:** Forgetting zstd compression step.

**How to avoid:**
- Always compress before writing to disk
- Use `zstd::stream::encode_all()` wrapper (simple API)
- Monitor file sizes in tests

**Warning signs:** Replay folder grows to gigabytes after few dozen matches.

**Example:**
```rust
// BAD: 50MB per match
std::fs::write(path, postcard::to_allocvec(&replay)?)?;

// GOOD: 5-10MB per match (5-10x smaller)
let serialized = postcard::to_allocvec(&replay)?;
let compressed = zstd::encode_all(&serialized[..], 3)?;
std::fs::write(path, compressed)?;
```

### Pitfall 5: Seeking Past Last Snapshot Panics

**What goes wrong:** Seeking to tick beyond last snapshot causes index-out-of-bounds panic.

**Why it happens:** Assuming snapshots exist for all ticks.

**How to avoid:**
- Clamp target tick to valid range
- Handle "no snapshot before target" case gracefully
- Create snapshot at tick 0 (always available)

**Warning signs:** Crashes when seeking near end of replay.

**Example:**
```rust
// BAD: Panics if no snapshot before target
let snapshot = self.snapshots
    .iter()
    .rev()
    .find(|s| s.tick <= target_tick)
    .unwrap(); // PANIC if empty or all snapshots > target

// GOOD: Fallback to tick 0 snapshot
let snapshot = self.snapshots
    .iter()
    .rev()
    .find(|s| s.tick <= target_tick)
    .unwrap_or(&self.snapshots[0]); // Always create snapshot at tick 0

// BETTER: Clamp to valid range
let max_tick = self.replay.metadata.duration_ticks;
let clamped = target_tick.min(max_tick);
```

## Code Examples

Verified patterns from official sources:

### Postcard Serialization

```rust
// Source: https://docs.rs/postcard/latest/postcard/
use postcard;

// Serialize to Vec<u8> (requires alloc feature)
let serialized: Vec<u8> = postcard::to_allocvec(&replay_file)?;

// Deserialize from &[u8]
let replay: ReplayFile = postcard::from_bytes(&serialized)?;
```

### Zstd Compression

```rust
// Source: https://docs.rs/zstd/latest/zstd/
use zstd::stream::{encode_all, decode_all};

// Compress
let compressed = encode_all(&data[..], 3)?; // level 3 = default

// Decompress
let decompressed = decode_all(&compressed[..])?;
```

### Blake3 Hashing

```rust
// Source: https://docs.rs/blake3/latest/blake3/
use blake3::Hasher;

let mut hasher = Hasher::new();
hasher.update(b"data chunk 1");
hasher.update(b"data chunk 2");
let hash: [u8; 32] = hasher.finalize().into();
```

### File I/O with Magic Bytes

```rust
// Source: File format versioning best practices
use std::fs::File;
use std::io::{Read, Write};

// Write
let mut file = File::create(path)?;
file.write_all(&REPLAY_MAGIC)?;  // 4 bytes
file.write_all(&version.to_le_bytes())?; // 2 bytes
file.write_all(&compressed_data)?;

// Read
let mut file = File::open(path)?;
let mut magic = [0u8; 4];
file.read_exact(&mut magic)?;
if magic != REPLAY_MAGIC {
    return Err(ReplayError::InvalidMagic);
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| bincode 1.x | postcard / rkyv | 2025 (bincode unmaintained) | Migration required, postcard is drop-in serde replacement |
| JSON replays | Binary + compression | Always been standard | 10-50x size reduction |
| Full state recording | Input recording (deterministic) | RTS game standard (1990s+) | 100-1000x size reduction for deterministic sims |
| Forward-only replay | Snapshot-based seeking | Debuggers (2010s), RTS games | Enables scrubbing/time-travel |
| sha256 | blake3 | 2020+ | 2x faster hashing |

**Deprecated/outdated:**
- **bincode:** Development ceased (doxxing incident), version 3.0.0 is deprecation notice. Use postcard or rkyv.
- **State-based replay (for deterministic sims):** Wasteful. Record inputs, re-execute.
- **No compression:** Modern CPUs handle zstd easily, 5-10x savings worth it.

## Open Questions

Things that couldn't be fully resolved:

1. **Snapshot interval optimization**
   - What we know: Common range is 50-200 ticks (5-20 seconds at 10Hz). Trade space for seek speed.
   - What's unclear: Optimal interval depends on average match duration, file size constraints, viewer usage patterns.
   - Recommendation: Start with 100 ticks (10 seconds). Make configurable. Profile actual file sizes.

2. **World serialization complexity**
   - What we know: bevy_ecs World has no built-in serialize. Must manually serialize all Resources and Components.
   - What's unclear: Which components need serialization? All? Subset? Do derived components (fog-of-war) need saving?
   - Recommendation: Serialize only "source of truth" components (Unit, FixedPos, Alive, etc.). Recompute derived state during replay. Test with round-trip serialization in Phase 3.

3. **Replay verification scope**
   - What we know: Hash final state to verify determinism. Could hash every tick (expensive) or just final (fast).
   - What's unclear: How frequently to verify during replay? Only at snapshots? Every tick?
   - Recommendation: Hash at snapshot ticks (every 100 ticks). Full verification is test-only (not viewer feature).

4. **Compatibility with future simulation changes**
   - What we know: Version tagging catches incompatible replays. But can we support multiple versions?
   - What's unclear: Should ReplayPlayer support replaying old versions with compatibility shims?
   - Recommendation: v1 just detects incompatibility and rejects. v2+ can add version-specific deserialization if needed.

## Sources

### Primary (HIGH confidence)

**Official Rust crate documentation:**
- [postcard docs](https://docs.rs/postcard/latest/postcard/) - Serialization library
- [zstd docs](https://docs.rs/zstd/latest/zstd/) - Compression library
- [blake3 docs](https://docs.rs/blake3/latest/blake3/) - Hashing library
- [bincode deprecation](https://docs.rs/crate/bincode/latest) - Unmaintained status

**Research on replay patterns:**
- [StarCraft 2 replay format](https://sc2reader.readthedocs.io/en/latest/articles/whatsinareplay.html) - Industry example of input-based replay
- [Undo.io snapshots](https://docs.undo.io/Snapshots.html) - Snapshot-based seeking in debuggers

### Secondary (MEDIUM confidence)

**Community research and benchmarks:**
- [Rust serialization benchmarks](https://github.com/djkoloski/rust_serialization_benchmark) - Performance comparison of postcard, rkyv, bincode
- [rkyv performance article](https://david.kolo.ski/blog/rkyv-is-faster-than/) - Zero-copy deserialization benefits
- [League of Legends replay system](https://gist.github.com/1lann/885f6b85b99d19b88bec) - Real-world game replay architecture
- [File format versioning discussion](https://users.rust-lang.org/t/matching-an-array-of-bytes-file-headers-precisely/52259) - Magic bytes pattern

**Best practices articles:**
- [Game Developer: Replay pitfalls](https://www.gamedeveloper.com/design/things-that-can-muddle-your-replay-feature) - Common mistakes
- [Deterministic replay survey (ACM)](https://dl.acm.org/doi/10.1145/2790077) - Academic overview
- [zstd Rust guide 2025](https://generalistprogrammer.com/tutorials/zstd-rust-crate-guide) - Practical compression usage

### Tertiary (LOW confidence - marked for validation)

- [Rust game Facepunch logging](https://www.pcgamer.com/games/survival-crafting/rust-devs-surveil-cheaters-like-theyre-playing-an-rts-game-every-gun-shot-every-message-every-dropped-item-every-kind-of-interaction-is-logged/) - Anecdote about comprehensive event logging (illustrative, not technical)

## Metadata

**Confidence breakdown:**
- Standard stack: **HIGH** - Official docs for postcard/zstd/blake3, bincode deprecation verified
- Architecture: **HIGH** - SC2 replay format, debugger snapshots (Undo.io), file format versioning are well-documented patterns
- Pitfalls: **MEDIUM-HIGH** - Serialization order determinism is proven issue, other pitfalls are logical consequences (compression size, version bumping) but not explicitly documented for this use case
- bevy_ecs serialization: **MEDIUM** - No official bevy_ecs snapshot feature, will require manual component iteration

**Research date:** 2026-02-13
**Valid until:** ~60 days (stable domain - replay patterns unchanged for decades, library APIs mature)

**Critical action item:** Replace `bincode = "2.0"` with `postcard` before Phase 3 implementation. Bincode is unmaintained.
