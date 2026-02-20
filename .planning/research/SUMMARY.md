# Project Research Summary

**Project:** MoltBots Battleground v4.0 — Viewer Visual Overhaul & Server Cleanup
**Domain:** 3D WebGL RTS replay viewer (R3F/Three.js), Rust/Bevy ECS server mechanics removal, auto-export pipeline
**Researched:** 2026-02-20
**Confidence:** HIGH (server removal and architecture), MEDIUM (particle library choice)

## Executive Summary

v4.0 is a cleanup and polish milestone that touches three largely independent domains: removing a vestigial game mechanic (VP/control points) from the Rust/Bevy server, upgrading the Three.js replay viewer from a developer tool to a polished spectator experience, and auto-exporting JSON replays after every match. The key insight across all research is that the existing codebase is well-structured — the viewer already uses correct patterns (InstancedMesh, Zustand state, useFrame interpolation), and the server's VP system is already vestigial (`WinReason::VpThreshold` is marked "Legacy — no longer triggered"). The work is additive polish on a solid foundation, not a rewrite.

The recommended approach is to sequence work by dependency order: server VP/CP removal first (it is independent and unblocks viewer cleanup), then auto-export JSON (hooks into the match lifecycle with minimal risk), then viewer dead code removal, then visual overhaul in layers (lighting/post-processing, then mesh quality, then combat VFX, then HUD overlays). The viewer visual stack requires only two new dependencies — `@react-three/postprocessing` for Bloom/AO/vignette and `wawa-vfx` for GPU-instanced combat particles — because the existing pmndrs ecosystem (R3F 9.5, drei 10.7) already provides shadows, animation, and instancing.

The single highest-risk element is postcard deserialization: postcard is positional (not self-describing), so removing `ControlPointData` from `WorldStateData` without version-gating will silently corrupt or crash on all v1.0–v3.0 replay files. This must be addressed before any struct field is deleted. A secondary performance risk is the `useState` inside `useFrame` anti-pattern in `HealthBars.tsx`, which triggers 60 React re-renders per second and will amplify badly as new visual overlays are added. Fix this before building any new HUD components.

## Key Findings

### Recommended Stack

The existing stack (Three.js 0.171, R3F 9.5, drei 10.7, Zustand 5, Vite 6, TypeScript 5.7) is current and should not change. Visual overhaul requires exactly two new npm packages: `@react-three/postprocessing` (Bloom, N8AO ambient occlusion, vignette, SMAA — merged into a single EffectComposer pass) and `wawa-vfx` (GPU-instanced particle system for combat effects). A third package, `three-custom-shader-material`, is deferred — basic material tuning (roughness/metalness/emissive) plus Bloom post-processing will likely suffice without custom GLSL. No animation library is needed (`useFrame` + the already-installed `@tweenjs/tween.js` cover all animation needs). GSAP and react-spring are explicitly excluded — they fight React's declarative model and are wrong for game-tick-driven animation.

**Core technologies:**
- `@react-three/postprocessing` ^3.0.4: Bloom, N8AO, Vignette, SMAA pipeline — pmndrs ecosystem, guaranteed R3F 9.x compatibility
- `wawa-vfx` ^1.0.14: GPU-instanced particles for combat effects — R3F-native, handles 200–500 simultaneous particles within draw call budget
- `drei 10.7` (existing): SoftShadows (PCSS), ContactShadows, Billboard, Sparkles, Float — exhaust these before adding dependencies
- `@tweenjs/tween.js` (already installed as drei transitive dep): one-shot tweens for construction animations, death fades
- Rust/Bevy ECS (existing): VP removal is a system deletion + backward-compat serde preservation

### Expected Features

