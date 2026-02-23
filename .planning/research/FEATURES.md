# Feature Landscape: Game Fidelity Features

**Domain:** RTS game visual/mechanical fidelity for AI-vs-AI viewer
**Researched:** 2026-02-22
**Confidence:** HIGH (well-understood domain, codebase thoroughly reviewed)

## Context: What Exists Today

The current system has:
- 96x96 grid map with A* pathfinding on walkable tiles
- Fixed-point positions (I20F12) with continuous movement between grid cells
- FixedVel component tracks movement direction per unit
- 10Hz deterministic tick rate, viewer interpolates at 60fps via InterpolationBuffer
- InstancedMesh rendering grouped by unit type (8 types, merged BufferGeometries)
- Death particles (wawa-vfx `deathBurst`) but units turn gray and vanish instantly
- Fog of war enforced server-side (team perspective toggle exists), but viewer shows ALL units regardless
- No unit collision: multiple units can stack on the same tile/position
- No auto-attack: units only attack when given an explicit `Attack { unit_id, target_id }` command
- No selection circles, base rings, or unit ownership indicators beyond team color
- No unit facing/rotation: all unit meshes face the same direction regardless of movement
- UnitSnapshot wire format: `{ unit_id, unit_type, x, y, hp, max_hp, alive }` -- no facing angle

## Table Stakes

Features users expect from an RTS game viewer. Missing = product feels broken or amateurish.

### TS-1: Unit Facing / Rotation

| Aspect | Detail |
|--------|--------|
| **What** | Units visually face the direction they are moving or attacking |
| **Why Expected** | Every RTS since Warcraft II rotates units to face movement/attack direction. Without it, units look like sliding chess pieces. |
| **Complexity** | Low |
| **Server Impact** | None needed -- the viewer already receives `(x, y)` per tick and can derive facing from interpolated movement delta. For attack facing, the `unit_under_attack` events give attacker/target positions to derive facing toward target. |
| **Viewer Impact** | In `Units.tsx` `useFrame()`, compute angle from `(prevX, prevY)` to `(currX, currY)` via `Math.atan2(dz, dx)`. Apply rotation to the instance transform matrix via `tempMatrix.makeRotationY(angle)`. When stationary and attacking, face toward attack target. |
| **Dependencies** | None -- works with existing data. InterpolationBuffer already stores previous and current positions. |
| **Notes** | Do NOT add a `facing` field to the wire protocol or server. Derive facing client-side from position deltas. This keeps the server protocol unchanged and avoids determinism concerns. For stationary units, maintain last known facing direction. |

### TS-2: Selection Circles / Team Base Rings

| Aspect | Detail |
|--------|--------|
| **What** | Colored circles on the ground under each unit indicating team ownership. Optionally, rings around bases. |
| **Why Expected** | Standard in every RTS. Without them, it is hard to visually parse unit ownership in mixed battles -- team color on the unit body alone is insufficient when units are small. |
| **Complexity** | Low-Medium |
| **Server Impact** | None |
| **Viewer Impact** | Add a new `SelectionCircles.tsx` component to Battlefield. Use a flat `RingGeometry` or `CircleGeometry` per unit type group as an additional InstancedMesh positioned at each unit's interpolated (x, 0.01, y). Color by team. Scale by unit size category (small for Worker/Scout, medium for Marine/Sniper, large for Tank/Marauder). |
| **Dependencies** | None. Can use the same interpolation buffer and unit grouping pattern. |
| **Notes** | Use a separate InstancedMesh rather than modifying unit geometry. This separates concerns and allows opacity/shader effects independently. Place circles at y=0.01 to prevent z-fighting with terrain. For bases, use a static ring mesh placed at building positions. |

### TS-3: Fog of War Visualization

