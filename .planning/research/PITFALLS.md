# Domain Pitfalls: Game Fidelity Features for MoltBots Battleground

**Domain:** Adding unit collision, auto-attack, fog of war visualization, death animations, and selection circles to an existing deterministic AI-vs-AI RTS game
**Researched:** 2026-02-22
**Confidence:** HIGH (based on direct codebase analysis + domain research)

---

## Critical Pitfalls

Mistakes that cause rewrites, broken determinism, or fundamental system failures.

---

### Pitfall 1: Collision Resolution Breaks Determinism

**What goes wrong:** Adding unit collision to the tile grid introduces non-deterministic ordering. When two units try to move to the same tile in the same tick, the resolution depends on which unit is processed first. If iteration order changes (e.g., ECS entity order varies between runs), replays diverge from original matches.

**Why it happens:** The current `movement_system` iterates `query.iter_mut()` over all alive units. Bevy ECS does not guarantee iteration order across runs. The system currently gets away with this because units don't interact with each other during movement -- they just follow their A* paths independently. The moment collision is introduced, unit A blocking unit B creates an order dependency.

**Why it's specific to this codebase:** The simulation already has a determinism discipline (seeded `SimRng`, fixed-point `I20F12` math, explicit `.after()` system ordering). But the movement system itself lacks internal entity ordering. The `combat_system` already solved this: it collects attackers and sorts by `UnitId` (line 136: `attacker_list.sort_by_key(...)`). The movement system does not.

**Consequences:**
- Replay verification (`replay/verify.rs`) fails -- state hashes diverge
- Competitive integrity destroyed -- same seed produces different outcomes
- Bug is intermittent and extremely hard to reproduce

**Warning signs:**
- Replay verification test starts failing sporadically
- Same match seed produces different outcomes in CI
- "Works on my machine" when running locally vs. server

**Prevention:**
1. Before adding any collision logic, sort units by `UnitId` at the start of `movement_system`, exactly as `combat_system` already does
2. Use a deterministic collision resolution rule: lower `UnitId` gets priority (moves first, claims the tile)
3. Add a regression test: run the same match twice with the same seed, assert identical state hashes at every tick
4. Never use `HashMap` iteration for collision resolution -- use `BTreeMap` or sorted `Vec`

**Phase impact:** Must be addressed in the very first collision implementation. Cannot be "fixed later."

**Confidence:** HIGH -- verified by reading `movement_system` (no sort) vs. `combat_system` (has sort)

---

### Pitfall 2: Occupancy Grid vs. Fixed-Point Position Mismatch

**What goes wrong:** The current movement system uses `FixedPos` (fixed-point `I20F12`) which allows sub-tile positions. Units move at fractional speeds like 0.2 tiles/tick (Marine) or 0.375 tiles/tick (Scout). But an occupancy grid for collision operates on integer tile coordinates. This creates a mismatch: a unit at position (3.7, 5.2) occupies tile (3, 5) but is visually almost at (4, 5). Two units can appear to be on different tiles while the occupancy grid says they're on the same one, or vice versa.

**Why it happens:** The map's `walkable` grid and A* pathfinding operate on integer `(usize, usize)` coordinates. The fog system converts `FixedPos` to grid coords via `pos.x.to_num::<i32>()` (integer truncation). But movement happens in continuous fixed-point space. A collision system that only checks integer tile occupancy will have edge cases at tile boundaries where units flicker between "colliding" and "not colliding" as their sub-tile position crosses the truncation boundary.

**Why it's specific to this codebase:** Most RTS collision tutorials assume either pure tile-based movement (snap to tiles) or pure continuous movement (circle-circle collision). This codebase is a hybrid: pathfinding is tile-based but movement is continuous within tiles. The 10Hz tick rate (100ms timesteps) makes this worse because units can travel up to 0.375 tiles per tick, meaning they traverse tile boundaries frequently.

