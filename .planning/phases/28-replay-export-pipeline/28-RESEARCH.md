# Phase 28: Replay Export Pipeline - Research

**Researched:** 2026-02-20
**Domain:** Rust binary replay serialization, JSON export, TypeScript viewer replay loading
**Confidence:** HIGH

## Summary

This phase fixes the broken JSON replay export pipeline and adds auto-export after every match. The codebase already has all the moving parts (binary replay recording, a JSON export CLI command, a TypeScript replay player), but they are disconnected and the export produces incorrect data. The core work is:

1. Fixing `src/cli/export.rs` which maps unit types using a stale v1.0 encoding (tank=0, skirmisher=1, disruptor=2, scout=3) instead of the v2.0+ encoding actually stored in snapshots (Worker=0, Marine=1, Marauder=2, Tank=3, Firebat=4, Scout=5, Disruptor=6, Sniper=7), and which strips events/resources/upgrades to empty/zero values.
2. Enriching the binary snapshot format (`WorldStateData`) to capture per-team resources, upgrades, buildings, and events so the JSON export has the data to include.
3. Auto-triggering JSON export in the orchestrator after match completion.
4. Updating the viewer's `ReplayPlayer.ts` to handle the new JSON schema.

**Primary recommendation:** Fix export.rs unit type mapping, enrich WorldStateData with resources/upgrades/buildings, add auto-export call in orchestrator.rs after replay save, update viewer ReplayPlayer to consume the enriched JSON format.

## Standard Stack

### Core

This phase works entirely within the existing stack. No new libraries are needed.

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| serde + serde_json | 1.0 | JSON serialization for export | Already in Cargo.toml, used everywhere |
| postcard | 1 | Binary serialization for .mbreplay snapshots | Already used for snapshot serialization |
| bevy_ecs | 0.18.0 | ECS world queries for snapshot capture | Already the simulation foundation |

### Supporting

No additional libraries needed. The existing `std::fs` handles file I/O.

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Single JSON file | Split files (metadata.json + snapshots/) | Single file is simpler; replays are 2-36KB compressed, JSON will be ~100-500KB -- well within browser memory |

**Recommendation:** Single JSON file. Replay sizes are small (largest binary replay is 36KB; JSON expansion factor is roughly 5-10x for pretty-printed, 3-5x for compact). A 500KB JSON file is trivial for modern browsers.

## Architecture Patterns

### Current Architecture (As-Is)

```
Match Running:
  orchestrator.rs records ticks --> ReplayRecorder --> .mbreplay (binary, postcard+zstd)

Manual Export:
  CLI `replay-export` --> export.rs loads .mbreplay --> JSON to stdout

Viewer:
  ConnectionPanel file picker --> ReplayPlayer.loadFromFile() --> JSON parsed --> feedSnapshot()
```

### Target Architecture (To-Be)

```
Match Complete:
  orchestrator.rs records ticks --> ReplayRecorder --> .mbreplay (binary)
                                                  \-> exports/<match_id>.json (auto-exported)

Viewer:
  File picker OR ?replay=URL --> ReplayPlayer --> enriched JSON --> feedSnapshot()
```

### Pattern 1: Enriched Snapshot Data

**What:** Extend `WorldStateData` to include per-team resources, upgrades, buildings, and events so the JSON export has complete game state per snapshot.

**When to use:** Every snapshot capture point (tick 0, every 100 ticks, final tick).

**Current WorldStateData fields:**
```rust
pub struct WorldStateData {
    pub tick: u64,
    pub match_state: MatchStateData,
    pub units: Vec<UnitStateData>,
    pub resource_nodes: Vec<ResourceNodeData>,
    // MISSING: per-team resources, upgrades, buildings, events
}
```

**Target additional fields:**
```rust
// Add to WorldStateData:
pub team_resources: [TeamResourceData; 2],  // minerals, gas, supply per team
pub team_upgrades: [Vec<String>; 2],        // completed upgrade names per team
pub buildings: Vec<BuildingStateData>,       // all buildings with HP/type/team
pub events: Vec<EventData>,                 // events since last snapshot
```

### Pattern 2: Auto-Export Hook

**What:** After `recorder.finish()` saves the .mbreplay, immediately call the export function to produce JSON.

**Where:** `orchestrator.rs` lines 164-179 (the replay save block after the match loop).

