# Project Research Summary

**Project:** MoltBots Battleground — v5.0 Game Fidelity Features
**Domain:** RTS game simulation fidelity and 3D viewer presentation
**Researched:** 2026-02-22
**Confidence:** HIGH

## Executive Summary

MoltBots Battleground v5.0 targets a focused set of game fidelity improvements: unit collision/spacing, auto-attack, selection circles, fog of war visualization, death animations, and movement smoothing. The research finding across all four domains is consistent and favorable: every feature builds on well-established patterns for this type of game, zero new dependencies are required, and the existing stack (Bevy ECS 0.18.0 + Three.js 0.171.0 + R3F 9.5.0) is fully capable. The strongest position in this milestone is that "no new dependencies" is not a constraint — it's a deliberate, verified conclusion.

The recommended approach splits work cleanly into two swim lanes: server-side simulation changes (unit collision, auto-attack) and viewer-side presentation changes (selection circles, unit facing, fog overlay, death animations). Most viewer features are independent of each other and of server changes — the exception is fog visualization, which requires a small protocol extension (visibility grid in ObserveMessage) before viewer work can proceed. The architecture research identifies a clear 4-phase build order: server simulation first, protocol extensions second, parallel viewer features third, and polish last.

The most significant risk in this milestone is unit collision. It touches the core movement system and carries three compounding pitfalls: determinism breakage from unordered entity iteration, mismatch between fixed-point continuous positions and integer-tile occupancy grid logic, and stale A* paths that don't account for dynamic unit positions. These are not hypothetical risks — they are confirmed by reading the current codebase. Every other feature in this milestone is medium-to-low risk. The pitfalls research is unambiguous: implement collision with determinism-first discipline, choose the tile-reservation model over continuous collision, and design re-pathing alongside collision rather than as a follow-up.

## Key Findings

### Recommended Stack

The existing stack requires zero additions. All v5.0 features are buildable on installed dependencies:
- Rust/Bevy ECS 0.18.0 provides the ECS framework for new server systems
- `fixed 1.30.0` provides fixed-point arithmetic for deterministic collision math
- Three.js 0.171.0 `InstancedMesh` + `DataTexture` handle all new viewer geometry (circles, fog overlay)
- `three-custom-shader-material 6.4.0` (already on Terrain.tsx) accepts the fog uniform extension
- `wawa-vfx 1.2.10` already handles death particles; the enhancement is viewer-side animation state

Explicitly rejected additions that may be tempting: `rapier`/`avian2d` physics (overkill for nudge separation, fights deterministic fixed-point math), `bevy_spatial` (designed for Bevy App, not headless ECS), any client-side physics library (server is authoritative on positions), tweening libraries like `react-spring` (all animations needed are trivial `useFrame()` math).

**Core technologies:**
- `bevy_ecs 0.18.0`: ECS scheduling, Query/Commands for new collision_separation_system and auto_attack_system
- `fixed 1.30.0`: FixedPos arithmetic for spatial hash and collision separation vectors
- `three 0.171.0` InstancedMesh: selection circles (RingGeometry), dead unit corpses, unit facing rotation
- `three 0.171.0` DataTexture: 96x96 fog visibility texture uploaded each tick
- `three-custom-shader-material 6.4.0`: extend terrain fragment shader with fog uniform
- `wawa-vfx 1.2.10`: existing death particle emitter, extend with scale/type variations

### Expected Features

**Must have (table stakes) — viewer feels broken without these:**
- TS-1: Unit Facing/Rotation — units look like sliding chess pieces without it; pure viewer change
- TS-2: Selection Circles / Base Rings — team ownership illegible in mixed battles; pure viewer change
- TS-3: Fog of War Visualization — perspective toggle exists but shows nothing; requires protocol extension
- TS-4: Death/Destruction Animations — units vanish instantly; existing particle burst needs corpse fade-out

**Should have (competitive differentiators):**
- D-2: Auto-Attack / Threat Response — idle units watching enemies walk past is the most visible gameplay gap; server-only change, contained scope, high gameplay impact on LLM agents
- D-1: Unit Collision / Spacing — prevents unrealistic unit stacking, makes formations meaningful; HIGH complexity, highest risk