| Aspect | Detail |
|--------|--------|
| **What** | When viewing from a team perspective, unexplored areas are black, explored-but-not-visible areas are dimmed, and only currently visible areas are fully lit. Enemy units in fog are hidden. |
| **Why Expected** | The server already enforces fog of war and the viewer has a perspective toggle (Full / Team A / Team B). But currently the 3D scene ignores the perspective -- all units render regardless. This makes the perspective toggle feel broken. |
| **Complexity** | Medium-High |
| **Server Impact** | Partially done. The spectator protocol already supports `perspective: "team_0" | "team_1"`, and `build_observation()` already filters units by team visibility. The spectator just needs to request the correct perspective. What is missing: the viewer needs to render a fog overlay on the terrain. |
| **Viewer Impact** | Two parts: (A) **Unit filtering** -- when perspective is team_0/team_1, the observation already only includes visible enemy units. The viewer just needs to NOT render units that are absent from the observation (currently it might hold stale unit data). (B) **Terrain fog overlay** -- add a fog plane mesh over the terrain with a custom shader. The server would need to send the visibility grid (96x96 booleans) or the viewer can infer visibility from unit vision radii. A simpler approach: use unit positions + vision_radius to compute a visibility texture client-side each frame, then overlay a dark semi-transparent plane with cutouts. |
| **Dependencies** | Requires vision radius data per unit type (currently server-only in `UnitStats.vision_radius`). Either hardcode in viewer or add to protocol. |
| **Notes** | Three-tier fog (black unexplored / dark explored / clear visible) is the gold standard from StarCraft/AoE. For an AI-vs-AI viewer, two-tier (dark everywhere outside vision / clear inside vision) is acceptable for MVP. Tracking "explored" state requires persisting a secondary grid across ticks client-side. |

### TS-4: Death / Destruction Animations

| Aspect | Detail |
|--------|--------|
| **What** | When a unit dies, it plays a visible death sequence (collapse, dissolve, fade, etc.) rather than instantly vanishing. When a building is destroyed, debris appears. |
| **Why Expected** | Unit death is a key moment in RTS. Instant vanishing makes combat feel weightless and makes it hard to track what happened. The current death particles (`deathBurst`) emit but the unit turns gray and disappears in the same frame -- there is no transition. |
| **Complexity** | Medium |
| **Server Impact** | None -- the viewer already detects `alive: true -> false` transitions in `gameStore.ts updateFromObservation()`. |
| **Viewer Impact** | When a unit death is detected: (1) Keep rendering the unit mesh for 0.5-1.0 seconds after death. (2) During that time, apply a visual effect: scale-down + fade to transparent, or tip-over rotation, or dissolve shader. (3) Continue emitting death particles during the animation. The main challenge is that dead units are currently filtered out of rendering -- need to maintain a "dying units" list with timers in the viewer. |
| **Dependencies** | Need to decouple unit rendering from the alive state in the snapshot. Currently `Units.tsx` renders whatever is in the snapshot; dead units get gray but stay at full scale. Need a "recently died" buffer that keeps rendering the mesh with an animation for ~1 second. |
| **Notes** | Simplest effective approach: on death detection, clone the unit's last position/rotation into a "dying" list. Render dying units with a scale-down tween (1.0 -> 0.0 over 0.8s) plus team-colored particle burst. Remove from dying list after animation completes. Do NOT attempt ragdoll physics -- far too complex for InstancedMesh rendering and not expected in top-down RTS. |

## Differentiators

Features that improve the experience beyond baseline expectations. Not required, but valuable.

### D-1: Unit Collision / Spacing

| Aspect | Detail |
|--------|--------|
| **What** | Units cannot stack on the same position. Moving units push apart or route around occupied tiles. |
| **Why Valuable** | Prevents the unrealistic "unit ball" where 20 units pile onto a single tile. Makes formations and positioning matter visually. Improves the feeling that units are physical objects. |
| **Complexity** | HIGH |
| **Server Impact** | MAJOR. This changes the simulation's movement system fundamentally. Current A* pathfinding treats all walkable tiles as passable regardless of unit occupancy. Adding collision requires: (1) An occupancy grid tracking which tiles have units. (2) Collision resolution when two units try to move to the same tile. (3) Handling of unit blocking during pathfinding (dynamic obstacles). (4) Push/nudge mechanics for stationary units in the way. |
| **Viewer Impact** | None -- viewer just renders positions the server provides. |
| **Dependencies** | Requires significant changes to `movement_system`, `chase_target_system`, and pathfinding. Must preserve determinism. |
| **Notes** | This is the most complex feature in this list by a wide margin. It touches the core simulation loop. **Implementation tiers:** (Tier 1) Soft collision: units occupy space on an occupancy grid and pathfinding avoids occupied tiles, but no push mechanics. Units that end up on the same tile due to race conditions just coexist until one moves. (Tier 2) Hard collision with push: if a unit is blocking a tile, the blocking unit is nudged to an adjacent tile. (Tier 3) Full steering behaviors with separation forces. **Recommendation:** Tier 1 (occupancy-aware pathfinding) is sufficient for an AI-vs-AI game and dramatically reduces unit stacking. Tier 2+ is overkill for this project. The existing `GameMap.walkable` grid can be extended with a parallel `occupied` grid that is updated each tick from unit positions. A* can then treat occupied tiles as high-cost (not impassable) so units path around clusters but can still push through if needed. |

