# Phase 28: Replay Export Pipeline - Context

**Gathered:** 2026-02-20
**Status:** Ready for planning

<domain>
## Phase Boundary

Every match auto-exports a viewer-ready JSON replay alongside the binary .mbreplay. The JSON has correct v2.0+ unit type names, includes all events, per-team resources with income rates, and per-team upgrade state. The viewer can load these JSON replays directly via file picker or URL parameter.

</domain>

<decisions>
## Implementation Decisions

### Auto-export trigger & format
- Export happens automatically after every match (no CLI flag needed)
- JSON file goes in a subdirectory relative to the .mbreplay (e.g., `exports/`)
- Full metadata header: winner, duration, team names, map info, building/unit counts at end

### Data completeness
- All events included per snapshot (attacks, deaths, construction, production, economy — everything)
- Per-team resource totals per snapshot: minerals, gas, supply_used, supply_cap
- Per-team income rate per snapshot: minerals/gas gathered per tick
- Per-team upgrade list per snapshot: which upgrades each team has completed
- Entity positions use raw game coordinates (0-96 tile positions, viewer handles scaling)

### Unit type mapping
- Fix the v1.0 name mapping to use correct v2.0+ unit type names
- Building types get same human-readable treatment as units

### Viewer loading path
- File picker for manual use + URL parameter for linking/automation (both supported)
- Progress bar shown while parsing large replays
- Error message + "try again" on corrupt/wrong format files

### Claude's Discretion
- Single file vs split JSON structure (based on typical replay sizes)
- Exact unit/building type name format (PascalCase vs snake_case — match existing conventions)
- Whether to keep .mbreplay support in viewer alongside JSON (practical decision)
- Subdirectory naming convention for exports
- JSON schema design and nesting structure

</decisions>

<specifics>
## Specific Ideas

- Research flagged that the current export at `src/cli/export.rs` strips events to empty arrays and zeros out resource fields — this is the core bug to fix
- Auto-export hook point identified at `orchestrator.rs` (around the match-end handler)
- The export unit type mapping uses a hardcoded v1.0 array but snapshot data uses v2.0+ encoding (Worker=0, Marine=1, Tank=3, etc.)

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 28-replay-export-pipeline*
*Context gathered: 2026-02-20*