**Defer to post-v5.0:**
- D-3: Turret Rotation (Tank-specific) — requires splitting Tank InstancedMesh into body + turret; low priority vs. effort
- D-4: Movement Trails / Dust Effects — easiest addition, lowest visual priority; add any time after MVP
- D-5: Cubic/Hermite Movement Smoothing — linear interpolation is already good; polish item only

**Anti-features confirmed — do not build:**
- Full physics-based steering behaviors (determinism impossible at 10Hz, overkill for nudge separation)
- Client-side fog-of-war reconstruction (viewer doesn't have server's full visibility state)
- Ragdoll death physics (incompatible with InstancedMesh, multi-week effort for wrong art style)
- Complex threat-priority auto-targeting (undermines AI agents; keep auto-attack simple: nearest enemy first)
- Unit walk-cycle skeletal animation (wrong rendering pipeline; the geometric art style is intentional)

### Architecture Approach

The system's two-halves architecture (deterministic Rust/Bevy ECS server + React/R3F viewer consuming snapshots over WebSocket) is well-suited for this milestone. The server-viewer boundary is clean: viewer only renders positions/events the server sends, and the server is the sole authority on game state. New features either add systems to the server's tick schedule or add visual components to the viewer's R3F scene graph — they do not blur this boundary. The one meaningful data flow change is adding `vx`/`vy` (velocity) and `visibility_grid` fields to `ObserveMessage`, which unblocks multiple viewer features simultaneously.

**Major components added/modified:**

Server-side:
1. `collision_separation_system` (new, `src/systems/collision.rs`) — post-movement spatial hash separation pass; runs after movement_system, before combat_system; ~80 lines; uses SpatialGrid resource
2. `auto_attack_system` (new, `src/systems/auto_attack.rs`) — idle unit enemy detection; runs before chase_target_system; re-acquires every 5 ticks; inserts AttackTarget for existing pipeline to handle
3. `CollisionRadius` component (new, `src/components/unit.rs`) — per-unit collision size
4. `VisibilityGrid::to_flat_u8()` (new method) — serializes fog grid for viewer

Protocol (affects both):
5. `UnitSnapshot` extended with `vx: f32, vy: f32` — enables client-side unit facing with server-precise velocity
6. `ObserveMessage` extended with `visibility_grid: Vec<u8>` (9,216 bytes, 96x96) — enables fog terrain overlay

Viewer-side:
7. `SelectionCircles.tsx` (new) — one InstancedMesh per team, RingGeometry, ground-plane at y=0.02 with polygonOffset
8. Fog terrain overlay (extend `Terrain.tsx`) — DataTexture fed from visibility_grid, sampled in existing CSM fragment shader
9. Unit facing (extend `Units.tsx`) — `Math.atan2(vy, vx)` + `Matrix4.compose()` with Quaternion rotation per instance
10. Death fade-out (extend `Units.tsx` / `CombatVFX.tsx`) — client-side `dyingUnits` map with scale-down tween, pre-allocated max InstancedMesh count

**Tick schedule order (server):**
```
fog_system
-> auto_attack_system       [NEW]
-> chase_target_system
-> movement_system
-> collision_separation_system  [NEW]
-> combat_system
-> death_system
-> ...
```

### Critical Pitfalls

1. **Collision breaks determinism via unordered entity iteration** — The movement_system iterates `query.iter_mut()` without sorting (unlike combat_system which sorts by UnitId). The moment collision creates unit-to-unit interactions, iteration order determines outcomes. Prevention: sort all entities by UnitId before collision resolution; add determinism regression test (run same seed twice, assert identical state hashes).

2. **InstancedMesh remounts on count change** — R3F treats `args` changes on InstancedMesh as full remounts (Three.js allocates buffer at construction time). If dead units are removed from the instance array, `units.length` changes, triggering a frame glitch. Prevention: pre-allocate max instance count; scale dead units to 0 instead of removing; use a dying units Map for animations entirely in client state.

3. **Stale A* paths break with collision** — `MovementTarget` stores a pre-computed path as a `Vec<(usize, usize)>`. When collision is added, a unit whose tile becomes occupied by another unit is not discovered by its path follower until arrival. Prevention: implement re-pathing on collision detection (with 5-tick cooldown to prevent O(n^2)); add a "stuck" detector for units with MovementTarget but zero position change over N ticks.