**Must have (table stakes):**
- Remove VP/control points from server and viewer scoreboard — win condition is building elimination; VP display always shows 0
- Win condition display showing building counts per team — replaces VP scoreboard
- Shadows on all entities with soft PCSS shadows — entities floating without shadows reads as broken
- Distinct unit meshes per type — composed procedural geometry (merged primitives), not imported GLTF; 8 unit types need readable silhouettes
- Distinct building meshes per type — same approach; TownHall must not look like Barracks
- Unit death and building destruction visual feedback — death is flash+fade; building destruction is collapse animation + particle burst; building elimination is now the win condition
- Combat attack visualization — at minimum, brief colored lines between attacker and target; optionally projectile particles
- Auto-export JSON replay alongside binary `.mbreplay` after every match
- Fix unit type mapping bug in `export.rs` — currently maps `0 => "tank"` (v1.0 names); must be `0 => "Worker"` etc. (v2.0+ names)

**Should have (competitive):**
- Post-processing pipeline: Bloom (selective via `luminanceThreshold=1.0`), ToneMapping (ACES Filmic), Vignette, SMAA
- Army composition sidebar — unit counts by type per team; the top feature AI developers want ("what did my bot build?")
- Kill feed / event log overlay — scrolling log of UnitDied, BuildingDestroyed events in corner
- Camera keyboard shortcuts — Home/End for team bases, Space for last combat
- Minimap — 2D HTML Canvas overlay showing unit dots and building squares
- Team-colored base rings on units — selection circles at unit feet (SC2 standard)
- Screen shake on building destruction — 0.1–0.3 unit displacement for 200ms; cheap, high impact

**Defer to post-v4.0:**
- Particle effects for special abilities (Stim Pack, Siege Mode, Disruption Nova) — requires event pipeline plumbing not yet in place
- Post-match statistics screen — requires event data aggregation across full match
- Fog of war visualization — computationally expensive, requires client-side vision calculation
- Resource/economy overlay — requires replay export changes for per-team minerals/gas/supply
- Camera auto-follow combat director mode
- Smooth unit rotation/facing
- Match timeline with event markers (requires solid event pipeline first)

### Architecture Approach

The viewer architecture is well-structured and does not require hierarchical restructuring. The visual overhaul adds two new layers (a `materials/` library and an `EffectComposer` post-processing pass) without touching the existing component hierarchy. The Rust server removal is localized: delete `systems/objectives.rs`, fix the system ordering chain (`channeling_system.after(death_system)` instead of through the removed systems), and emit empty vecs for control_points in all protocol/snapshot/observation paths. Critically, `ControlPointData`, `WinReason::VpThreshold`, and all objective event enum variants must be preserved in struct definitions for backward-compatible postcard deserialization of old replays — they just stop being populated.

**Major components and their v4.0 changes:**
1. `systems/objectives.rs` (Rust) — DELETE; fix system ordering chain in `tick.rs`
2. `cli/export.rs` (Rust) — Add `export_replay_to_json_file()`, fix unit type mapping, extract `build_export()` shared function, hook into orchestrator after replay save
3. `materials/` (TypeScript, NEW) — Centralized shared material definitions; eliminates duplicate GPU material uploads; enables consistent visual language across components
4. `SceneLighting.tsx` (TypeScript, NEW) — Three-point lighting extracted from Viewer.tsx; warm key + cool fill + rim for depth
5. `EffectComposer` in `Viewer.tsx` — Bloom + ToneMapping + N8AO + SMAA post-processing; remove `flat` prop from Canvas
6. `Buildings.tsx` + `MineralPatches.tsx` — Convert from individual meshes to InstancedMesh pattern (same as Units.tsx); reduces draw calls from ~70 to ~25
7. `Scoreboard.tsx` — Remove VP display, replace with building counts per team
8. `ControlPoints.tsx` — DELETE from viewer; remove from Battlefield.tsx

### Critical Pitfalls

1. **Postcard struct field deletion corrupts old replays** — Postcard is positional; removing `control_points` from `WorldStateData` shifts all subsequent field offsets in old replay byte streams, corrupting or crashing on all v1.0–v3.0 replays. Prevention: version-gate deserialization (bump `CURRENT_FORMAT_VERSION` to 2, keep `WorldStateDataV1` in `legacy.rs`), create golden replay fixture files in `tests/fixtures/replays/`, add CI test `cargo test replay_backward_compat`. Must be done before any struct field deletion.

