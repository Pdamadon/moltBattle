# Feature Landscape: RTS Viewer Visual Overhaul & Spectator Experience

**Domain:** 3D WebGL replay viewer for AI-vs-AI RTS game
**Researched:** 2026-02-20
**Context:** v4.0 visual polish, legacy mechanic removal, and replay workflow improvement
**Audience:** Developers watching their AI agents compete in replay playback

---

## Table Stakes

Features users expect from a polished RTS replay viewer. Missing these = the viewer feels like a debug tool, not a spectator experience.

| Feature | Why Expected | Complexity | Dependencies | Notes |
|---------|--------------|------------|--------------|-------|
| **Shadows on all entities** | Without shadows, units and buildings look like they float. Shadows ground entities in the scene and provide spatial reference. | Low | Canvas already has `shadows` enabled, directional light has `castShadow`. Units already have `castShadow/receiveShadow`. Need to verify buildings and terrain fully participate. | Viewer.tsx already configures shadow map (2048x2048). May need shadow bias tuning to avoid peter-panning on flat terrain. |
| **Distinct unit meshes per type** | Currently all units are boxes/spheres of different sizes. Viewers cannot tell Marines from Marauders at a glance. Unit silhouette is the #1 way RTS players identify units. | Medium | Units.tsx `UNIT_GEOMETRIES` -- replace primitive geometries with recognizable shapes (not full 3D models, but distinct multi-geometry compositions). | 8 unit types need distinct shapes. Workers (small, round), Marines (upright rectangle + "gun" bar), Tanks (long hull + turret), Scouts (sleek wedge), etc. Low-poly composed geometry, not imported GLTF. |
| **Distinct building meshes per type** | All buildings are currently boxes/cylinders. TownHall looks like Barracks. Need visual distinction per building type. | Medium | Buildings.tsx `BUILDING_CONFIGS` -- replace single-primitive geometries with multi-geometry compositions. | 8 building types. TownHall (large, prominent), Barracks (wide), Turret (cone already exists, add barrel), Refinery (cylinder already exists, add pipes). Keep procedural geometry, no external model loading. |
| **Unit death/destruction visual feedback** | Currently dead units just turn gray. No explosion, no fade, no corpse. Unit death is a critical game event -- the viewer must communicate it. | Medium | Need to consume `UnitDied` events from observation `events[]` array. Currently events are passed as `[]` in replay (ReplayPlayer.ts line 191). Server emits LOD1 `UnitDied` events. | Options: (1) fade-out + brief flash, (2) simple particle burst, (3) model shrink + fade. Recommend option 1 (flash + fade) for low complexity with high impact. |
| **Building destruction visual feedback** | Buildings disappearing silently is confusing. Building destruction is a major strategic event (win condition in v4.0). | Medium | `BuildingDestroyed` events (LOD1). Same events pipeline as unit death. Building elimination is now the win condition -- viewers MUST see this clearly. | Recommend: building model collapse animation (scale Y to 0 over 0.5s) + brief fire particle effect + sound cue placeholder (CSS flash or screen shake). |
| **Combat attack lines or projectile indicators** | Viewers cannot tell who is attacking whom. Combat is the core action but currently invisible -- units just lose HP. | Medium | `ProjectileFired` and `DamageDealt` are LOD0 events. For replay, events may not be in the JSON export yet. Could also infer from unit position proximity + HP changes between ticks. | Simplest: draw brief colored lines between attacker and target positions on damage ticks. More advanced: small particle projectile. Start with lines. |
| **Minimap** | Standard RTS spectator feature. SC2, AoE, every RTS has a minimap. On a 96x96 map, the camera only sees a portion. Viewers need spatial awareness. | Medium | Need second orthographic camera rendering to a corner overlay. Drei `View` component supports multiple viewports. Unit positions already available in gameStore. | Render as HTML Canvas overlay (simpler) or R3F secondary viewport. Show: terrain colors, unit dots (team-colored), building squares, camera frustum indicator. |
| **Camera keyboard shortcuts** | Currently camera is mouse-only (OrbitControls). RTS viewers expect: spacebar = follow action, home keys = jump to bases, WASD = pan. | Low | OrbitControls already exists. Add keyboard event listeners for camera target manipulation. | Minimum: Home = team 0 base, End = team 1 base, Space = jump to last combat event, F = toggle follow largest army group. |
| **Win condition display (building counts)** | VP scoreboard being removed. Need replacement showing building counts per team and/or elimination progress. | Low | Scoreboard.tsx currently shows VP. Replace with building count per team from `gameStore.buildings`. | Show: "Team A: 5 buildings | Team B: 3 buildings" with icons per building type. Highlight when buildings are destroyed. |
| **Terrain texture/visual improvement** | Current terrain is flat vertex-colored planes (dark gray/medium gray). Feels like a debug grid, not a battlefield. | Medium | Terrain.tsx uses PlaneGeometry with vertex colors. Upgrade to: gradient between colors, subtle noise variation, better cliff rendering, distinct ramp visualization. | Options: (1) better vertex color palette with variation, (2) simple procedural texture (noise), (3) imported texture atlas. Recommend option 1 for simplicity. |
| **Team-colored accents on units/buildings** | Units are solid team color (blue/red). Buildings are solid team color. No accent, no highlighting, no differentiation within a team's units. | Low | Currently `TEAM_COLORS` applied as flat meshStandardMaterial color. Add secondary geometry (base ring, flag, or outline) to make team ownership clearer at a distance. | Selection circles (colored rings at unit feet) are the SC2 standard. Can be done with a flat ring mesh per unit instance. |
| **Smooth replay scrubbing** | Current scrubber jumps between periodic snapshots (every 100 ticks). Feels janky when scrubbing. | Low | ReplayPlayer.ts `seekToTick` finds nearest snapshot. Interpolator already handles in-between frames for forward playback. Issue is that seeking jumps to discrete snapshots. | May not be fully solvable without per-tick snapshots in replay JSON. But can add eased transition (short interpolation on seek) to reduce visual pop. |