4. **Fixed-point positions vs. integer-tile occupancy grid mismatch** — Units move in continuous I20F12 space but the map is a discrete integer grid. Using integer tile occupancy for collision creates jitter at tile boundaries (unit at 3.9, 5.0 maps to tile (3,5) but is physically at (4,5)). Prevention: commit to tile-reservation model (units reserve next tile during movement); do not mix continuous circle-circle collision with tile-based collision.

5. **Fog visualization missing visibility grid from server** — `ObserveMessage` currently does not include the visibility grid. The viewer has no authoritative data to render fog terrain overlay. Prevention: design and ship the protocol extension (visibility_grid field) before viewer fog work begins; the ARCHITECTURE.md recommendation to send the server's authoritative grid (not client-reconstructed) is correct.

6. **Interpolation buffer breaks with fog-filtered observations** — When a unit disappears from observations (entered fog) and reappears later, the interpolator has a stale `from` position, causing the unit to slide across the map on re-entry. Prevention: add maximum interpolation distance threshold (snap if distance > 5 tiles); implement fog transition state (fade in/out) alongside fog visualization, not as a separate later task.

## Implications for Roadmap

Based on research across all four files, the suggested phase structure is a 4-phase sequential build with parallelization within Phase 3.

### Phase 1: Server Simulation Features
**Rationale:** Collision and auto-attack are the only features that modify the authoritative game simulation. They must be built first because: (a) they change game behavior and affect balance testing, (b) they carry the highest determinism risk and require unit tests before any viewer work begins, (c) the viewer requires no changes for these — the viewer simply receives better positions and more attack events. Doing simulation work first also means the improved game behavior is immediately visible once viewer work begins.

**Delivers:** Deterministic collision separation preventing unit stacking, auto-attack for idle units engaging nearby enemies, `SpatialGrid` resource reused by both systems.

**Features from FEATURES.md:** D-1 (Unit Collision, Tier 1 — soft separation, not full tile reservation), D-2 (Auto-Attack with hold-position behavior, nearest-enemy targeting)

**Avoids pitfalls:** Pitfall 1 (determinism — sort by UnitId before all collision logic), Pitfall 2 (grid mismatch — tile-reservation model), Pitfall 4 (stale paths — re-pathing with cooldown), Pitfall 6 (overkill attacks — HP <= 0 early-out in target selection), Pitfall 10 (aggro range — use separate aggro_range field, not attack_range), Pitfall 12 (chase system blocked — pathfind to in-range tile, not target tile)

**Needs research-phase during planning:** NO — patterns are well-documented, codebase integration points are clear, PITFALLS.md provides concrete code-level guidance. Standard execution.

### Phase 2: Protocol Extensions
**Rationale:** Two viewer features (unit facing, fog visualization) require server data that is not in the current protocol. Shipping these extensions together in one phase means viewer development is fully unblocked when Phase 3 begins. The extensions are small (two floats per unit, one 9KB array per tick) and additive — existing viewers continue to function if they ignore unknown fields.

**Delivers:** `UnitSnapshot` gains `vx`/`vy` fields; `ObserveMessage` gains `visibility_grid: Vec<u8>` (96x96 flat array). Both server and TypeScript types are updated.

**Addresses:** ARCHITECTURE.md data flow, TS-1 (facing needs velocity), TS-3 (fog needs server-authoritative visibility grid)

**Avoids pitfalls:** Pitfall 5 (stale fog data — send authoritative visibility grid, not client reconstruction), Pitfall 9 (interpolation — visibility grid enables proper fog transition design)

**Needs research-phase during planning:** NO — the protocol changes are fully specified in ARCHITECTURE.md with exact field names and types.

### Phase 3: Viewer Visual Features
**Rationale:** All viewer features can now proceed in parallel, unblocked by Phase 2 data. There are no dependencies between viewer features. This phase is parallelizable across four sub-tasks.

**Delivers:**
- 3a: Selection circles (InstancedMesh per team, RingGeometry, polygonOffset z-fighting fix)
- 3b: Unit facing (Quaternion rotation from vx/vy in Units.tsx useFrame)
- 3c: Fog of war terrain overlay (DataTexture from visibility_grid, CSM shader uniform in Terrain.tsx)
- 3d: Death animation enhancement (dyingUnits client-side map, scale-down tween, pre-allocated max InstancedMesh)