2. **Enum variant removal shifts serialization IDs** — Removing `WinReason::VpThreshold` (variant 0) would make old replays decode `Elimination` (3) as `Surrender` (4). Same issue with `GameEvent::ObjectiveCaptured` etc. Prevention: never remove variants from serialized enums; add `#[deprecated]` annotations instead.

3. **`useState` inside `useFrame` causes 60fps React re-renders** — `HealthBars.tsx` calls `setInterpolatedUnits()` inside `useFrame`, triggering full React reconciliation 60 times/second. With 100+ entities and new visual overlays, this kills frame rate. Prevention: use `useRef` + direct DOM mutation for per-frame data; fix before adding any new HUD components.

4. **Particle overdraw tanks frame rate in heavy combat** — Transparent particles without depth sorting or budget limits can drop to 20fps during 20+ simultaneous engagements. Prevention: hard cap of 500 active particles, additive blending (order-independent), GPU-instanced particles (wawa-vfx), distance-based LOD.

5. **Broken interpolation pipeline during component restructuring** — The `InterpolationBuffer` singleton is consumed by multiple components; restructuring without tracking all consumers causes entities to snap between ticks. Prevention: extract `useInterpolatedPosition()` hook first, ensure all entity-related visuals (health bars, status effects, rings) use the same interpolation source.

## Implications for Roadmap

Based on the combined research, the dependency order is clear. Server changes are prerequisite-free and unblock viewer cleanup. Visual layers must be built bottom-up (materials before post-processing, post-processing before particles). HUD overlays are independent of 3D scene work. Phases continue from Phase 26 (last v3.0 phase), starting at Phase 27.

### Phase 27: VP/Control Point Server Removal
**Rationale:** Independent server change with no viewer prerequisites. VP is already vestigial (`VpThreshold` never triggers). Doing this first shrinks the blast radius for all subsequent work and eliminates code executing every tick for no purpose. Most critical phase for backward compatibility risk.
**Delivers:** Server no longer spawns control points, runs capture/VP systems, or emits objective events. Protocol sends `control_points: []` and `vp: [0, 0]`. Existing replays still load (backward compat preserved). System schedule drops from 24 to 22 systems.
**Addresses:** Win condition cleanup; legacy system removal
**Avoids:** Pitfalls 1 and 2 — must create `WorldStateDataV1` legacy struct, golden replay fixtures, and CI backward-compat test BEFORE deleting any struct fields or enum variants

### Phase 28: Auto-Export JSON Replays
**Rationale:** Depends on Phase 27 (exports should reflect empty CP data). Additive change to the match orchestrator with low risk. Fixes the unit type mapping bug in `export.rs` which would otherwise produce wrong unit types in all auto-exported replays.
**Delivers:** Every match automatically produces `.json` alongside `.mbreplay`. Unit types in export JSON match v2.0+ names (Worker, Marine, Marauder, Tank, Firebat, Scout, Disruptor, Sniper). Export refactored to `build_export()` shared logic + file-output variant. Compact JSON output. Retention policy configured.
**Uses:** `export_replay_to_json_file()` hooked into `MatchOrchestrator::run()` after `recorder.finish()`
**Avoids:** Pitfall 8 (disk exhaustion) — compact JSON, retention policy from day 1; Pitfall 10 (wrong unit types in exports)

