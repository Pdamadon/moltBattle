# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-20)

**Core value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Current focus:** v4.0 -- Viewer & Cleanup

## Current Position

Phase: 34.1 - Replay VFX Event Format Fix (gap closure)
Plan: 1/1 executed
Status: Phase 34.1 complete -- replay events serialize as {tick, event_type, data}
Last activity: 2026-02-20 -- Completed 34.1-01-PLAN.md (replay event format fix)

Progress: v1.0 [====] | v2.0 [====] | v3.0 [====] | v4.0 [===========] 8/8 phases + 34.1 gap closure

## Performance Metrics

**v1.0 Velocity:**
- Total plans completed: 21
- Average duration: 8.5 min
- Total execution time: 2.96 hours

**v2.0 Velocity:**
- Total plans completed: 50
- Average duration: 4.6 min
- Total execution time: 3.54 hours

**v3.0 Velocity:**
- Total plans completed: 20
- Average duration: 4.9 min
- Total execution time: 1.62 hours

## Accumulated Context

### Decisions

- Building elimination is the win condition (VP/control points vestigial since v2.0)
- Phase 27 clean break: VP/CP fields and enum variants DELETED (no users, no backward compat)
- Fix health bar useState/useFrame anti-pattern before adding new overlay components
- Two new npm deps for viewer: @react-three/postprocessing, wawa-vfx
- Materials library before post-processing (centralized emissive values for Bloom targeting)
- Time limit = Draw with no winner (no tiebreaker), 40 minutes default
- MatchEnded.reason changed from u8 to String (clean break)
- winner field is Option<u8> in MatchEnd protocol (None = draw)
- DB winner_team stores 255 for draws
- Replay snapshot win_reason renumbered: Forfeit=0, Elimination=1, Surrender=2, Draw=3
- Replay format version bumped to 2 (exact match required, rejects v1 replays)
- Binary snapshots now include team_resources, team_upgrades, buildings, events
- JSON export uses canonical PascalCase type names (unit_type_name, building_type_name functions)
- Income rates derived at export time by diffing consecutive snapshots
- recorder.finish() returns (Option<PathBuf>, ReplayFile) tuple for in-memory export
- Auto-export JSON to exports/ subdirectory alongside .mbreplay files (fire-and-forget)
- Viewer ObserveMessage now uses building_counts (control_points/vp removed from protocol type)
- Scoreboard shows building counts per team with "Buildings" label, Draw handling for null winner
- HealthBars uses per-entity child component pattern: useRef + useFrame for 60fps, zustand for ~10Hz re-renders
- Team 1 upgrades prefixed with T2_ in merged upgrades array for replay
- Bloom luminanceThreshold=1: only meshes with toneMapped=false + emissiveIntensity>1 glow
- Grid overlay removed; terrain texture variation replaces it (30-02)
- EffectComposer order: Bloom -> SSAO -> ToneMapping (ToneMapping always last)
- CSM terrain pattern: module-level GLSL strings + useMemo uniforms + CustomShaderMaterial component
- Terrain palette muted neutral: low=#8b8578, high=#a09888, obstacle=#5c564e
- Elevation stays in JS useEffect (not CSM vertex shader) to avoid geometry/collision mismatch
- Unit meshes: mergeGeometries + vertex colors (WHITE/DARK) for accent tinting via instanceColor multiplication
- Unit geometries base at Y=0, positioned at Y=0.25 in scene to avoid terrain Z-fighting
- UNIT_HEIGHTS export provides per-type health bar positioning
- Building meshes: composed group + child mesh pattern (low-count entities, no InstancedMesh needed)
- BUILDING_HEIGHTS/BUILDING_FOOTPRINTS exported for getBuildingCenter and dependent components
- Dark accent parts (#444444) do NOT receive Bloom glow (static color)
- Construction Bloom: emissiveIntensity=2.5, emissive=#fbbf24, toneMapped=false on team-colored parts
- FallbackMesh for unknown building types (simple box)
- VFX push/drain pattern: drainEvents() only calls set() when events exist (avoids empty-frame re-renders)
- Death detection via alive-state diff (prev.alive && !unit.alive) as primary, server events as supplementary
- VFX event positions: Y=0.25 for units, Y=0.5 for buildings (matching scene heights)
- CombatVFX is single drain consumer for vfxStore (prevents multi-consumer race on drainEvents)
- wawa-vfx vfxStore.getState().emit() for imperative particle emission in useFrame (not React hook)
- Particle counts per event: 8 for death burst, 15 for building destruction (GPU budget conservative)
- Attack lines: event-triggered flash-lines (0.25s fade) not continuous lines (avoids target-matching problem)
- AttackLines uses forwardRef + useImperativeHandle for imperative event injection from CombatVFX
- CameraShake: intensity=0 default, building destruction=0.8, mass casualties (5+ deaths)=0.3, decayRate=0.65
- OrbitControls makeDefault required for CameraShake compatibility (prevents jitter with orbit damping)
- Event feed store is separate zustand store (not gameStore extension) for concern separation
- Kill feed ring buffer max 20, visible max 8, newest on top
- Default playback speed is 2x (BALN-02) with options [1, 2, 4, 8]
- Minimap uses HTML5 Canvas 2D (not Three.js) for simplicity and performance
- Keyboard shortcuts: spacebar toggles pause, left/right arrows seek +/-50 ticks (replay mode only)
- All unit move_speed halved, attack_cooldown +50% for LLM-friendly game pacing (Phase 34)
- balance.ron move_speed_thousandths = unit.rs move_speed * 1000 (manual sync pattern)
- build_time values rounded to nearest 10 for clean numbers
- Resource positions randomized within zones using SimRng, mid-map contested zones added (Phase 34-02)
- remove_resource/insert pattern for SimRng to avoid borrow conflicts with GameMap
- Mid-map resource zones are shared/contested (not per-team mirrored)
- LLM system prompt now contains complete game reference card (8 units, damage matrix, 8 buildings, 7 abilities, upgrades)
- ControlPointState class fully deleted from Python agent codebase (no backward compat needed)
- WorldModel VP/control_points attributes removed; no vestigial VP/CP code remains in agents/
- Replay event serialization: unwrap serde externally-tagged enum (extract first map value) rather than changing GameEvent serde attributes

### Pending Todos

None.

### Blockers/Concerns

- Pre-existing test failure: replay::snapshot::tests::test_unit_serialization (unrelated to v3.0/v4.0 work)
- Pre-existing integration test failures: test_full_match_with_dummy_agents, test_two_agents_queue_and_match (lobby state handling)

## Session Continuity

Last session: 2026-02-20
Stopped at: Completed 34.1-01-PLAN.md (replay VFX event format fix)
Resume file: None
Next up: None (gap closure complete)

---
*State initialized: 2026-02-13*
*Last updated: 2026-02-20 -- Completed 34.1-01-PLAN.md (replay event format fix)*