**Consequences:**
- Units jitter at tile boundaries as collision detection oscillates
- Units "phase through" each other when both are at sub-tile positions that map to different integer tiles but are physically adjacent
- Pathfinding finds a valid path through occupied tiles because A* sees integer tiles, not actual unit positions

**Warning signs:**
- Units visually overlapping despite collision being "enabled"
- Units stuttering/oscillating when near tile boundaries
- Collision works perfectly for stationary units but fails for moving ones

**Prevention:**
1. **Choose one model and commit:** Either make collision purely tile-based (units snap to tile centers when stopped, claim tiles along their path) or purely distance-based (circle-circle collision using `FixedPos.distance_squared()`, ignoring the tile grid entirely for collision). Do not mix.
2. **Recommendation: tile-reservation model.** When a unit begins moving toward a tile, it "reserves" that tile. Other units' pathfinding treats reserved tiles as blocked. This is compatible with the existing A* system and avoids continuous collision math entirely.
3. If using tile-reservation, the reservation must be cleared when the unit arrives or changes path. Track reservations in a `HashMap<(usize, usize), Entity>` resource.
4. At 10Hz with max speed 0.375 tiles/tick, a unit takes ~2.7 ticks to cross a tile. Reservation windows are manageable.

**Phase impact:** Architecture decision needed before coding begins. Affects pathfinding, movement system, and building placement.

**Confidence:** HIGH -- verified unit speeds from `unit.rs` stats and movement math from `movement_system`

---

### Pitfall 3: InstancedMesh Count Changes Cause Full Remount

**What goes wrong:** In the viewer, `Units.tsx` creates one `<instancedMesh>` per unit type, with `args={[geometry, undefined, units.length]}`. When a unit dies and is removed from the units array (or a new unit is produced), `units.length` changes, which changes the `args` prop. React Three Fiber treats `args` changes as requiring a full remount of the Three.js object. The entire `InstancedMesh` is destroyed and recreated, causing a visible frame glitch and losing any in-progress animations.

**Why it happens:** Three.js `InstancedMesh` takes `count` as a constructor parameter. It cannot be changed after creation -- the internal buffer is allocated at construction time. React Three Fiber respects this by remounting when `args` change. This is correct behavior from Three.js's perspective, but devastating for a game viewer where unit counts change every time something dies or is produced.

**Why it's specific to this codebase:** Currently, death immediately despawns entities (`commands.entity(entity).despawn()` in `death_system`). The viewer detects death by diffing `alive` flags between observations. But dead units still appear in the observation data (the observation query does not filter on `Alive`). So currently, `units.length` stays stable because dead units are included with `alive: false`. However, adding death animations that "remove" dead units from the instanced array, or production that adds new units, WILL change the count and trigger remount.

**Consequences:**
- Visible frame stutter every time a unit dies or is produced
- All instance matrices reset, causing a single frame where all units flash to origin
- If death animations are in progress, they are aborted by the remount
- With ~100 units per team and frequent deaths in combat, this could happen multiple times per second

**Warning signs:**
- Units briefly flash to wrong positions when another unit of the same type dies
- Performance dip visible in frame time graphs during combat
- Console shows Three.js geometry disposal warnings

**Prevention:**
1. **Allocate InstancedMesh with a fixed maximum count, not current count.** Set `count` to the maximum possible units of each type (e.g., supply cap worth). Use `instancedMesh.count` (the render count property) or `geometry.setDrawRange()` to control how many are actually rendered. This avoids ever changing the `args`.
2. **Keep dead units in the instance buffer.** Instead of removing dead units, scale them to zero (`tempMatrix.makeScale(0, 0, 0)`) or move them far off-screen. This maintains stable indices.
3. For death animations: animate the instance in-place (shrink, fade via custom shader attribute, or sink below ground), then set scale to zero when done. Never remove from the array.
4. For newly produced units: pre-allocate slots. Assign new units to the first zero-scaled slot.

**Phase impact:** Must be decided before implementing death animations or production visualization. Affects the entire `Units.tsx` architecture.