**Key consideration:** The export function currently loads from file and re-deserializes. For auto-export, we should either:
- (a) Call `export_replay_to_json` on the just-saved .mbreplay file path, OR
- (b) Build the JSON directly from the `ReplayFile` struct in memory (more efficient, avoids re-reading from disk)

**Recommendation:** Option (b) -- add a `fn export_replay_to_json_from_replay(replay: &ReplayFile, output_path: &Path)` that takes an in-memory ReplayFile. This avoids the save-then-reload roundtrip.

### Pattern 3: Unit Type Name Resolution

**What:** Replace the hardcoded v1.0 unit type mapping in export.rs with the correct v2.0+ mapping matching `UnitStateData.unit_type` encoding.

**Current (WRONG):**
```rust
let unit_type = match u.unit_type {
    0 => "tank",        // WRONG: 0 = Worker
    1 => "skirmisher",  // WRONG: 1 = Marine
    2 => "disruptor",   // WRONG: 2 = Marauder
    3 => "scout",       // WRONG: 3 = Tank
    _ => "unknown",     // MISSING: 4-7
};
```

**Correct (v2.0+):**
```rust
let unit_type = match u.unit_type {
    0 => "Worker",
    1 => "Marine",
    2 => "Marauder",
    3 => "Tank",
    4 => "Firebat",
    5 => "Scout",
    6 => "Disruptor",
    7 => "Sniper",
    _ => "Unknown",
};
```

**Name format: PascalCase.** This matches the existing conventions throughout the codebase:
- `BuildingType::balance_key()` returns PascalCase ("TownHall", "Barracks")
- `UnitType` enum variants are PascalCase (Worker, Marine, Marauder)
- `observation.rs` uses lowercase ("worker", "marine") for the wire protocol, BUT the viewer's `UnitSnapshot.unit_type` TypeScript comment says `"Worker" | "Marine" | ...` -- there's an inconsistency in the live observation path, but the viewer handles both.
- The most recent commit (5589af7) explicitly normalizes LLM lowercase to PascalCase, confirming PascalCase is the canonical format.

### Pattern 4: Building Type Name Resolution

**What:** Buildings in snapshots should also use human-readable PascalCase names matching `BuildingType::balance_key()`.

**Current:** Buildings are not in the snapshot at all. They need to be added to `WorldStateData`.

**Target:** Use the same PascalCase format as `balance_key()`: "TownHall", "Barracks", "Armory", "TechLab", "Refinery", "Turret", "SupplyDepot", "Watchtower".

### Anti-Patterns to Avoid

- **Don't serialize entire ECS World:** Only capture the specific data fields needed. The snapshot system already does this correctly.
- **Don't duplicate unit type mappings in multiple places:** Create a single canonical `unit_type_name(id: u8) -> &'static str` function and use it in both export.rs and wherever else needed.
- **Don't break the existing .mbreplay binary format:** Extending `WorldStateData` via serde is additive; old replays will fail to deserialize with new fields. Consider using `#[serde(default)]` for backward compatibility, or accept that old replays won't export to the new JSON format (acceptable since this is a development project).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| JSON serialization | Custom string building | serde_json (already used) | Edge cases in escaping, formatting |
| File path construction | Manual string concat | `std::path::PathBuf::join()` | Cross-platform path separators |
| Directory creation | Manual checks | `std::fs::create_dir_all()` | Handles nested creation, idempotent |

**Key insight:** The entire export pipeline is straightforward serde serialization. No custom serializers needed.

## Common Pitfalls

### Pitfall 1: Snapshot Backward Compatibility

**What goes wrong:** Adding new fields to `WorldStateData` breaks deserialization of old .mbreplay files created before the change.
**Why it happens:** postcard (the binary serializer) doesn't handle missing fields like JSON does.
**How to avoid:** Two options:
  - (a) Use `#[serde(default)]` on new fields -- but postcard may not support this the same way JSON does
  - (b) Bump `CURRENT_FORMAT_VERSION` from 1 to 2, and handle version-specific deserialization
  - (c) Accept that old replays won't work (simplest; this is a dev project with 7 replay files)
**Recommendation:** Option (c) -- accept the break. Old replays can be deleted. Keep it simple.

### Pitfall 2: Events Growing Unboundedly in Snapshots

**What goes wrong:** Including ALL events from match start in every snapshot bloats file size.
**Why it happens:** EventLog accumulates events across the entire match.
**How to avoid:** Each snapshot should only include events since the PREVIOUS snapshot tick, not all events from tick 0. Use `EventLog::events_at_lod()` filtered by tick range.
**Warning signs:** JSON file size grows quadratically with match length.