### D-2: Auto-Attack / Threat Response

| Aspect | Detail |
|--------|--------|
| **What** | Idle units in range of an enemy automatically acquire and attack the nearest visible threat without needing an explicit Attack command from the AI agent. |
| **Why Valuable** | Currently, units stand idle while enemies walk past them unless the AI agent explicitly commands each unit to attack. This makes combat feel lifeless -- a Marine watching an enemy walk by 2 tiles away without firing. Auto-attack creates emergent combat that feels more natural. |
| **Complexity** | Medium |
| **Server Impact** | Moderate. Add a new `auto_attack_system` that runs after `chase_target_system`. For each alive unit that has no `AttackTarget` and no `MovementTarget` (i.e., idle), scan for the nearest visible enemy within attack range. If found, insert an `AttackTarget::Unit` component so the existing combat system handles the rest. Must respect fog of war (only attack visible enemies). |
| **Viewer Impact** | None -- viewer just sees the resulting attacks via existing events. |
| **Dependencies** | Depends on the existing `combat_system`, `chase_target_system`, and fog of war systems. Does NOT depend on unit collision. |
| **Notes** | **Critical design decision:** Should auto-attacking units stay in place (hold position + attack) or chase the target? In StarCraft, idle units auto-attack AND chase. In this game, since AI agents control strategy, a "hold-fire" auto-attack (attack in range, but do not chase) may be better -- it prevents units from wandering off due to auto-behavior and gives the AI agent full control over positioning. The AI already has a `Hold` command; auto-attack should complement Hold by firing at targets in range without moving. **Targeting priority:** Nearest enemy first. Do not implement complex threat assessment -- keep it simple. Units with `AttackTarget` already set (explicitly commanded by agent) should NOT be overridden by auto-attack. **Gameplay impact on AI agents:** Currently agents must micromanage every single attack command. With auto-attack, agents can focus on positioning and macro. This is a significant quality-of-life improvement for LLM agents that struggle with high-frequency micro commands. |

### D-3: Turret Rotation (Tank-specific)

| Aspect | Detail |
|--------|--------|
| **What** | The Tank unit type's turret (upper cylinder + barrel) independently rotates to face the attack target, while the tank body faces the movement direction. |
| **Why Valuable** | StarCraft's Siege Tank is iconic for its turret behavior. The current Tank geometry already has a distinct turret+barrel section. Making it rotate adds mechanical believability. |
| **Complexity** | Medium-High |
| **Server Impact** | None |
| **Viewer Impact** | Significant. Currently Tank uses a single merged BufferGeometry rendered as one InstancedMesh. To rotate the turret independently, you would need to split the Tank into two InstancedMeshes (body + turret) with separate transform matrices. The turret mesh would need its own rotation derived from attack target direction. |
| **Dependencies** | Requires TS-1 (unit facing) to be implemented first. Also requires knowing the attack target position for each Tank, which means either tracking `unit_under_attack` events or adding attack target data to the protocol. |
| **Notes** | Consider deferring this. It requires restructuring Tank rendering from 1 InstancedMesh to 2, which complicates the rendering pipeline. The visual payoff is good but the implementation cost is high for a single unit type. A simpler visual cue: make the entire Tank mesh face the attack target when firing (already covered by TS-1). |

### D-4: Movement Trail / Dust Effects

| Aspect | Detail |
|--------|--------|
| **What** | Units leave a faint dust trail when moving, especially heavier units like Tanks and Marauders. |
| **Why Valuable** | Adds visual weight to unit movement. Helps the viewer see where units have been and infer direction of travel. |
| **Complexity** | Low |
| **Server Impact** | None |
| **Viewer Impact** | Use the existing wawa-vfx particle system. When a unit's interpolated position changes between frames, emit a small dust puff at the previous position. Scale particle count and size by unit type (Tank = more dust, Scout = less). |
| **Dependencies** | None -- piggybacks on existing VFX infrastructure. |
| **Notes** | Keep particle count low to avoid GPU pressure. 1-2 particles per moving unit per frame is sufficient. Could share the existing `deathBurst` emitter with different parameters or create a dedicated `moveDust` VFXParticles definition. |

## Anti-Features

Features to explicitly NOT build. Common mistakes in this domain.