**Confidence:** HIGH -- verified current `Units.tsx` code uses `units.length` in `args`, and confirmed Three.js InstancedMesh constructor behavior via docs.

---

### Pitfall 4: Collision Changes A* Pathfinding Costs Without Updating Paths

**What goes wrong:** After adding collision, units occupy tiles. If unit A is standing on a tile that's on unit B's pre-computed A* path, unit B walks into unit A and gets stuck. The path was computed before unit A arrived, so it doesn't account for the obstacle.

**Why it happens:** The current `assign_movement_target` function computes a path once and stores it in `MovementTarget`. The movement system blindly follows `target.path[target.path_index]` each tick. There is no re-pathing when the world changes. Currently this works because units can occupy the same tile (no collision). Once collision is added, stored paths become stale the moment any unit moves.

**Why it's specific to this codebase:** The A* path is stored as `Vec<(usize, usize)>` in the `MovementTarget` component. The path could be 20+ waypoints long. At 0.2 tiles/tick for a Marine, a 20-tile path takes 100 ticks (10 seconds). A lot changes in 10 seconds of an RTS game. The `chase_target_system` already re-paths every tick for attack-move, but regular move commands do not.

**Consequences:**
- Units get stuck behind other units that moved into their path after path computation
- Groups of units create deadlocks: A waits for B, B waits for C, C waits for A
- Units appear "dumb" -- they have a valid destination but refuse to walk around an obvious obstacle

**Warning signs:**
- Units stop moving and appear idle despite having a `MovementTarget`
- Groups of units clump at chokepoints instead of flowing through
- `path_index` stops advancing even though unit is alive and not in combat

**Prevention:**
1. **Add re-pathing on collision.** When a unit encounters an occupied tile on its path, re-compute A* from its current position. Add a cooldown on re-pathing (e.g., every 5 ticks) to avoid O(n^2) pathfinding every tick.
2. **Better: use tile reservation + cooperative pathfinding.** Units reserve their next 2-3 tiles. A*'s `neighbors()` function checks reservations in addition to `walkable`. This prevents conflicts before they happen.
3. **Add a "stuck" detector.** If a unit has a `MovementTarget` but its position hasn't changed for N ticks, trigger re-path. This catches edge cases the reservation system misses.
4. Be careful with re-pathing determinism: re-pathing must use the same A* algorithm, and the decision to re-path must be deterministic (not based on frame timing).

**Phase impact:** Collision and re-pathing should be designed together. Adding collision without re-pathing produces visibly broken behavior.

**Confidence:** HIGH -- verified `MovementTarget` stores static path, and `movement_system` does not re-path.

---

## Moderate Pitfalls

Mistakes that cause significant visual bugs, performance issues, or technical debt.

---

### Pitfall 5: Fog of War Visualization Showing Stale Data

**What goes wrong:** The viewer currently receives ALL units via the spectator WebSocket (full view mode). Adding fog of war visualization means either: (a) the server filters observations by team visibility, or (b) the viewer hides units client-side. If option (a), units that leave fog should retain their "last seen" position and state -- but the server stops sending updates for them. If option (b), the viewer needs the visibility grid data which is not currently in the `ObserveMessage` protocol.

**Why it happens:** The current `FogOfWarToggle` component only switches the spectator's `perspective` field, which changes what team's fog the server uses for filtering. But the `ObserveMessage` protocol does not include the visibility grid itself -- it only includes units that pass the fog filter. The viewer has no way to know WHICH tiles are visible vs. fogged for rendering a fog overlay.

**Why it's specific to this codebase:** The server-side fog system (`fog_system`) computes per-team `VisibilityGrid` (a `Vec<bool>` of size `width * height`). This grid is 96x96 = 9,216 booleans = ~1.2 KB per tick. It's feasible to send, but it's not in the protocol. The viewer's `FogOfWar.tsx` is currently just a toggle button -- there is no 3D fog rendering at all.