### Pitfall 3: Fixed-Point to Integer Conversion

**What goes wrong:** The export currently uses bit-shifting (`u.x >> 12`, `u.hp_current >> 16`) to convert fixed-point values to integers. This is correct for the raw `to_bits()` values stored in `UnitStateData`, but it's fragile.
**Why it happens:** `UnitStateData` stores raw bit representations of I20F12 (position) and I16F16 (HP) values.
**How to avoid:** Document the conversion clearly. The existing code is correct: `x >> 12` converts I20F12 bits to integer, `hp >> 16` converts I16F16 bits to integer. Keep using this pattern.

### Pitfall 4: Viewer ReplaySnapshot Schema Mismatch

**What goes wrong:** The viewer's `ReplayPlayer.ts` expects specific fields (control_points, vp) that don't exist in v2.0+ and is missing fields that do exist (buildings, upgrades, resources).
**Why it happens:** The viewer replay types were written for v1.0 and never updated.
**How to avoid:** Update the `ReplaySnapshot` interface in `ReplayPlayer.ts` to match the new JSON export schema, and update `feedSnapshot()` to pass the new data through to `updateFromObservation()`.

### Pitfall 5: Income Rate Calculation

**What goes wrong:** The user wants "per-team income rate per snapshot: minerals/gas gathered per tick" but there's no existing income tracking system.
**Why it happens:** The economy system tracks absolute totals, not rates.
**How to avoid:** Calculate income rate as a delta between snapshots: `(current_minerals - previous_minerals) / (current_tick - previous_tick)`. This can be computed during export rather than stored in snapshots, keeping the snapshot format simple. Alternatively, compute it on the viewer side.
**Recommendation:** Compute in the export. Store absolute totals in snapshots; the export function calculates the per-snapshot delta and includes `income_minerals_per_tick` and `income_gas_per_tick` in the JSON.

## Code Examples

### Correct Unit Type Mapping (for export.rs)

```rust
// Single canonical function - use everywhere
fn unit_type_name(unit_type_id: u8) -> &'static str {
    match unit_type_id {
        0 => "Worker",
        1 => "Marine",
        2 => "Marauder",
        3 => "Tank",
        4 => "Firebat",
        5 => "Scout",
        6 => "Disruptor",
        7 => "Sniper",
        _ => "Unknown",
    }
}
```

### Building Type Mapping (for snapshot data)

```rust
fn building_type_name(building_type: &BuildingType) -> &'static str {
    building_type.balance_key() // Already returns PascalCase
}
```

### Auto-Export in Orchestrator (after match loop)

```rust
// In orchestrator.rs, after replay save (line ~165-179):
if let Some(recorder) = self.recorder.take() {
    match recorder.finish(self.sim.world_mut()) {
        Ok(Some(path)) => {
            tracing::info!("Replay saved to {:?}", path);

            // Auto-export JSON alongside binary replay
            let export_dir = path.parent()
                .unwrap_or(Path::new("."))
                .join("exports");
            std::fs::create_dir_all(&export_dir).ok();

            let json_filename = path.file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            let json_path = export_dir.join(format!("{}.json", json_filename));

            match export_replay_to_json(&path) {
                // or better: export from in-memory ReplayFile
                Ok(_) => tracing::info!("JSON replay exported to {:?}", json_path),
                Err(e) => tracing::error!("Failed to export JSON replay: {}", e),
            }
        }
        // ...
    }
}
```