**Uses from STACK.md:** Three.js InstancedMesh, RingGeometry, DataTexture, Quaternion, Matrix4; three-custom-shader-material uniform injection; wawa-vfx existing particle emitter

**Implements from ARCHITECTURE.md:** SelectionCircles.tsx (new), FogOverlay extension on Terrain.tsx, Units.tsx rotation enhancement, CombatVFX.tsx death enhancement

**Avoids pitfalls:** Pitfall 3 (InstancedMesh remount — pre-allocate max count), Pitfall 7 (z-fighting — polygonOffset on circle material), Pitfall 8 (despawn timing — client-side only animations), Pitfall 9 (interpolation with fog — max distance threshold + fade transitions), Pitfall 11 (draw calls — one InstancedMesh per team), Pitfall 13 (fog texture quality — LinearFilter)

**Needs research-phase during planning:** Fog shader (3c) may benefit from a targeted research spike on the CSM uniform injection API — MEDIUM confidence on exact implementation, HIGH confidence on approach.

### Phase 4: Polish and Integration
**Rationale:** After all functional features are shipped and tested together, polish items round out the milestone. Movement smoothing (cubic interpolation) is technically independent but depends on velocity data from Phase 2. Building destruction smoke column, movement dust trails (D-4), and replay fog support are all additive improvements with no rework risk.

**Delivers:** Cubic/Hermite movement interpolation in Interpolator.ts; movement dust VFX via wawa-vfx; enhanced building destruction smoke; fog in replay mode (optional)

**Features from FEATURES.md:** D-4 (Movement Trails), D-5 (Movement Smoothing)

**Needs research-phase during planning:** NO — all patterns are well-specified.

### Phase Ordering Rationale

- Server simulation first because determinism failures are the most expensive bugs in this codebase — they break replay verification and competitive integrity. Better to discover them in isolation.
- Protocol extensions second because two viewer features have hard dependencies on server data; shipping extensions as a dedicated step prevents viewer work from being blocked or built on wrong assumptions.
- Viewer features third, parallelized: the viewer features are entirely independent of each other (confirmed by FEATURES.md dependency graph). Only D-3 (Turret Rotation) depends on unit facing, and D-3 is deferred from this milestone.
- Polish last because the polish items (smooth interpolation, dust trails) improve a working system rather than enabling new functionality.

### Research Flags

Phases likely needing deeper research during planning:
- **Phase 3c (Fog Shader):** The three-custom-shader-material uniform injection for an additional `sampler2D` into the terrain's existing CSM shader is HIGH confidence in approach but MEDIUM confidence in exact API. A targeted spike reading the CSM library's uniform injection docs against the actual Terrain.tsx shader code before implementation is recommended.
- **Phase 1 (Collision Tile-Reservation):** The tile-reservation model's interaction with the existing `chase_target_system` re-pathing loop needs a design walkthrough before coding. PITFALLS.md flags Pitfall 12 (chase can't reach surrounded target) — the mitigation (pathfind to in-range tile, not target tile) changes how chase_target_system calls `map.find_path()`.

Phases with standard patterns (skip research-phase):
- **Phase 2 (Protocol Extensions):** Field additions are fully specified. Serde on Rust side, TypeScript type addition on viewer side. Zero uncertainty.
- **Phase 3a (Selection Circles):** Identical pattern to existing Units.tsx InstancedMesh rendering. Well-documented in codebase.
- **Phase 3b (Unit Facing):** Quaternion rotation from velocity vector is 4 lines of Three.js. Fully specified in STACK.md and ARCHITECTURE.md.
- **Phase 3d (Death Animations):** Pattern fully specified — client-side dyingUnits Map + useFrame scale tween. No new concepts.
- **Phase 4 (Polish):** All items are additive to working systems with low risk.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Verified directly against package.json and Cargo.toml. Every tool claim is grounded in installed versions. Zero new dependencies is a positive finding, not a gap. |
| Features | HIGH | Domain is well-understood (RTS game conventions), codebase was thoroughly reviewed to determine what exists vs. what's missing. Feature complexity ratings are grounded in actual code review. |
| Architecture | HIGH | Integration points identified by reading actual system files (movement.rs, combat.rs, chase.rs, Units.tsx, Interpolator.ts, Terrain.tsx). Build order is dependency-driven, not speculative. |
| Pitfalls | HIGH | All critical pitfalls (1, 2, 3, 4, 5, 8) were verified by reading the actual code and confirming the specific lines that create the risk. Not pattern-matching to generic RTS pitfalls — codebase-specific. |