**Consequences:**
- Without visibility grid data, the viewer cannot render fog overlay (dark areas on the map)
- If units are fog-filtered server-side, enemy units vanish instantly instead of fading (looks broken)
- "Last seen" ghost positions require the viewer to cache unit positions, which conflicts with the current pattern of fully replacing `units` state each observation
- Replays in team perspective mode show nothing in fogged areas (no "last seen" ghosts)

**Warning signs:**
- Fog mode shows empty areas where enemy units should have "last seen" silhouettes
- Switching perspectives causes jarring pop-in/pop-out of units
- The fog overlay doesn't match actual fog boundaries because viewer is guessing

**Prevention:**
1. **Add visibility grid to the observation protocol.** Send the `VisibilityGrid` as a packed bitfield (96x96 = 1,152 bytes) in each `ObserveMessage`. This is small enough for 10Hz WebSocket.
2. **Maintain a "last seen" cache in the viewer.** When a unit disappears from observations, store its last known position and state in a separate store. Render these as dimmed/silhouetted instances.
3. **For the 3D fog overlay:** Use a ground-plane mesh with a data texture. Each texel maps to a tile. Visible = transparent, fogged = dark semi-transparent. Update the texture each tick from the visibility grid. This is GPU-efficient and avoids per-tile mesh objects.
4. **Design the protocol extension before building the viewer feature.** The viewer can only render what the server sends.

**Phase impact:** Protocol change must come before viewer fog implementation. Design them together.

**Confidence:** HIGH -- verified `ObserveMessage` in `protocol.ts` lacks visibility grid, and `observation.rs` does not send it.

---

### Pitfall 6: Auto-Attack Targeting Dead Units for One Tick

**What goes wrong:** In the current system schedule, `combat_system` runs before `death_system`. A unit can deal lethal damage to a target in tick N, but the target is not despawned until `death_system` runs later in the same tick. Other units that also targeted this unit will "see" it as alive (it still has the `Alive` component) and attack it, wasting their cooldown on a unit that's already dead.

**Why it happens:** The system schedule is: `combat_system` -> `unit_vs_building_combat_system` -> `death_system`. Within `combat_system`, attackers are processed in sorted `UnitId` order. If attacker A kills target T, attacker B (with a higher UnitId) still sees T as alive because `death_system` hasn't run yet. The `Health` component is updated immediately (via mutable query), but the `Alive` component is not removed until `death_system`.

**Why it's specific to this codebase:** The current combat system does NOT check `health.current <= 0` when selecting targets -- it only checks `With<Alive>`. So within a single tick, multiple units can attack the same target even after it's been reduced to 0 HP by the first attacker. This is technically correct (the target IS still alive according to the ECS), but it means adding auto-attack (units automatically engaging nearby enemies) will cause multiple units to "pile on" a target that's already dead, wasting their attack cooldown.

**Consequences:**
- Units waste attack cooldowns on already-dead targets, reducing effective DPS
- In large battles, this can cause a snowball effect where one side wastes many attacks on overkill
- Players/observers see attack lines going to units that are about to die, which looks wrong
- AI agents that target based on HP will not account for pending damage from earlier attackers in the same tick

**Warning signs:**
- Combat logs show multiple "UnitDied" events with `killer_id: None` (the overkill attacks)
- Units appear to "skip" their next attack because cooldown was consumed on a dead target
- Large battles feel slower than expected because effective DPS is lower than theoretical DPS

**Prevention:**
1. **Add an HP-based early-out in target selection.** When the combat system selects targets, skip units with `health.current <= 0` even if they still have the `Alive` component. This is a one-line check that prevents overkill within the same tick.
2. For auto-attack specifically: when a unit's auto-attack target dies (HP <= 0), immediately select a new target in the same tick rather than waiting for the next tick.
3. Consider adding a `PendingDeath` marker component instead of relying on HP check. This makes the pattern explicit.
4. Do NOT try to solve this by running `death_system` between each attacker's processing -- that would break the deferred command pattern and cause Bevy panics.