### Enriched ExportSnapshot (target JSON schema)

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportSnapshot {
    tick: u64,
    units: Vec<ExportUnit>,
    buildings: Vec<ExportBuilding>,
    resource_nodes: Vec<ExportResourceNode>,
    events: Vec<ExportEvent>,
    team_resources: [ExportTeamResources; 2],
    team_upgrades: [Vec<String>; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportTeamResources {
    minerals: i32,
    gas: i32,
    supply_used: u32,
    supply_cap: u32,
    income_minerals_per_tick: f32,
    income_gas_per_tick: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportBuilding {
    building_id: u16,
    building_type: String,
    team: u8,
    x: u16,
    y: u16,
    hp: i32,
    max_hp: i32,
    is_constructing: bool,
    construction_progress: u8,
}
```

### Viewer ReplayPlayer Update

```typescript
// Updated ReplaySnapshot interface in ReplayPlayer.ts
interface ReplaySnapshot {
  tick: number;
  units: UnitSnapshot[];
  buildings: BuildingSnapshot[];
  resource_nodes: ResourceNodeSnapshot[];
  events: EventSnapshot[];
  team_resources: [TeamResources, TeamResources];
  team_upgrades: [string[], string[]];
}

interface TeamResources {
  minerals: number;
  gas: number;
  supply_used: number;
  supply_cap: number;
  income_minerals_per_tick: number;
  income_gas_per_tick: number;
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| v1.0 unit types (tank=0, skirmisher=1) | v2.0+ types (Worker=0, Marine=1, etc.) | Phase 10 (production-unit-types) | Export mapping is stale |
| Control points / VP scoring | Buildings / elimination win condition | Phase 14 (agent-api-win-conditions) | VP/CP fields vestigial |
| Manual `replay-export` CLI command | Auto-export after every match | This phase (28) | No manual step needed |
| Export strips events/resources | Export includes full game data | This phase (28) | Complete replay data |

**Deprecated/outdated:**
- v1.0 unit type names (tank, skirmisher, disruptor, scout) -- replaced in v2.0
- Control point / VP scoring -- removed in Phase 27
- `final_vp` field in replay metadata -- no longer meaningful

## Open Questions

1. **Backward compatibility with old .mbreplay files**
   - What we know: Adding fields to WorldStateData will break postcard deserialization of old files
   - What's unclear: Whether the project cares about the 7 existing replays
   - Recommendation: Accept the break. Old replays are dev artifacts. Bump format version to prevent confusing errors.

2. **Events granularity in JSON export**
   - What we know: User wants "all events" per snapshot, and the LOD system has LOD0 (everything) through LOD2 (summary only)
   - What's unclear: Whether "all events" means LOD0 (every damage tick, every movement) or LOD1 (deaths, building completions, etc.)
   - Recommendation: Include LOD1+ events in the JSON export (same as what the live viewer sees). LOD0 events like individual damage ticks would make the JSON files very large and aren't useful for the viewer. If LOD0 is desired, it can be added later.

3. **Income rate calculation timing**
   - What we know: Snapshots capture absolute resource totals; income is a derived metric
   - What's unclear: Whether to compute income at snapshot time (requires tracking previous values) or at export time (simpler)
   - Recommendation: Compute at export time. The export function has access to all snapshots and can diff consecutive ones.

## Sources

### Primary (HIGH confidence)

All findings are derived from direct codebase inspection:

- `src/cli/export.rs` -- Current export implementation with v1.0 unit type mapping (lines 119-125)
- `src/replay/snapshot.rs` -- WorldStateData structure and UnitStateData v2.0+ unit_type encoding (lines 54, 116-125)
- `src/replay/recorder.rs` -- ReplayRecorder capturing and finish() flow
- `src/replay/format.rs` -- Binary replay file format, save/load, ActionBlob
- `src/server/orchestrator.rs` -- Match loop and replay save hook (lines 164-179)
- `src/server/observation.rs` -- How live observations build unit type strings and include resources/upgrades
- `src/resources/economy.rs` -- TeamResources structure (minerals, gas, supply)
- `src/resources/upgrades.rs` -- TeamUpgrades structure and UpgradeType enum
- `src/types/event.rs` -- GameEvent enum with LOD levels
- `src/resources/events.rs` -- EventLog with LOD filtering
- `src/components/unit.rs` -- UnitType enum (Worker through Sniper)
- `src/components/building.rs` -- BuildingType enum and balance_key() returning PascalCase
- `viewer/src/systems/ReplayPlayer.ts` -- Current viewer replay loading (expects v1.0 schema with control_points, vp)
- `viewer/src/components/ConnectionPanel.tsx` -- File picker for replay loading
- `viewer/src/types/protocol.ts` -- TypeScript interfaces for ObserveMessage and snapshots

### Secondary (MEDIUM confidence)

- Replay file sizes (2.3KB - 36KB) confirm single-file JSON export is practical
- Commit 5589af7 confirms PascalCase is the canonical unit type format

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - no new libraries, all existing code
- Architecture: HIGH - all hook points identified in codebase, patterns clear
- Pitfalls: HIGH - identified through direct code inspection of the bugs and data flow gaps

**Research date:** 2026-02-20
**Valid until:** No expiry (all findings are codebase-specific, not library-dependent)