### Phase 29: Viewer Dead Code Removal + Win Condition HUD
**Rationale:** Depends on Phase 27 (server sends empty CP data). Clean the viewer surface before adding new visual work — removing `ControlPoints.tsx` reduces confusion about what still exists. Scoreboard replacement is prerequisite for viewer narrative coherence.
**Delivers:** `ControlPoints.tsx` deleted, `Battlefield.tsx` import cleaned up, `Scoreboard.tsx` replaced with building-count display per team. `gameStore.ts` CP state kept (protocol backward compat) but marked deprecated. All VP references removed from UI.
**Addresses:** Win condition display (must-have feature); viewer cleanup
**Avoids:** Pitfall 7 — use the 11-item removal checklist from PITFALLS.md; keep `ControlPointSnapshot` type and `controlPoints` store field for replay backward compat

### Phase 30: Material Library + Lighting Overhaul
**Rationale:** Foundation for all subsequent visual work. Creating the `materials/` library first means Phase 31's Bloom can immediately target emissive values. Pure refactor with no behavior change and low risk. Three-point lighting dramatically changes scene feel with zero new dependencies.
**Delivers:** `viewer/src/materials/` with shared material instances (teamColors, unitMaterials, buildingMaterials, terrainMaterial, resourceMaterials). `SceneLighting.tsx` with warm directional key + cool fill + rim lights. Ambient reduced 0.6→0.3. Hemisphere light added. `canvas flat` prop removed.
**Addresses:** Material quality; lighting depth
**Avoids:** Duplicate GPU material uploads; team color definitions scattered across 4+ files

### Phase 31: Post-Processing Pipeline + Shadow Improvements
**Rationale:** Depends on Phase 30 (materials must exist for emissive tuning). `@react-three/postprocessing` is the single-dependency addition that gives the biggest visual improvement per effort. Shadow improvements use drei features already installed.
**Delivers:** `EffectComposer` with Bloom (`luminanceThreshold=1.0`), ACES Filmic ToneMapping, N8AO (halfRes mode), SMAA, Vignette. `SoftShadows` (PCSS) from drei. `ContactShadows` for units. Shadow map bias tuned. Emissive intensity set >1.0 on mineral/gas/construction materials for selective Bloom.
**Uses:** `@react-three/postprocessing` ^3.0.4 (install: `npm install @react-three/postprocessing`)
**Avoids:** Pitfall 4 (shadow frustum/resolution mismatch — keep 2048x2048, fix frustum bounds); anti-pattern of Bloom without ToneMapping (paired always)

### Phase 32: Distinct Entity Meshes + Instanced Buildings
**Rationale:** Highest visual impact change after post-processing. Unit silhouette is how RTS players identify entities. Depends on Phase 30 (shared materials). Health bar anti-pattern must be fixed in this phase before more overlay components are added.
**Delivers:** 8 distinct unit geometries (merged primitives via `BufferGeometryUtils.mergeGeometries`). 8 distinct building geometries. `Buildings.tsx` converted to InstancedMesh pattern. `MineralPatches.tsx` to single InstancedMesh. Health bar anti-pattern fixed (refs + direct mutation). Team-colored base rings on units. Draw calls reduced ~70→~25.
**Addresses:** Distinct unit/building meshes (must-have); InstancedMesh draw call optimization
**Avoids:** Pitfall 3 — fix useState/useFrame BEFORE adding new overlay components; Pitfall 9 — test InstancedMesh shadows with any custom materials, set `customDepthMaterial`

### Phase 33: Combat Visual Feedback
**Rationale:** Combat is the core game action. Without visual feedback the viewer shows units losing HP invisibly. Depends on Phase 31 (Bloom amplifies VFX emissive) and Phase 32 (entity meshes finalized). This phase transforms the viewer from data display to spectator experience.
**Delivers:** Unit death effect (emissive flash + scale/opacity fade via useFrame). Building destruction effect (collapse Y scale + `wawa-vfx` debris burst). Attack visualization (colored lines between attacker/target minimum; particle projectiles if time). Screen shake on building destruction. `wawa-vfx` integrated.
**Uses:** `wawa-vfx` ^1.0.14 (install: `npm install wawa-vfx`)
**Avoids:** Pitfall 5 (particle overdraw) — 500-particle hard budget, additive blending, GPU-instanced only; Pitfall 6 (interpolation pipeline) — all entity-attached effects use interpolated positions