**Phase impact:** Should be addressed when implementing auto-attack. Small change but high impact on combat feel.

**Confidence:** HIGH -- verified the system schedule ordering in `tick.rs` and the combat query filters in `combat.rs`.

---

### Pitfall 7: Selection Circles Z-Fighting with Terrain

**What goes wrong:** Selection circles rendered as flat planes at ground level will z-fight with the terrain mesh. Because the terrain has elevation changes (the `elevation` grid with values 0-2), a flat circle at Y=0 will clip into high-ground terrain and hover above low-ground terrain.

**Why it happens:** Three.js renders coplanar surfaces with depth buffer artifacts (z-fighting). The terrain in this game uses the elevation grid to create height variations. A selection circle placed at a unit's Y position (currently hardcoded to 0.25 in `Units.tsx`) will not conform to the terrain surface.

**Why it's specific to this codebase:** The current viewer places all units at Y=0.25 regardless of terrain elevation. The terrain component uses the elevation grid to create mesh height. There's a mismatch between where units stand (Y=0.25) and actual terrain height. Selection circles need to be at the terrain surface, not at the unit's Y position.

**Consequences:**
- Visible flickering/shimmer where selection circle overlaps terrain
- On elevated terrain, circles appear to float or cut through the ground
- Circles disappear entirely when terrain is higher than the circle's Y position

**Warning signs:**
- Circles shimmer or flicker when camera moves (classic z-fighting)
- Circles visible on flat areas but invisible on hills
- Circles clip through ramps between elevation levels

**Prevention:**
1. **Use `polygonOffset` on the selection circle material.** `polygonOffsetFactor: -1, polygonOffsetUnits: -1` pushes the circle slightly toward the camera in depth buffer, eliminating z-fighting. This is the standard Three.js solution for decals on surfaces.
2. **Place circles at terrain height + small offset.** Query the terrain elevation at the unit's tile position and set circle Y accordingly. Add 0.01-0.05 offset above terrain.
3. **Alternative: render circles as a screen-space post-processing effect.** Render unit positions to a buffer, then composite circles in screen space. This avoids all terrain interaction issues but is more complex.
4. **For InstancedMesh circles:** Use a separate `InstancedMesh` for circles (one per team color). Each instance matrix positions the circle at the unit's ground position with terrain-appropriate Y. Update transforms in the same `useFrame` as unit positions.

**Phase impact:** Minor if addressed during implementation. Becomes annoying technical debt if not.

**Confidence:** MEDIUM -- terrain rendering code not fully reviewed, but z-fighting with coplanar surfaces is a well-known Three.js issue.

---

### Pitfall 8: Death Animations Conflict with Entity Despawn Timing

**What goes wrong:** Currently, `death_system` calls `commands.entity(entity).despawn()` immediately when HP <= 0. This permanently removes the entity from the ECS world. If you want a death animation in the viewer (e.g., unit falls over and fades out over 0.5 seconds), the entity is already gone from the next observation. The viewer has no data to animate.

**Why it happens:** The death pipeline is: combat deals damage -> `death_system` checks HP <= 0 -> immediate despawn. The observation is built after all systems run. By the time the observation is sent to the viewer, the dead unit's entity no longer exists. The viewer only knows a unit died because it was present in tick N but absent in tick N+1.

**Why it's specific to this codebase:** The viewer already detects deaths by diffing the `alive` flag between observations (see `gameStore.ts` lines 126-138). But this only gives a single tick of information: "unit was alive, now it's not." For a multi-tick death animation, the viewer needs either: (a) the dead unit to remain in observations for several ticks with death state data, or (b) the viewer to maintain its own death animation state independent of server data.

**Consequences:**
- Dead units vanish instantly (no animation) because the entity is despawned
- If you delay despawn to allow animation, dead units still participate in systems (movement, fog vision) unless guarded
- Dead unit corpses blocking tile occupancy if collision is added and despawn is delayed