---

## Differentiators

Features that would make MoltBots' viewer stand out from typical AI competition viewers. Not expected, but add significant spectator value.

| Feature | Value Proposition | Complexity | Dependencies | Notes |
|---------|-------------------|------------|--------------|-------|
| **Army composition sidebar** | Show real-time breakdown of each team's army: unit counts by type, total supply, army resource value. SC2 observer's "Active Forces" tab equivalent. Lets developers see their AI's strategy unfolding. | Medium | Data already in gameStore -- count units by type per team from `units` record. Display as HTML overlay. | Format: Two columns (Team A / Team B), rows per unit type with count and icon. Show supply: "45/100". This is the #1 feature AI developers want -- "what did my bot build?" |
| **Resource/economy overlay** | Show minerals, gas, supply for both teams. In replay mode, the data exists in observations but is currently hardcoded to 0 in ReplayPlayer.ts. | Medium | Replay JSON export needs to include per-team resource data. Currently `ExportSnapshot` does not include minerals/gas/supply. Server observation has this data but export strips it (spectator perspective limitation). | Requires: (1) update replay export to include per-team economy data, (2) add HUD panel. High value for AI developers analyzing economic play. |
| **Production tab overlay** | Show what each team is currently producing. SC2 observer's "Production" tab. Developers want to see "my bot queued 3 Marines at tick 450". | Low | `productionQueues` already in gameStore. ProductionIndicators.tsx renders in-world indicators. Add HTML overlay panel that lists all production per team. | Already have the data and in-world indicators. Just need a clean 2D panel. |
| **Particle effects for abilities** | Stim Pack activation (red flash), Siege Mode deploy (dust cloud), Cloak (shimmer), Disruption Nova (AoE blast). Visual feedback for special abilities. | High | Need to track ability events. `AbilityActivated`, `SiegeModeToggled` are LOD0 events. Need events in replay JSON and viewer event consumption pipeline. | Start with the most visible: Siege Mode (dust cloud on deploy) and Disruption Nova (expanding ring). Stim = red tint on unit. Cloak = transparency. |
| **Match timeline with event markers** | Enhanced scrubber showing key events (first attack, building destroyed, major battles) as markers on the timeline. Click to jump. | Medium | Need event data in replay. Currently `events: []` in replay playback. Would parse events from replay JSON and render markers on the scrubber bar. | SC2 replay scrubber shows army value graph. Simpler version: colored dots on the timeline (red = unit death cluster, yellow = building destroyed). |
| **Camera auto-follow combat** | Automatic camera that tracks to where combat is happening. When units engage, camera smoothly pans to the action. "Director mode" for lazy spectating. | Medium | Detect combat: units with decreasing HP, or combat events. Move camera target to centroid of active combat. | Useful for AI competitions where you want to watch without manual camera control. Toggle on/off. Smooth LERP camera movement to avoid jarring cuts. |
| **Post-match statistics screen** | End-of-match summary: units produced, units lost, buildings destroyed, resources gathered, army value over time. | High | Need comprehensive event log data. Current replay export has frames (per-tick actions) but not aggregated stats. Would need to compute stats from event stream or add stats to replay metadata. | SC2 shows army graph, income graph, spending chart at end of replay. Even a simple table of totals would be valuable for AI developers analyzing performance. |
| **Fog of war visualization** | Visual darkening/graying of areas not visible to a selected team. Currently FogOfWar toggle exists but only filters data for live mode, not replay. | High | Replay always shows full view. Per-team fog would require either: (1) per-team replay exports, or (2) client-side vision calculation from unit positions + vision radii. | Option 2 is feasible since unit positions and vision radii are known. Render as semi-transparent dark overlay on terrain. Marked as differentiator because it requires significant new rendering code. |
| **Smooth unit rotation/facing** | Units currently face no particular direction (static meshes). Adding facing direction based on movement or attack target makes units feel alive. | Medium | Track previous position, compute facing angle, apply rotation to instanced mesh matrices. | `tempMatrix` in Units.tsx already sets position. Add rotation based on delta between current and previous position. For attacking units, face the target. |
| **Screen shake on large events** | Brief camera shake when buildings explode or large battles occur. Adds weight to important moments. | Low | Apply small random offset to camera target for a few frames. Trigger on BuildingDestroyed events or when many units die in short timespan. | Very cheap to implement, high impact on "feel". Keep subtle -- 0.1-0.3 unit displacement for 200ms. |
| **Kill feed / event log overlay** | Scrolling text log of key events: "Team A Marine killed by Team B Firebat", "Team A Barracks destroyed". SC2 has this in observer mode. | Low | Consume LOD1 events: `UnitDied`, `BuildingDestroyed`, `BuildingComplete`, `UpgradeComplete`. Display as scrolling text in corner of screen. | Low complexity, high information density. Developers love seeing exactly what happened. 5-8 recent events, auto-scroll, color-coded by team. |
| **Upgrade indicators on HUD** | Show which upgrades each team has researched. Weapons 1/2/3, Armor 1/2/3, tech unlocks. | Low | `upgrades` array in gameStore (currently `[]` in replay). Need upgrades in replay data. Display as icons/badges on team panel. | SC2 observer shows upgrade icons per player. Simple icon grid. |