### AF-1: Full Physics-Based Collision (Steering Behaviors / Boids)

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| Implementing Reynolds-style steering behaviors (separation, alignment, cohesion) or continuous physics collision with forces, impulses, and overlap resolution | Massively complex to make deterministic at 10Hz fixed tick. Steering behaviors create oscillation and jittering at low tick rates. Would require rewriting the entire movement system. Boids-style flocking is designed for continuous-time simulation, not discrete grid-based movement. Performance risk with O(n^2) neighbor queries every tick for potentially 50+ units per team. | Use simple occupancy-grid collision (D-1 Tier 1). Mark tiles as occupied, make A* treat occupied tiles as high-cost. Accept that some stacking will occur at chokepoints. |

### AF-2: Client-Side Fog of War Computation from Scratch

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| Having the viewer independently compute fog of war by running its own visibility grid and raycasting | The server already computes fog of war authoritatively. Duplicating this logic in the viewer creates divergence risk and doubles maintenance burden. The viewer does not have the full game state (only its team's observation). | Rely on the server's filtered observations for unit visibility. For the visual fog overlay on terrain, use the positions of visible friendly units + known vision radii to compute approximate visibility circles client-side. This is a visualization approximation, not a gameplay mechanic. |

### AF-3: Ragdoll Death Physics

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| Implementing ragdoll or physics-driven death animations | Units are rendered as InstancedMesh with merged BufferGeometry. Ragdoll requires per-bone physics which is incompatible with instanced rendering. Would need to break out dying units into individual meshes with skeletal animation, which is a completely different rendering pipeline. CPU cost scales with simultaneous deaths. | Use procedural animation via transform tweens: scale-down, rotation (tip-over), fade-to-transparent. These work within the InstancedMesh paradigm by modifying the instance transform matrix over time. Combine with the existing particle burst for visual impact. |

### AF-4: Complex Target Priority / Threat AI

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| Building a sophisticated threat assessment system with priority tags (focus fire, suppress, ignore), damage-per-second calculations, target switching heuristics | This is an AI-vs-AI game. The AI agents should make targeting decisions, not the simulation engine. Adding smart auto-targeting undermines the purpose of having AI agents compete. It also makes game balance harder to reason about. | Implement simple auto-attack (D-2) with "nearest visible enemy in range" targeting. No priority system. The AI agent can override auto-attack at any time with explicit Attack commands. Let the AI be smart, not the units. |

### AF-5: Unit Animation (Walk Cycles, Attack Animations)

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| Adding skeletal animation / walk cycles / attack swing animations to units | Units are procedural geometry (merged BoxGeometry, SphereGeometry, CylinderGeometry). There are no skeletons, bones, or animation rigs. Adding them would require replacing the entire unit rendering system with GLTF models, skeletal animation, and AnimationMixer -- a multi-week effort that changes the visual identity of the game. | Use subtle procedural animation: bob up/down while moving (modify Y in transform), flash/scale-pulse on attack. These are cheap transforms on the instance matrix. The geometric art style is a deliberate choice, not a limitation to fix. |

## Feature Dependencies

```
TS-1: Unit Facing (no deps)
  |
  +-- D-3: Turret Rotation (requires TS-1)

TS-2: Selection Circles (no deps)

TS-3: Fog Visualization (no deps, but benefits from knowing vision radii)

TS-4: Death Animations (no deps)

D-1: Unit Collision (no deps, but delays TS-1 if done first due to movement system changes)

D-2: Auto-Attack (no deps)

D-4: Movement Trails (no deps)
```

Key insight: Most features are independent. The only hard dependency is D-3 (Turret Rotation) requiring TS-1 (Unit Facing). Everything else can be parallelized or ordered by value.

## MVP Recommendation

For MVP (first pass of this milestone), prioritize in this order:

1. **TS-1: Unit Facing** -- Lowest effort, highest visual impact. Transforms units from "sliding chess pieces" to "moving game units." Pure viewer change, zero server risk.

2. **TS-2: Selection Circles** -- Low effort, high readability improvement. Pure viewer change. Makes team battles comprehensible.

3. **TS-4: Death Animations** -- Medium effort, solves the biggest visual gap (units vanishing). Pure viewer change. The particle system already exists, just needs a timed mesh fadeout.

4. **D-2: Auto-Attack** -- Medium effort, but dramatic gameplay improvement. Requires server change but the scope is contained (new system, no existing system changes). Makes matches far more interesting to watch.

5. **TS-3: Fog Visualization** -- Medium-high effort. Important for completeness but functional without it (the toggle exists, units are already filtered server-side). The visual overlay is the missing piece.

**Defer to post-MVP:**
- **D-1: Unit Collision** -- HIGH complexity, touches the core movement system. Risk of breaking determinism. Significant testing burden. Should be its own milestone.
- **D-3: Turret Rotation** -- Nice-to-have but requires restructuring Tank rendering. Low priority relative to effort.
- **D-4: Movement Trails** -- Easy addition but lowest visual priority. Can be added any time.

## Complexity Summary

| Feature | Server | Viewer | Total | Risk |
|---------|--------|--------|-------|------|
| TS-1: Unit Facing | None | Low | **Low** | None |
| TS-2: Selection Circles | None | Low-Med | **Low-Med** | None |
| TS-3: Fog Visualization | Low | Med-High | **Medium-High** | Shader complexity |
| TS-4: Death Animations | None | Medium | **Medium** | Timing/state management |
| D-1: Unit Collision | HIGH | None | **HIGH** | Determinism, pathfinding regression |
| D-2: Auto-Attack | Medium | None | **Medium** | Balance impact, agent interaction |
| D-3: Turret Rotation | None | Med-High | **Med-High** | InstancedMesh restructuring |
| D-4: Movement Trails | None | Low | **Low** | GPU particle budget |

## Implementation Notes by Feature

### TS-1: Unit Facing -- Key Implementation Detail

The InterpolationBuffer (`viewer/src/systems/Interpolator.ts`) already computes `from` and `to` positions per unit. The facing angle is:

```typescript
// In Units.tsx useFrame():
const prev = interpolationBuffer.getPreviousPosition(key); // need to expose this
const curr = interpolationBuffer.getInterpolatedPositions().get(key);
if (prev && curr) {
  const dx = curr.x - prev.x;
  const dy = curr.y - prev.y;
  if (dx * dx + dy * dy > 0.001) { // threshold to avoid jitter
    lastFacing.set(key, Math.atan2(dx, dy)); // note: atan2(dx, dy) for Three.js Y-up rotation
  }
}
const angle = lastFacing.get(key) ?? 0;
tempMatrix.makeRotationY(angle);
tempMatrix.setPosition(pos.x, 0.25, pos.y);
tempScale.makeScale(UNIT_SCALE, UNIT_SCALE, UNIT_SCALE);
tempMatrix.multiply(tempScale);
```

### TS-4: Death Animations -- Key Implementation Detail

Need a `dyingUnits` Map outside the React render cycle:

```typescript
// Separate from gameStore to avoid re-renders
const dyingUnits = new Map<string, {
  position: [number, number, number];
  rotation: number;
  unitType: string;
  team: number;
  startTime: number;
  duration: number; // 0.8 seconds
}>();
```

In `useFrame()`, render dying units with:
- Scale: lerp from 1.0 to 0.0 over duration
- Y position: lerp downward (collapse effect)
- Color: fade to dark

### D-2: Auto-Attack -- Key Implementation Detail

New system in Rust (`src/systems/auto_attack.rs`):

```rust
// Runs after chase_target_system, before combat_system
pub fn auto_attack_system(
    mut commands: Commands,
    idle_units: Query<(Entity, &Unit, &FixedPos), (With<Alive>, Without<AttackTarget>, Without<MovementTarget>)>,
    potential_targets: Query<(Entity, &Unit, &FixedPos), With<Alive>>,
    visibility: Res<TeamVisibility>,
) {
    // For each idle unit, find nearest visible enemy in attack range
    // Insert AttackTarget::Unit if found
    // Sort actions by entity bits for determinism
}
```

## Sources

- [How to RTS: Avoidance Behaviours](https://howtorts.github.io/2014/01/14/avoidance-behaviours.html) -- comprehensive overview of RTS collision patterns
- [Group Pathfinding & Movement in RTS Style Games](https://www.gamedeveloper.com/programming/group-pathfinding-movement-in-rts-style-games) -- flow fields and group movement
- [Implementing Fog of War for RTS games](https://blog.gemserk.com/2018/08/27/implementing-fog-of-war-for-rts-games-in-unity-1-2/) -- shader-based fog overlay technique
- [Fog of War Research](https://petermcp.github.io/FOW-research/) -- three-tier fog (unexplored/explored/visible)
- [SC2 Turret Data](https://sc2mapster.fandom.com/wiki/Data/Turrets) -- StarCraft II turret rotation mechanics
- [Grid-Based Collision](https://www.gamedev.net/forums/topic/504958-collision-detection-collision-avoidance-for-rts-games/4293386/) -- occupancy grid approaches
- [Three.js Instanced Rendering](https://waelyasmina.net/articles/instanced-rendering-in-three-js/) -- InstancedMesh patterns
- [RTS Game Design Fundamentals](https://gamedesignskills.com/game-design/real-time-strategy/) -- auto-attack and threat response conventions