**Warning signs:**
- Units pop out of existence instead of having a satisfying death animation
- Delayed despawn causes dead units to still provide vision or block movement
- The viewer's death VFX (particle burst) fires at the right position but there's no corpse fade

**Prevention:**
1. **Handle death animations entirely client-side.** When the viewer detects a death (alive flag change), spawn a local animation state in the viewer's VFX store. The animation plays independently of server data. This is what the current `DeathEffects.tsx` already does with particles -- extend it to include a corpse fade.
2. **Do NOT delay server-side despawn for animation purposes.** The simulation should remain clean. Dead = gone from ECS. The viewer is a presentation layer and should manage its own animations.
3. **For InstancedMesh corpse fade:** When a death is detected, instead of removing the instance, keep it in the buffer but transition its color to gray and scale it down over several frames. Use a local timer, not server ticks.
4. **If corpse persistence is desired in simulation** (e.g., for gameplay like corpse-blocking), add a separate `Dead` marker component and remove `Alive` without despawning. Add `Without<Alive>` guards to movement, combat, and fog systems. But note: this increases observation payload size.

**Phase impact:** Client-side-only approach is lowest risk and avoids simulation changes. Decide before implementing.

**Confidence:** HIGH -- verified `death_system` despawns immediately, and viewer death detection is diff-based.

---

### Pitfall 9: Interpolation Buffer Breaks with Fog-Filtered Observations

**What goes wrong:** The viewer's `InterpolationBuffer` interpolates unit positions between two consecutive snapshots. When fog of war filtering is active, a unit can appear in snapshot A, disappear in snapshot B (it entered fog), and reappear in snapshot C (it re-entered vision). The interpolator will try to interpolate between the snapshot where the unit was last seen and the snapshot where it reappears, creating a "teleport" or a unit sliding across the map at impossible speed.

**Why it happens:** The interpolation buffer (line 81-93 of `Interpolator.ts`) handles the case where a unit exists in `to` but not in `from` by using the `to` position directly (no interpolation). But it doesn't handle the reverse case: a unit exists in `from` but not in `to` (unit entered fog). The unit simply disappears from the interpolated output, causing a pop. When the unit reappears later, `from` has the very old position and `to` has the new position, creating a jarring slide.

**Consequences:**
- Units pop in and out of existence at fog boundaries instead of smoothly appearing/disappearing
- When a unit reappears from fog, it slides from its last-seen position to its current position over one interpolation window (150ms), creating a visual teleport
- In team perspective mode, enemy units that dip in and out of vision boundaries will strobe

**Warning signs:**
- Units at fog boundaries flicker rapidly
- Units appear to "slide" across the map when re-entering vision
- Smooth movement becomes jerky near fog edges

**Prevention:**
1. **Add fog transition states to the interpolation buffer.** When a unit exists in `from` but not `to`, fade it out (reduce alpha) instead of popping it. When a unit exists in `to` but not `from`, fade it in from the `to` position instead of interpolating from an old position.
2. **Set a maximum interpolation distance.** If the distance between `from` and `to` positions exceeds a threshold (e.g., 5 tiles), snap to `to` position instead of interpolating. This prevents the sliding teleport.
3. **Maintain a "last known position" cache** separate from the interpolation buffer. When a unit disappears, keep its last position for ghost rendering. When it reappears, compare to last known position.
4. This should be implemented alongside the fog visualization feature, not as a separate task.

**Phase impact:** Must be addressed when implementing team-perspective fog. Currently invisible because full-view mode is always used.

**Confidence:** HIGH -- verified interpolation buffer logic in `Interpolator.ts`.

---

## Minor Pitfalls

Mistakes that cause annoyance, minor visual issues, or small amounts of rework.

---

### Pitfall 10: Auto-Attack Acquisition Range Different from Attack Range

**What goes wrong:** When implementing auto-attack (units automatically engaging nearby enemies), using the same range for target acquisition as for attack range creates unintuitive behavior. A Sniper with 9-tile attack range auto-acquires targets 9 tiles away, which may cause it to attack unintended targets. Conversely, a Firebat with 2-tile range may never auto-acquire because enemies are usually further away.

