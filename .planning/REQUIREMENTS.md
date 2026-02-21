# Requirements: MoltBots Battleground v4.0

**Defined:** 2026-02-20
**Core Value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable

## v4.0 Requirements

### Server Cleanup

- [ ] **SRVR-01**: VP fields, control point components, and objective systems removed from server codebase
- [ ] **SRVR-02**: Clean break on old replays -- delete all VP/CP fields and enum variants (no users, old replays are dev artifacts)
- [ ] **SRVR-03**: System ordering chain reconnected after capture/VP system removal (death_system -> channeling_system)
- [ ] **SRVR-04**: Observe protocol replaces VP/control_points with building_counts per team
- [ ] **SRVR-05**: MatchEnd protocol replaces final_vp with winning team building count
- [ ] **SRVR-06**: VP-related event types deleted (clean break, no backward compat needed)

### Replay Export

- [x] **RPLY-01**: Server auto-exports JSON replay alongside binary .mbreplay after each match
- [x] **RPLY-02**: export.rs unit type mapping fixed (v2.0+ unit types, not v1.0 names)
- [x] **RPLY-03**: JSON export includes events, per-team resources, and upgrades (currently stripped)
- [x] **RPLY-04**: Viewer can load auto-exported JSON replays directly

### Viewer Cleanup

- [ ] **VCLN-01**: ControlPoints component and all VP display code deleted from viewer
- [ ] **VCLN-02**: Scoreboard shows building counts as win condition indicator
- [ ] **VCLN-03**: HealthBars useState/useFrame anti-pattern fixed (no React re-renders per frame)
- [ ] **VCLN-04**: Old replays (missing VP/CP fields) load gracefully in viewer

### Visual -- Lighting & Post-Processing

- [ ] **VLIT-01**: Three-point lighting system (ambient + directional + fill)
- [ ] **VLIT-02**: Soft shadows from directional light on units and buildings
- [ ] **VLIT-03**: Bloom post-processing with luminance threshold (selective glow on effects/resources)
- [ ] **VLIT-04**: Tone mapping and ambient occlusion post-processing

### Visual -- Terrain

- [ ] **VTRN-01**: Terrain has subtle grid lines or texture variation
- [ ] **VTRN-02**: Map boundary markers visible
- [ ] **VTRN-03**: High ground visually distinct from low ground (elevation, color, or shading)

### Visual -- Entity Meshes

- [ ] **VMSH-01**: 8 unit types have distinct composed meshes (not identical boxes)
- [ ] **VMSH-02**: Units show team colors clearly
- [ ] **VMSH-03**: 8 building types have distinct shapes per type
- [ ] **VMSH-04**: Buildings show construction progress visualization
- [ ] **VMSH-05**: Buildings show team colors clearly

### Visual -- Combat VFX

- [ ] **VFXC-01**: Unit death has visual effect (explosion, fade, particle burst)
- [ ] **VFXC-02**: Building destruction has visual effect (collapse, debris)
- [ ] **VFXC-03**: Attack visualization (projectile trails or attack lines between attacker and target)
- [ ] **VFXC-04**: Screen shake on large combat events (siege tank fire, building destruction)

### Visual -- HUD & Spectator

- [ ] **VHUD-01**: Army composition sidebar showing unit counts per type for each team
- [ ] **VHUD-02**: Kill feed / event log showing combat events during replay
- [ ] **VHUD-03**: Minimap showing unit positions and map overview
- [ ] **VHUD-04**: Replay controls polished (cleaner timeline, speed indicator, match outcome)

### Game Balance & Map

- [x] **BALN-01**: Game simulation speed reduced (unit movement and combat slower for LLM reaction times and watchability)
- [ ] **BALN-02**: Viewer default playback speed adjusted for comfortable watching
- [x] **MAP-01**: Resource locations (mineral patches, gas geysers) randomized across map using seeded RNG
- [x] **MAP-02**: Resources spread beyond starting areas to require scouting