### Phase 34: HUD Overlays + Spectator Polish
**Rationale:** Information overlays are independent of 3D scene work and can follow combat feedback being stable. Completes the spectator experience — developers can watch a match and understand their AI's strategy.
**Delivers:** Army composition sidebar (unit counts by type per team from existing gameStore). Kill feed/event log overlay (UnitDied, BuildingDestroyed). Camera keyboard shortcuts (Home/End for bases, Space for last combat). Minimap (HTML Canvas overlay with unit dots, building squares). `Float` on resource nodes for ambient animation.
**Addresses:** Army composition sidebar, kill feed, keyboard shortcuts, minimap (differentiator features)
**Avoids:** All anti-features: GLTF import pipeline, audio, unit click-to-select, picture-in-picture second camera

### Phase Ordering Rationale

- Server before viewer: Phase 27 enables Phase 29 and ensures Phase 28 exports reflect the correct world state
- Materials before post-processing: Phase 30 establishes the material vocabulary that Phase 31's Bloom selectively targets via emissive thresholds
- Fix anti-patterns before adding features: Health bar `useState/useFrame` bug fixed in Phase 32, before Phase 33 adds more overlay components that would inherit the broken pattern
- Backward compat before deletion: Golden replay fixtures and version-gating logic created at the start of Phase 27, before any struct field is touched
- VFX last: Particle effects (Phase 33) depend on the scene being visually stable — post-processing tuned in Phase 31, mesh quality finalized in Phase 32

### Research Flags

Phases likely needing deeper research during planning:
- **Phase 32 (InstancedMesh for buildings + health bar refactor):** Building construction animation (scale Y interpolation) with InstancedMesh interacts with Three.js shadow rendering (Pitfall 9). Health bar replacement from HTML `useState` to refs/sprites is a non-trivial refactor — verify approach with a small prototype before committing to the full implementation plan.
- **Phase 33 (wawa-vfx integration):** wawa-vfx is a v1.0 library (published Feb 2026). Integration patterns for `VFXParticles` + `VFXEmitter` need validation against the existing R3F Canvas setup. Run a 500-particle budget benchmark before designing the full combat VFX system.

Phases with standard/well-documented patterns (research-phase not needed):
- **Phase 27 (VP removal):** Removal plan fully specified in ARCHITECTURE.md. Serde backward-compat strategy is clear. Risk is in execution discipline, not research gaps.
- **Phase 28 (auto-export):** Hook point in `orchestrator.rs` is identified. Export refactor pattern is defined. Unit type mapping fix is a one-liner.
- **Phase 29 (viewer cleanup):** 11-item removal checklist fully specified in PITFALLS.md Pitfall 7.
- **Phase 30 (material library):** Standard Three.js material API. Pure extraction refactor.
- **Phase 31 (post-processing):** `@react-three/postprocessing` is pmndrs-maintained, well-documented, widely deployed with R3F 9.x.
- **Phase 34 (HUD overlays):** Army sidebar, kill feed, minimap are standard HTML overlay components reading from existing Zustand store.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Existing stack validated from node_modules. `@react-three/postprocessing` is pmndrs-maintained (same team as R3F/drei). wawa-vfx is v1.0 — MEDIUM for this one library; fallback to custom THREE.Points exists if needed. |
| Features | HIGH | Table stakes derived from SC2 observer mode (industry gold standard). Differentiator features validated against AI developer use case. Anti-features grounded in product scope and codebase constraints. |
| Architecture | HIGH | All file paths, line numbers, and code patterns verified against codebase at commit 5589af7. Serde backward-compat strategy verified against postcard docs. System ordering chain verified against tick.rs. |
| Pitfalls | HIGH | Critical pitfalls (postcard positional format, useState/useFrame anti-pattern) verified against official documentation and confirmed present in existing codebase code patterns. |

**Overall confidence:** HIGH