**Why it happens:** It's natural to reuse `attack_range` from `UnitStats` for auto-attack acquisition range. But attack range is balanced for deliberate targeting, not for automatic engagement. RTS games typically use a separate "acquisition range" or "aggro range" that's shorter than attack range for ranged units and slightly longer for melee units.

**Prevention:**
1. Add a separate `aggro_range` field to `UnitStats`. Set it to ~60-70% of attack range for ranged units, and ~120% of attack range for melee/short-range units.
2. Auto-attack only triggers when enemy enters aggro range, but once acquired, the unit attacks up to its full attack range.
3. Add a "hold position" state where auto-attack is disabled. This prevents units from wandering off to chase auto-acquired targets.

**Phase impact:** Easy to add at implementation time. Becomes a balance issue if not considered.

**Confidence:** MEDIUM -- based on RTS game design patterns, not codebase-specific.

---

### Pitfall 11: Selection Circle InstancedMesh Per-Unit Overhead

**What goes wrong:** Creating individual mesh objects (planes or ring geometries) for each unit's selection circle defeats the purpose of InstancedMesh batching. If Units are rendered with 8 draw calls (one InstancedMesh per unit type), adding per-unit selection circles could add 200+ individual draw calls.

**Prevention:**
1. Use one `InstancedMesh` per team for selection circles (2 draw calls total, not 200+).
2. The circle geometry is a flat ring or plane with a transparent texture. All circles for a team share the same material (team color).
3. Position each circle instance to match its corresponding unit's position in `useFrame`. Use the same interpolation buffer lookup as `Units.tsx`.
4. For "selected" vs "not selected" state: either use per-instance color (set unselected to fully transparent) or maintain a separate InstancedMesh for selected units only.

**Phase impact:** Architecture decision. Low effort if planned upfront, rework if done wrong first.

**Confidence:** HIGH -- verified Units.tsx uses InstancedMesh pattern, and the same pattern should extend to selection circles.

---

### Pitfall 12: Collision Breaking Existing Chase System

**What goes wrong:** The `chase_target_system` re-paths toward attack targets every tick. With collision/tile reservation, the chase system may fail to find a path if the target is surrounded by other units (allies or enemies all reserving tiles around the target). The chaser gets stuck at the edge of the crowd, unable to reach attack range.

**Why it happens:** The chase system calls `map.find_path()` to the target's current position. If all tiles around the target are reserved by other units, A* returns `None` (no valid path). The chaser removes its `MovementTarget` and stands idle, unable to attack.

**Prevention:**
1. When chasing, pathfind to the nearest tile within attack range of the target, not to the target's tile itself. This allows the unit to stop at range and attack.
2. If no path exists to any in-range tile, have the unit move toward the target via direct line (ignoring obstacles) but stop at the first blocked tile. This at least keeps it close.
3. Consider exempting the target's own tile from the reservation system for the chasing unit's pathfinding query.

**Phase impact:** Must be tested after collision is added. The chase system is tightly coupled to pathfinding.

**Confidence:** HIGH -- verified `chase_target_system` calls `map.find_path()` to target position directly.

---

### Pitfall 13: Fog Overlay Texture Resolution vs. Map Size

**What goes wrong:** A fog overlay texture with one texel per tile (96x96) looks pixelated and blocky on the 3D terrain. The fog boundary appears as hard-edged squares rather than smooth transitions.

**Prevention:**
1. Use a higher-resolution texture (e.g., 2x or 4x the tile grid: 192x192 or 384x384). Interpolate visibility values for sub-tile texels based on neighboring tile visibility.
2. Apply Gaussian blur to the fog texture on the GPU (or CPU before upload). This smooths edges.
3. Use `THREE.LinearFilter` (not `NearestFilter`) for the fog texture's `minFilter` and `magFilter`. This lets WebGL interpolate between texels automatically.
4. A simple approach: render the 96x96 visibility grid to a texture, then apply a 3x3 blur kernel, then scale up with linear filtering. This produces smooth fog edges with minimal performance cost.