**Overall confidence:** HIGH

### Gaps to Address

- **Fog shader CSM integration:** The exact syntax for injecting a second `sampler2D` uniform into Terrain.tsx's existing CSM fragment shader needs verification against the installed three-custom-shader-material v6.4.0 API during Phase 3 planning. The approach is correct; the exact API call needs confirmation.
- **Dead unit observation window:** The research notes that dead entities are included in observations with `alive: false`, but does not confirm how many ticks they remain before being fully removed from the ECS. The death animation approach (client-side timer, ~0.8 seconds = ~8 ticks) needs verification that dead units persist in observations long enough to trigger the client-side animation cleanly. Verify in `death_system` and `observation.rs` during Phase 3 planning.
- **Auto-attack balance on AI agents:** Auto-attack changes the gameplay contract for all LLM agents — agents currently micro every attack command. The impact on agent strategy should be noted in the commit/changelog so agent developers can update their prompts. Not a technical gap, but a communication gap.
- **Replay fog support:** Phase 4 lists fog in replays as optional. The replay format (postcard + zstd snapshots) would need visibility grid embedded per-tick per-team, which doubles the per-tick data. This is a design decision to scope explicitly during Phase 4 planning.

## Sources

### Primary (HIGH confidence — direct codebase inspection)
- `/viewer/package.json` — all viewer dependency versions verified
- `/Cargo.toml` — all server dependency versions verified
- `/viewer/src/components/Units.tsx` — InstancedMesh pattern, args usage, alive-state handling
- `/viewer/src/systems/Interpolator.ts` — interpolation buffer logic, fog-handling gaps
- `/viewer/src/components/Terrain.tsx` — CSM shader usage, uniform structure
- `/viewer/src/components/CombatVFX.tsx` — wawa-vfx death particle pattern
- `/viewer/src/store/gameStore.ts` — death detection diff logic (lines 126-138)
- `/src/systems/movement.rs` — movement system (no entity sort — Pitfall 1)
- `/src/systems/combat.rs` — combat system (has entity sort — Pitfall 1 contrast)
- `/src/systems/chase.rs` — chase_target_system re-pathing pattern
- `/src/systems/fog.rs` — fog system, VisibilityGrid structure
- `/src/server/protocol.rs` — UnitSnapshot wire format (confirmed: no vx/vy, no visibility_grid)
- `/src/server/observation.rs` — build_observation() fog filtering behavior

### Secondary (MEDIUM-HIGH confidence — domain standards + web sources)
- Three.js InstancedMesh setMatrixAt pattern (GitHub mrdoob/three.js #18230)
- Civ VI fog of war case study (lexdev.net) — visibility mask texture in tile shader
- three-custom-shader-material GitHub (FarazzShaikh/THREE-CustomShaderMaterial) — uniform injection
- wawa-vfx npm (v1.2.10) — confirmed VFXParticles, StretchBillboard, emit API
- RTS unit collision: spatial hashing (gamedev.net) — SpatialGrid O(n) pattern
- HowToRTS: Avoidance Behaviours (howtorts.github.io) — separation pass vs. pathfinding collision
- Fog of War in Three.js (medium.com/@travnick) — DataTexture approach
- RTS auto-attack aggro range patterns (gamedev.net)
- InstancedMesh remount issue in R3F (github.com/pmndrs/react-three-fiber #571)
- Deterministic RTS collision (moddb.com HORU) — fixed-point determinism in lockstep

### Tertiary (MEDIUM confidence — general patterns)
- Group Pathfinding in RTS Style Games (gamedeveloper.com) — re-pathing strategies
- Implementing Fog of War for RTS (blog.gemserk.com) — three-tier fog model
- Fog of War Research (petermcp.github.io) — explored/visible/dark state machine

---
*Research completed: 2026-02-22*
*Ready for roadmap: yes*