### Gaps to Address

- **wawa-vfx integration validation:** v1.0 library with limited battle-testing in production RTS viewers. Run a small VFX prototype early in Phase 33 to validate `VFXParticles` + `VFXEmitter` API in the existing Canvas setup before designing the full combat VFX system. Fallback plan (custom `THREE.Points` + `useFrame`) is documented and architecturally equivalent.

- **Building snapshot data availability:** Current `WorldStateData` does not include buildings (snapshot system predates the v2.0 RTS expansion). ARCHITECTURE.md recommends adding buildings to `WorldStateData` with a format version bump (v1→v2). This is required for auto-export to include per-snapshot building counts. If this adds significant scope to Phase 28, scope decision needed: either include the format bump in Phase 28 or defer building-level export data to a later phase.

- **Event pipeline for combat feedback:** Phase 33 needs `UnitDied` and `BuildingDestroyed` events in the replay JSON. Currently `ReplayPlayer.ts` passes `events: []`. Whether LOD1 events are present in the replay binary format needs verification before Phase 33 begins. If not present, Phase 33 must either add event recording to the replay format or infer combat events from HP delta between snapshots.

- **`three-custom-shader-material` necessity:** STACK.md defers this — basic material tuning + Bloom may suffice for rim lighting and construction holograms. Validate after Phase 31 before adding this dependency to Phase 32.

## Sources

### Primary (HIGH confidence)
- Codebase at commit 5589af7 — all file paths and code patterns in Architecture and Pitfalls verified directly
- [React Postprocessing Docs](https://react-postprocessing.docs.pmnd.rs/) — EffectComposer, Bloom, N8AO, SMAA integration patterns
- [R3F Performance Pitfalls](https://r3f.docs.pmnd.rs/advanced/pitfalls) — useState/useFrame anti-pattern (Pitfall 3)
- [Postcard Documentation](https://docs.rs/postcard/latest/postcard/) — non-self-describing format, field ordering constraints (Pitfalls 1, 2)
- [drei Docs](https://drei.docs.pmnd.rs/) — SoftShadows, ContactShadows, Billboard, Float, Html
- [Liquipedia SC2 Replay Features](https://liquipedia.net/starcraft2/Replay_Features) — table stakes feature validation

### Secondary (MEDIUM confidence)
- [wawa-vfx npm](https://www.npmjs.com/package/wawa-vfx) / [GitHub](https://github.com/wass08/wawa-vfx) — GPU-instanced particle system for R3F
- [wawa-vfx announcement blog](https://wawasensei.dev/blog/wawa-vfx-open-source-particle-system-for-react-three-fiber-projects) — API patterns, VFXParticles + VFXEmitter
- [three-custom-shader-material GitHub](https://github.com/FarazzShaikh/THREE-CustomShaderMaterial) — InstancedMesh-compatible custom shader extension
- [N8AO GitHub](https://github.com/N8python/n8ao) — ambient occlusion halfRes mode performance characteristics
- [Building Efficient Three.js Scenes (Codrops 2025)](https://tympanus.net/codrops/2025/02/11/building-efficient-three-js-scenes-optimize-performance-while-maintaining-quality/) — draw call budget guidance
- [R3F Scaling Performance](https://r3f.docs.pmnd.rs/advanced/scaling-performance) — instancing patterns

### Tertiary (LOW confidence)
- [Overdraw Issues in Three.js (Moldstud)](https://moldstud.com/articles/p-essential-tips-and-tricks-for-addressing-overdraw-issues-in-threejs-rendering) — particle overdraw strategies (needs validation with actual wawa-vfx integration)
- [Deterministic Replay Backward Compatibility (GameDev.net)](https://www.gamedev.net/forums/topic/567626-deterministic-physics-replay/) — replay versioning strategies

---
*Research completed: 2026-02-20*
*Phases start at: 27 (continuing from Phase 26, v3.0 milestone)*
*Ready for roadmap: yes*