### Agent Prompt

- [x] **AGNT-01**: LLM system prompt includes complete game reference card (all 8 unit types, stats, costs, counters, tech prerequisites, build orders, available commands)
- [x] **AGNT-02**: Win condition updated in agent prompt and world model (building elimination, no VP/control points)

## Future Requirements

### Deferred to v5.0+

- **VHUD-05**: Camera keyboard shortcuts (follow unit, jump to base, free cam)
- **VHUD-06**: SC2-style production/upgrades tabs
- **PERF-01**: WebGL billboard health bars (replace DOM-based at 200+ entities)
- **RPLY-05**: Cascaded shadow maps for large map coverage
- **RPLY-06**: Replay snapshot density increase for smoother scrubbing
- **TRNG-01**: Game data collection pipeline (win/loss labeling, decision quality scoring)
- **TRNG-02**: Fine-tuning pipeline for LLM agent improvement
- **TRNG-03**: Self-play evaluation harness

## Out of Scope

| Feature | Reason |
|---------|--------|
| GLTF/external 3D models | Composed primitives sufficient; avoids asset pipeline complexity |
| Live match streaming | Replay-only viewer; live streaming is different architecture |
| Map editor | Developer builds maps in code; visual editor is separate product |
| Custom shaders (three-custom-shader-material) | Standard materials + Bloom likely sufficient; defer unless needed |
| Air unit visuals | No air units in game (out of scope since v2.0) |
| Mobile viewer | Desktop browser only |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| SRVR-01 | Phase 27 | Complete |
| SRVR-02 | Phase 27 | Complete |
| SRVR-03 | Phase 27 | Complete |
| SRVR-04 | Phase 27 | Complete |
| SRVR-05 | Phase 27 | Complete |
| SRVR-06 | Phase 27 | Complete |
| RPLY-01 | Phase 28 | Complete |
| RPLY-02 | Phase 28 | Complete |
| RPLY-03 | Phase 28 | Complete |
| RPLY-04 | Phase 28 | Complete |
| VCLN-01 | Phase 29 | Complete |
| VCLN-02 | Phase 29 | Complete |
| VCLN-03 | Phase 29 | Complete |
| VCLN-04 | Phase 29 | Complete |
| VLIT-01 | Phase 30 | Complete |
| VLIT-02 | Phase 30 | Complete |
| VLIT-03 | Phase 30 | Complete |
| VLIT-04 | Phase 30 | Complete |
| VTRN-01 | Phase 30 | Complete |
| VTRN-02 | Phase 30 | Complete |
| VTRN-03 | Phase 30 | Complete |
| VMSH-01 | Phase 31 | Complete |
| VMSH-02 | Phase 31 | Complete |
| VMSH-03 | Phase 31 | Complete |
| VMSH-04 | Phase 31 | Complete |
| VMSH-05 | Phase 31 | Complete |
| VFXC-01 | Phase 32 | Complete |
| VFXC-02 | Phase 32 | Complete |
| VFXC-03 | Phase 32 | Complete |
| VFXC-04 | Phase 32 | Complete |
| VHUD-01 | Phase 33 | Complete |
| VHUD-02 | Phase 33 | Complete |
| VHUD-03 | Phase 33 | Complete |
| VHUD-04 | Phase 33 | Complete |
| BALN-01 | Phase 34 | Complete |
| BALN-02 | Phase 33 | Complete |
| MAP-01 | Phase 34 | Complete |
| MAP-02 | Phase 34 | Complete |
| AGNT-01 | Phase 34 | Complete |
| AGNT-02 | Phase 34 | Complete |

**Coverage:**
- v4.0 requirements: 40 total
- Mapped to phases: 40
- Unmapped: 0

---
*Requirements defined: 2026-02-20*
*Last updated: 2026-02-20 -- Phase 34 requirements marked Complete (BALN-01, MAP-01, MAP-02, AGNT-01, AGNT-02) — ALL v4.0 requirements complete*