**Phase impact:** Visual polish. Can be refined after initial implementation.

**Confidence:** MEDIUM -- based on standard fog rendering techniques, not specific to this codebase.

---

## Phase-Specific Warnings

| Phase Topic | Likely Pitfall | Mitigation |
|-------------|---------------|------------|
| Unit collision | Pitfall 1 (determinism), Pitfall 2 (grid mismatch), Pitfall 4 (stale paths) | Sort entities by UnitId before processing. Choose tile-reservation model. Add re-pathing. |
| Auto-attack | Pitfall 6 (attacking dead units), Pitfall 10 (aggro range) | Check HP <= 0 in target selection. Add separate aggro range. |
| Fog of war visualization | Pitfall 5 (missing visibility data), Pitfall 9 (interpolation), Pitfall 13 (texture quality) | Extend protocol with visibility grid. Add fog transition to interpolator. Use linear-filtered texture. |
| Death animations | Pitfall 3 (InstancedMesh remount), Pitfall 8 (despawn timing) | Pre-allocate max instance count. Handle animations client-side only. |
| Selection circles | Pitfall 7 (z-fighting), Pitfall 11 (draw calls) | Use polygonOffset. Use team-grouped InstancedMesh. |
| Collision + chase interaction | Pitfall 12 (chase can't reach target) | Pathfind to in-range tile, not target tile. |

## Ordering Recommendation

Based on pitfall dependencies:

1. **Unit collision first** -- Pitfalls 1, 2, 4, 12 are the most architecturally impactful and affect every other feature. Getting the occupancy model wrong requires a rewrite.
2. **Auto-attack second** -- Depends on collision (units need to stop and engage). Pitfall 6 is a quick fix but important for combat feel.
3. **Death animations third** -- Depends on understanding the InstancedMesh pooling pattern (Pitfall 3). The client-side approach (Pitfall 8) makes this independent of simulation changes.
4. **Fog visualization fourth** -- Requires protocol changes (Pitfall 5) which are independent of the other features. Can be done in parallel with death animations.
5. **Selection circles last** -- Purely visual, no simulation impact, smallest pitfall set.

## Sources

- Direct codebase analysis: `movement_system`, `combat_system`, `death_system`, `fog_system`, `chase_target_system`, `Units.tsx`, `Interpolator.ts`, `gameStore.ts`, `observation.rs`, `visibility.rs`
- [RTS Movement and Collision - GameDev.net](https://www.gamedev.net/forums/topic/504958-collision-detection-collision-avoidance-for-rts-games/4293386/)
- [Group Movement in RTS - Research](https://marclafr.github.io/Research-Group-Movement-RTS-/)
- [Deterministic RTS Collision - HORU](https://www.moddb.com/games/horu/videos/deterministic-networked-rts-movement-and-collision)
- [LockstepRTSEngine - GitHub](https://github.com/mrdav30/LockstepRTSEngine)
- [InstancedMesh High Count Discussion - R3F](https://github.com/pmndrs/react-three-fiber/discussions/416)
- [InstancedMesh Remount Issue - R3F](https://github.com/pmndrs/react-three-fiber/issues/571)
- [Troubleshooting InstancedMesh - Medium](https://medium.com/@leannewerner/troubleshooting-instancedmesh-in-three-js-65e68b0a9753)
- [Fog of War Visualization - Medium](https://medium.com/@travnick/fog-of-war-282c8335a355)
- [Selection Circles in RTS - GameDev.net](https://gamedev.net/forums/topic/547589-rts-style-unit-selection-marker/4527552/)
- [Bevy Determinism with Rapier - GitHub Issue](https://github.com/dimforge/bevy_rapier/issues/79)
- [Bevy Fixed Timestep](https://bevy-cheatbook.github.io/fundamentals/fixed-timestep.html)