---

## Anti-Features

Features to explicitly NOT build. Common mistakes when building game viewers, or features that don't serve this product's audience.

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| **Map editor / terrain editor** | The map is server-defined (96x96 with fixed terrain from setup.rs). A map editor adds massive complexity for zero value -- the viewer is read-only. | Terrain is rendered from hardcoded positions matching the server. If maps change, update Terrain.tsx. |
| **Live streaming / broadcast mode** | The product is local-only, developer-facing. Building OBS integration, stream overlays, or multi-viewer sync is premature. | Focus on single-user replay viewing. If broadcasting is needed later, use screen capture. |
| **3D model importing / GLTF loading** | External 3D models add asset pipeline complexity (modeling, texturing, format conversion, loading). The viewer's aesthetic is procedural geometry -- keep it. | Use composed Three.js primitives (boxes, cylinders, spheres, cones). Distinct silhouettes from geometry composition, not imported meshes. |
| **Sound effects / music** | Audio adds significant complexity (asset creation, loading, mixing, user preferences, browser autoplay policies). The viewer is primarily a visual analysis tool. | Skip audio entirely for v4.0. If desired later, add as a separate enhancement. Screen shake and visual effects communicate impact without sound. |
| **Unit selection / click-to-inspect** | This is a replay viewer, not an interactive game client. Click-to-select implies interactivity that doesn't exist. Raycasting against instanced meshes is also complex. | Use hover tooltips or a persistent info panel showing data for the unit under cursor. Or skip entirely -- the army composition sidebar provides unit-level data. |
| **Real-time performance profiler overlay** | FPS counters, draw call stats, memory usage. Developer tools, not spectator features. | Use browser DevTools or Three.js built-in stats (already available via drei Stats component if needed for debugging, but don't ship it in the UI). |
| **Chat / commentary system** | No multiplayer spectator mode exists. Chat implies real-time multi-user viewing. | Skip entirely. This is a single-user replay tool. |
| **Slow-motion below 0.5x** | Current speeds are [0.5, 1, 2, 4]. Going below 0.5x (e.g., 0.25x, 0.1x) creates the illusion of frame-by-frame analysis but the replay data is snapshot-based (one snapshot per ~100 ticks), so sub-0.5x just freezes between snapshots. | Keep 0.5x as minimum. If frame-by-frame is needed, implement tick-stepping (advance one snapshot at a time via arrow keys) instead of slower speed. |
| **Picture-in-picture second camera** | Multiple 3D viewports split GPU resources and complicate the UI. The minimap (2D orthographic) serves the spatial awareness need. | Use a 2D minimap overlay instead of a second 3D viewport. |
| **Fog of war per-team replay export** | Generating separate replay files per team doubles storage and export complexity. | Calculate fog client-side from unit positions + vision radii if fog visualization is desired. |

---

## Feature Dependencies

```
REMOVAL (must happen first):
  Remove ControlPoints.tsx (component + store data)
  Remove ResourceNodes.tsx (component + store data)
  Remove VP display from Scoreboard.tsx
  Remove VP from ReplayControls.tsx match info
  └── Enables: Clean slate for new win condition display

DATA PIPELINE (enables visual features):
  Update replay export (export.rs) to include:
  ├── Per-team buildings in snapshots
  ├── Per-team resources (minerals, gas, supply)
  ├── Per-team upgrades
  ├── LOD1 events (UnitDied, BuildingDestroyed, etc.)
  └── Production queues
  └── Enables: Economy overlay, army sidebar, event log, death effects

VISUAL FOUNDATION (ground-up improvements):
  Terrain visual upgrade
  ├── Better vertex colors / texture
  ├── Cliff rendering improvements
  └── Ramp visualization
  └── Enables: Everything else looks better on improved terrain

  Distinct unit meshes (per type)
  ├── Depends on: nothing (replace UNIT_GEOMETRIES)
  └── Enables: Unit identification, rotation/facing

  Distinct building meshes (per type)
  ├── Depends on: nothing (replace BUILDING_CONFIGS)
  └── Enables: Building identification

  Shadow tuning
  ├── Depends on: terrain + mesh upgrades
  └── Enables: Final visual polish

COMBAT FEEDBACK (requires events pipeline):
  Unit death effects
  ├── Depends on: events in replay data
  └── Enables: Kill feed, timeline markers

  Attack visualization (lines/projectiles)
  ├── Depends on: events in replay data OR proximity inference
  └── Enables: Combat readability

  Building destruction effects
  ├── Depends on: events in replay data
  └── Enables: Win condition clarity

HUD & OVERLAY (independent of 3D scene):
  Win condition display (building counts)
  ├── Depends on: buildings in gameStore (already exists)
  └── Replaces: VP scoreboard

  Army composition sidebar
  ├── Depends on: units in gameStore (already exists)
  └── New component

  Minimap
  ├── Depends on: units + buildings in gameStore
  └── New component (HTML Canvas or R3F View)

  Kill feed / event log
  ├── Depends on: events in replay data
  └── New component

  Camera keyboard shortcuts
  ├── Depends on: nothing
  └── Enhance existing OrbitControls
```

---

## MVP Recommendation

For the v4.0 visual overhaul, prioritize in this order:

### Tier 1: Removal + Data Foundation (do first)
1. **Remove VP/ControlPoints/ResourceNodes** -- clean slate
2. **Update replay JSON export** -- include buildings, events, per-team resources
3. **Win condition display** -- building counts replacing VP

**Why first:** Removing legacy mechanics and fixing the data pipeline unblocks everything else. Without events in replay data, combat feedback features cannot work.

### Tier 2: Core Visual Polish (do second)
4. **Distinct unit meshes** -- unit identification is fundamental
5. **Distinct building meshes** -- building identification is fundamental
6. **Terrain visual upgrade** -- the ground plane is 90% of screen area
7. **Shadow tuning** -- makes everything look grounded
8. **Team-colored base rings** -- unit ownership clarity

**Why second:** These are the highest-impact visual changes. After this tier, the viewer looks like a finished product rather than a prototype.

### Tier 3: Combat Readability (do third)
9. **Unit death effects** -- flash + fade on death
10. **Building destruction effects** -- collapse animation
11. **Attack visualization** -- lines between combatants
12. **Screen shake on destruction** -- weight and impact

**Why third:** Combat is the core action. Making it visible transforms the viewer from "watch HP bars change" to "watch a battle".

### Tier 4: Information Overlays (do fourth)
13. **Army composition sidebar** -- what did my AI build?
14. **Kill feed / event log** -- what just happened?
15. **Camera keyboard shortcuts** -- navigation quality of life
16. **Minimap** -- spatial awareness

**Why fourth:** These are spectator quality-of-life features. They make the viewer informative, not just pretty.

### Defer to post-v4.0:
- **Particle effects for abilities** -- High complexity, diminishing returns
- **Post-match statistics screen** -- Requires significant data aggregation work
- **Fog of war visualization** -- Useful but computationally expensive
- **Resource/economy overlay** -- Requires replay export changes that may be scoped out
- **Camera auto-follow combat** -- Nice-to-have, not critical
- **Smooth unit rotation/facing** -- Polish, not readability
- **Match timeline with event markers** -- Requires solid event pipeline first
- **Upgrade indicators** -- Low priority if army sidebar covers it

### v4.0 Success Criteria:
- Viewer looks polished (not like a debug tool)
- Units and buildings are visually distinguishable by type
- Combat is visible (you can see who is fighting whom)
- Building destruction is dramatic (it's the win condition)
- VP/control points are fully removed
- Replays load seamlessly from JSON
- Developer can understand their AI's strategy by watching the replay

---

## Current State Audit

What exists today and its quality:

| Component | Current State | v4.0 Target |
|-----------|---------------|-------------|
| Units.tsx | Box/sphere primitives, instanced rendering, interpolation works | Distinct per-type meshes, death effects, team rings |
| Buildings.tsx | Box/cylinder/cone primitives, construction animation (scale+glow) | Distinct per-type meshes, destruction effects |
| Terrain.tsx | PlaneGeometry with vertex colors (3 colors: low, high, obstacle) | Richer palette, subtle variation, better cliff visualization |
| HealthBars.tsx | HTML overlay per entity, color-coded by HP% | Keep as-is (functional) |
| Scoreboard.tsx | VP display (legacy) | Replace with building counts |
| HUD.tsx | Scoreboard + fog toggle wrapper | Add army sidebar, kill feed |
| ReplayControls.tsx | Play/pause, speed, scrub, match info with VP | Remove VP references, add event markers (stretch) |
| ControlPoints.tsx | Rendered cylinders + rings | DELETE entirely |
| ResourceNodes.tsx | Rendered cones + rings | DELETE entirely |
| ProductionIndicators.tsx | HTML overlay with progress bar | Keep as-is (functional) |
| MineralPatches.tsx | Static mineral cones + gas cylinders | Keep as-is (good visual quality) |
| Viewer.tsx | Canvas with lighting, grid, orbit controls | Add keyboard controls, shadow tuning |
| Battlefield.tsx | Groups all 3D components | Remove ControlPoints, ResourceNodes |
| ReplayPlayer.ts | Loads JSON, feeds snapshots, events=[] | Feed events to viewer, include in replays |
| Interpolator.ts | Smooth position interpolation | Keep as-is (works well) |
| gameStore.ts | Full game state with units/buildings/etc | Remove VP/controlPoints, add event handling |

---

## Confidence Assessment

| Area | Confidence | Reason |
|------|------------|--------|
| Table stakes features | HIGH | Based on SC2 observer mode (industry gold standard), cross-validated with AoE, LoL, CS2 spectator features. Every competitive game has these. |
| Differentiators | MEDIUM | Based on SC2 observer tabs + inference about AI developer needs. No direct comparable product (AI RTS viewer) to validate against. |
| Anti-features | HIGH | Based on understanding of product scope (local-only, developer audience, replay-focused) and codebase constraints (no model pipeline, no audio system). |
| Complexity estimates | MEDIUM | Based on codebase analysis (existing Three.js/R3F patterns, existing component structure). Actual complexity depends on edge cases in instanced rendering and event pipeline changes. |
| MVP ordering | HIGH | Based on dependency analysis (removals unblock, data pipeline enables, visual first then informational). |

---

## Sources

### Primary (HIGH confidence)
- [Replay Features - Liquipedia SC2](https://liquipedia.net/starcraft2/Replay_Features) -- SC2 replay/observer feature list (production tab, army value, upgrades, units lost)
- [StarCraft 2 Viewer Guide - Esportsvikings](https://www.esportsvikings.com/starcraft2/guides/sc2-viewer-guide) -- Observer UI tabs and hotkeys
- [Custom Observer & Replay UI - TeamLiquid](https://tl.net/forum/starcraft-2/407771-custom-observer-and-replay-ui) -- Community observer mod features
- [League of Legends Spectator Mode - Wiki](https://wiki.leagueoflegends.com/en-us/Spectator_Mode) -- Minimap, camera controls, team switching
- [CS2 Replay Controls - Swap.gg](https://swap.gg/blog/cs2-replay-controls) -- Keyboard shortcuts, speed controls, free camera

### Secondary (MEDIUM confidence)
- [How to Create a Minimap in Three.js with R3F - Wawa Sensei](https://wawasensei.dev/tuto/how-to-build-a-minimap-with-threejs) -- Drei View component for multiple viewports
- [Particles with React Three Fiber - Maxime Heckel](https://blog.maximeheckel.com/posts/the-magical-world-of-particles-with-react-three-fiber-and-shaders/) -- Particle system implementation in R3F
- [Shadows in React Three Fiber - sbcode.net](https://sbcode.net/react-three-fiber/shadows/) -- Shadow implementation patterns
- [UI Strategy Game Design - Game Developer](https://www.gamedeveloper.com/design/ui-strategy-game-design-dos-and-don-ts) -- RTS UI layout best practices

### Codebase analysis (HIGH confidence)
- Direct analysis of all viewer/src/components/*.tsx, viewer/src/store/*.ts, viewer/src/systems/*.ts
- Direct analysis of src/types/event.rs (event system with LOD levels)
- Direct analysis of src/cli/export.rs (replay JSON export format)
- Direct analysis of src/server/observation.rs (observation data available to viewer)
