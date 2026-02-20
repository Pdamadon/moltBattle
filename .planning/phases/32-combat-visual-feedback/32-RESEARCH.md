# Phase 32: Combat Visual Feedback - Research

**Researched:** 2026-02-20
**Domain:** 3D visual effects for RTS combat (R3F / Three.js particle systems, camera effects, event-driven VFX)
**Confidence:** MEDIUM (wawa-vfx v1.0 is the main risk; all other patterns are well-established)

## Summary

This phase adds visual feedback for the four core combat events: unit death, building destruction, attack visualization, and screen shake. The viewer currently has zero combat VFX -- units silently change to `alive: false` (rendered gray), buildings disappear between snapshots, and attacks are invisible.

The technical challenge has two layers: (1) an **event pipeline** to detect combat happenings and (2) a **VFX rendering layer** to visualize them. The event pipeline requires wiring `EventSnapshot` data from the server/replay into a Zustand store that VFX components can subscribe to. The VFX layer uses `wawa-vfx` for GPU-instanced particles (death bursts, debris), Three.js geometry for attack lines, and drei's `CameraShake` for screen shake.

A critical finding: the viewer currently **ignores** the `events` field from `ObserveMessage` entirely. Both `gameStore.updateFromObservation()` and `ReplayPlayer.feedSnapshot()` discard events. This must be fixed first, as all four requirements depend on event-driven triggers.

**Primary recommendation:** Build an event store layer first (consume events from both live WebSocket and replay paths), then implement VFX components that subscribe to that store. Use wawa-vfx for particle effects (death bursts, debris), simple Three.js line geometry for attack trails, and drei CameraShake for screen shake.

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| wawa-vfx | ^1.0.14 | GPU-instanced particle system for death/debris/explosion effects | R3F-native, declarative VFXParticles + VFXEmitter components, GPU instanced rendering, imperative emit API via useVFX hook |
| @react-three/drei | ^10.0.0 (installed) | CameraShake component for screen shake | Already in project, official pmndrs ecosystem, provides ShakeController ref API |
| @react-three/postprocessing | ^3.0.4 (installed) | Bloom makes emissive VFX particles glow | Already in EffectComposer pipeline, luminanceThreshold=1 selectively blooms emissive materials |
| zustand | ^5.0.2 (installed) | Event store for VFX triggers | Already the state management solution in the project |
| three | ^0.171.0 (installed) | Line geometry for attack visualization | Already installed, LineSegments/BufferGeometry for attack trails |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| three-custom-shader-material | ^6.4.0 (installed) | Custom shader effects on meshes if needed | Only if basic emissive flash on death is insufficient |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| wawa-vfx particles | Custom THREE.Points + useFrame | Full control but must hand-roll particle lifecycle, easing, GPU instancing. wawa-vfx handles this. Fallback option if wawa-vfx v1.0 has issues. |
| wawa-vfx particles | three.quarks | Feature-rich but not R3F-native, heavier API surface, less declarative |
| drei CameraShake | Custom useFrame camera offset | More control but must hand-roll decay, frequency oscillation. CameraShake is battle-tested. |
| Three.js LineSegments | wawa-vfx stretchBillboard trails | Prettier but more GPU cost per attack line. LineSegments is simpler and sufficient for attack visualization. |

**Installation:**
```bash
cd viewer && npm install wawa-vfx
```

## Architecture Patterns

### Recommended Component Structure

```
viewer/src/
├── store/
│   ├── gameStore.ts        # (MODIFY) Add events to state, wire into updateFromObservation
│   └── vfxStore.ts         # (NEW) Combat event queue for VFX triggers
├── components/
│   ├── CombatVFX.tsx       # (NEW) Top-level VFX container: VFXParticles instances + CameraShake
│   ├── DeathEffects.tsx    # (NEW) Subscribes to unit_died events, emits death particles
│   ├── DestructionEffects.tsx # (NEW) Subscribes to building_destroyed events, emits debris
│   ├── AttackLines.tsx     # (NEW) Subscribes to unit positions + attack state, draws attack trails
│   └── Battlefield.tsx     # (MODIFY) Add <CombatVFX /> child
├── systems/
│   ├── ReplayPlayer.ts     # (MODIFY) Wire events from replay snapshots into store
│   └── WebSocketClient.ts  # (NO CHANGE - events already arrive, just unused)
└── types/
    └── protocol.ts         # (POSSIBLY MODIFY) Ensure EventSnapshot.data is properly typed for viewer use
```

### Pattern 1: VFX Event Store (Zustand)

**What:** A dedicated Zustand store that buffers combat events for VFX consumption. Events are pushed in by gameStore/replayPlayer, consumed and cleared by VFX components each frame.

**When to use:** All four VFX requirements need event-driven triggers.

**Why not just use gameStore:** VFX events are transient (fire-and-forget) while gameStore holds persistent state. Mixing them would cause unnecessary re-renders of non-VFX components.

```typescript
// viewer/src/store/vfxStore.ts
import { create } from 'zustand';

interface VFXEvent {
  type: 'unit_died' | 'building_destroyed' | 'attack';
  tick: number;
  position: [number, number, number]; // world position
  data: Record<string, unknown>; // event-specific data
}

interface VFXStore {
  pendingEvents: VFXEvent[];
  pushEvents: (events: VFXEvent[]) => void;
  consumeEvents: () => VFXEvent[];
}

export const useVFXStore = create<VFXStore>((set, get) => ({
  pendingEvents: [],
  pushEvents: (events) => set((s) => ({
    pendingEvents: [...s.pendingEvents, ...events],
  })),
  consumeEvents: () => {
    const events = get().pendingEvents;
    set({ pendingEvents: [] });
    return events;
  },
}));
```

### Pattern 2: State-Diff Detection for Unit Death

**What:** Compare previous unit alive status with current to detect deaths, since dead units remain in the snapshot with `alive: false`.

**When to use:** For detecting unit death without relying on events (fallback for replay mode where events may be empty in older replays).

```typescript
// In gameStore.updateFromObservation or a middleware:
const prevUnits = get().units;
const newUnits = /* indexed from obs.units */;

// Detect newly dead units
for (const [key, unit] of Object.entries(newUnits)) {
  const prev = prevUnits[key];
  if (prev && prev.alive && !unit.alive) {
    // Unit just died! Push VFX event at interpolated position
    vfxStore.getState().pushEvents([{
      type: 'unit_died',
      tick: obs.tick,
      position: [unit.x, 0.25, unit.y],
      data: { unitType: unit.unit_type, team: unit.unit_id.team },
    }]);
  }
}
```

### Pattern 3: wawa-vfx Imperative Emit for One-Shot Bursts

**What:** Use the `useVFX` hook's `emit()` function to programmatically burst particles at specific world positions when events occur.

**When to use:** Death explosions, building debris -- any one-shot particle effect triggered by a game event.

```typescript
import { useVFX } from 'wawa-vfx';

function DeathEffects() {
  const emit = useVFX((s) => s.emit);
  const consumeEvents = useVFXStore((s) => s.consumeEvents);

  useFrame(() => {
    const events = consumeEvents();
    for (const evt of events) {
      if (evt.type === 'unit_died') {
        emit('deathParticles', 8, () => ({
          position: evt.position,
          direction: [
            (Math.random() - 0.5) * 2,
            Math.random() * 2 + 1,   // upward bias
            (Math.random() - 0.5) * 2,
          ],
          speed: [1, 3],
          lifetime: [0.3, 0.8],
          size: [0.1, 0.3],
          colorStart: evt.data.team === 0 ? '#3b82f6' : '#ef4444', // team color
          colorEnd: '#333333',
        }));
      }
    }
  });

  return null; // Rendering handled by VFXParticles
}
```

### Pattern 4: Attack Lines via BufferGeometry

**What:** Use `THREE.LineSegments` with a `BufferGeometry` to draw lines between attackers and their targets. Updated each frame from interpolated positions.

**When to use:** VFXC-03 attack visualization. Simpler and cheaper than particle trails for showing who is attacking whom.

```typescript
function AttackLines() {
  const linesRef = useRef<THREE.LineSegments>(null);
  const units = useGameStore((s) => s.units);

  useFrame(() => {
    if (!linesRef.current) return;
    const positions = interpolationBuffer.getInterpolatedPositions();
    // Build line pairs from units with attack cooldown > 0 to their targets
    // Update BufferGeometry positions attribute
  });

  return (
    <lineSegments ref={linesRef}>
      <bufferGeometry />
      <lineBasicMaterial color="#ff6600" transparent opacity={0.6} />
    </lineSegments>
  );
}
```

### Pattern 5: CameraShake via Ref for On-Demand Shake

**What:** Use drei's `CameraShake` with a ref to the ShakeController. Set intensity to 0 normally, spike it on large combat events, let decay bring it back to 0.

**When to use:** VFXC-04 screen shake on building destruction or siege tank fire.

```typescript
import { CameraShake } from '@react-three/drei';

function CombatVFX() {
  const shakeRef = useRef<ShakeController>(null);

  // In useFrame or event handler:
  // shakeRef.current?.setIntensity(1.0); // triggers shake, decay brings it back to 0

  return (
    <CameraShake
      ref={shakeRef}
      maxYaw={0.02}
      maxPitch={0.02}
      maxRoll={0.01}
      yawFrequency={8}
      pitchFrequency={8}
      rollFrequency={4}
      intensity={0}
      decay
      decayRate={0.65}
    />
  );
}
```

### Anti-Patterns to Avoid

- **Creating React elements per VFX event:** Do NOT mount/unmount components for each death or explosion. Use imperative particle emission via `useVFX.emit()` instead. React component churn kills performance.
- **Particle overdraw without budget:** Do NOT allow unbounded particle counts. Cap at 500 total active particles across all VFX systems. Use additive blending (order-independent, no sort needed).
- **Blocking the render loop with event processing:** Do NOT do expensive event filtering in `useFrame`. Pre-process events into the VFX store on receipt, consume cheaply per frame.
- **Ignoring interpolated positions for VFX placement:** Do NOT use raw snapshot positions for attack lines or death effects. Use `interpolationBuffer.getInterpolatedPositions()` for smooth 60fps positioning.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| GPU particle lifecycle (spawn, age, fade, die) | Custom InstancedMesh + useFrame particle pool | wawa-vfx VFXParticles | Handles GPU instancing, easing functions (42 built-in), lifetime management, fade curves. ~200 LOC saved per effect. |
| Camera shake oscillation + decay | Custom sine wave in useFrame | drei CameraShake | Handles frequency, decay rate, multi-axis oscillation, OrbitControls integration. |
| Smooth entity positions for VFX | Raw snapshot x/y coordinates | interpolationBuffer.getInterpolatedPositions() | Already handles 150ms render delay, linear interpolation between snapshots. |
| Event deduplication between ticks | Custom event ID tracking | VFX store consume-and-clear pattern | One consumer drains events per frame, no duplicates possible. |

**Key insight:** The particle lifecycle problem (spawn N particles at position, animate size/opacity/color over lifetime, remove when dead) is exactly what wawa-vfx solves. Building this from scratch with InstancedMesh + useFrame is a common trap -- it works for a demo but breaks down when you need easing, color gradients, gravity, and GPU efficiency.

## Common Pitfalls

### Pitfall 1: Events Not Reaching the Viewer

**What goes wrong:** The viewer currently **discards** all events. `gameStore.updateFromObservation()` ignores `obs.events`. `ReplayPlayer.feedSnapshot()` hardcodes `events: []`.
**Why it happens:** Events were added to the protocol for agents (LOD1 filtering), but the viewer was never wired to consume them.
**How to avoid:** This is the FIRST task. Wire events into the store before building any VFX components. For replay mode, the export format includes events per snapshot (verified in `export.rs` lines 284-296), but `ReplayPlayer.ts` currently drops them.
**Warning signs:** VFX components mount but never fire. Check browser console for event counts.

### Pitfall 2: Detecting Deaths from State Diff vs Events

**What goes wrong:** Relying solely on `unit_died` events fails for replay mode (older replays have no events) and may miss events due to fog-of-war filtering.
**Why it happens:** Events are fog-filtered in live mode (own team sees own deaths, enemy deaths only if visible). But the `units` array always includes dead own-team units with `alive: false`.
**How to avoid:** Use a **dual strategy**: prefer events when available (they include `killer_id` for attribution), but also diff `alive` state between snapshots as a reliable fallback. For buildings, `building_destroyed` events include `position` which is needed for debris placement.
**Warning signs:** Deaths visible in one mode (live) but not the other (replay).

### Pitfall 3: Particle Overdraw Tanking Frame Rate

**What goes wrong:** 20+ simultaneous death explosions during a big engagement spawn 200+ transparent particles. Without budget limits, overdraw causes GPU fragment shader bottleneck.
**Why it happens:** Transparent particles need alpha blending which is expensive per-pixel when many overlap.
**How to avoid:** Hard cap of 500 total active particles. Use additive blending (`THREE.AdditiveBlending`) which is order-independent (no depth sort). Keep particle lifetimes short (0.3-0.8s for death puffs). Use wawa-vfx `nbParticles` setting to enforce the GPU buffer limit.
**Warning signs:** Frame rate drops below 30fps during large battles. Profile with Chrome DevTools Performance tab.

### Pitfall 4: CameraShake Fighting OrbitControls

**What goes wrong:** CameraShake rotates the camera, but OrbitControls tries to maintain its target orientation, causing jitter or the shake being immediately dampened.
**Why it happens:** Both systems modify camera rotation. Without `makeDefault` on OrbitControls, CameraShake can't integrate properly.
**How to avoid:** Set `makeDefault` prop on OrbitControls in `Viewer.tsx`. This lets CameraShake know about the controls and work with them, not against them.
**Warning signs:** Shake effect is barely visible or causes camera to jump.

### Pitfall 5: Attack Lines Between Wrong Entities

**What goes wrong:** Drawing attack lines requires knowing who is attacking whom. The viewer doesn't currently track attack targets.
**Why it happens:** `UnitSnapshot` includes `alive`, `hp`, `x`, `y` but NOT `attack_target` or `current_target`. The `activity` field shows "attacking" but not the target.
**How to avoid:** Two approaches: (1) Use `DamageDealt` events from LOD0 (but these are filtered out at LOD1 for the viewer). (2) Infer attacks from HP deltas between snapshots -- if unit B's HP dropped and unit A is "attacking" within range, draw a line. (3) Add `attack_target` to `UnitSnapshot` in the Rust protocol. Option (3) is cleanest but requires server changes. Option (2) is a heuristic. For MVP, option (2) or skipping attack lines for v1 and focusing on death/destruction/shake.
**Warning signs:** Lines drawn to wrong targets or no lines at all.

### Pitfall 6: VFX Emitter Position in World Space

**What goes wrong:** wawa-vfx emitters emit particles in their local coordinate space. If the emitter is at (0,0,0), particles appear at the origin, not at the death location.
**Why it happens:** Misunderstanding of emit position API. The `position` parameter in the emit callback sets particle position relative to the VFXParticles component's transform.
**How to avoid:** Place the `<VFXParticles>` at world origin (0,0,0) and pass absolute world positions in the emit callback's `position` array. Alternatively, use `emitAtPos()` if available in the ref API.
**Warning signs:** All particles appear at center of map instead of at entity positions.

## Code Examples

### Example 1: VFX Event Store Setup

```typescript
// viewer/src/store/vfxStore.ts
import { create } from 'zustand';

export interface CombatVFXEvent {
  type: 'unit_died' | 'building_destroyed';
  tick: number;
  position: [number, number, number];
  team: number;
  entityType: string; // unit_type or building_type
}

interface VFXStoreState {
  pendingEvents: CombatVFXEvent[];
  pushEvents: (events: CombatVFXEvent[]) => void;
  drainEvents: () => CombatVFXEvent[];
}

export const useVFXStore = create<VFXStoreState>((set, get) => ({
  pendingEvents: [],
  pushEvents: (events) =>
    set((s) => ({ pendingEvents: [...s.pendingEvents, ...events] })),
  drainEvents: () => {
    const events = get().pendingEvents;
    if (events.length > 0) set({ pendingEvents: [] });
    return events;
  },
}));
```

### Example 2: Wiring Events from gameStore

```typescript
// In gameStore.updateFromObservation, AFTER updating units:
// State-diff approach for death detection
const prevUnits = get().units;
const deathEvents: CombatVFXEvent[] = [];

for (const unit of obs.units) {
  const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
  const prev = prevUnits[key];
  if (prev && prev.alive && !unit.alive) {
    deathEvents.push({
      type: 'unit_died',
      tick: obs.tick,
      position: [unit.x, 0.25, unit.y],
      team: unit.unit_id.team,
      entityType: unit.unit_type,
    });
  }
}

// Also process building_destroyed events from obs.events
for (const evt of obs.events) {
  if (evt.event_type === 'building_destroyed') {
    const data = evt.data as { position?: [number, number]; team?: number; building_type?: string };
    if (data.position) {
      deathEvents.push({
        type: 'building_destroyed',
        tick: obs.tick,
        position: [data.position[0], 0.5, data.position[1]],
        team: data.team ?? 0,
        entityType: data.building_type ?? 'Unknown',
      });
    }
  }
}

if (deathEvents.length > 0) {
  useVFXStore.getState().pushEvents(deathEvents);
}
```

### Example 3: Death Particles with wawa-vfx

```typescript
// viewer/src/components/DeathEffects.tsx
import { useFrame } from '@react-three/fiber';
import { useVFX, VFXParticles } from 'wawa-vfx';
import { useVFXStore } from '../store/vfxStore';

const TEAM_COLORS = {
  0: '#3b82f6', // Blue
  1: '#ef4444', // Red
};

export default function DeathEffects() {
  const emit = useVFX((s) => s.emit);
  const drainEvents = useVFXStore((s) => s.drainEvents);

  useFrame(() => {
    const events = drainEvents();
    for (const evt of events) {
      if (evt.type === 'unit_died') {
        const teamColor = TEAM_COLORS[evt.team as 0 | 1] || '#ffffff';
        emit('deathBurst', 8, () => ({
          position: evt.position,
          direction: [
            (Math.random() - 0.5) * 2,
            Math.random() * 2 + 0.5,
            (Math.random() - 0.5) * 2,
          ],
          speed: [1, 3],
          lifetime: [0.3, 0.7],
          size: [0.08, 0.2],
          colorStart: teamColor,
          colorEnd: '#222222',
        }));
      }
    }
  });

  return (
    <VFXParticles
      name="deathBurst"
      settings={{
        nbParticles: 200,
        gravity: [0, -3, 0],
        fadeOpacity: [1, 0],
        fadeSize: [1, 0.5],
        intensity: 2.5, // Above Bloom threshold for glow
        renderMode: 'billboard',
      }}
    />
  );
}
```

### Example 4: CameraShake on Building Destruction

```typescript
// Inside CombatVFX component
import { CameraShake } from '@react-three/drei';

// In useFrame:
for (const evt of events) {
  if (evt.type === 'building_destroyed') {
    shakeRef.current?.setIntensity(0.8);
  }
}

// In JSX:
<CameraShake
  ref={shakeRef}
  maxYaw={0.03}
  maxPitch={0.03}
  maxRoll={0.015}
  yawFrequency={10}
  pitchFrequency={10}
  rollFrequency={6}
  intensity={0}
  decay
  decayRate={0.65}
/>
```

### Example 5: Attack Lines (Approach 2 - HP Delta Heuristic)

```typescript
// viewer/src/components/AttackLines.tsx
import { useRef, useMemo } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { useGameStore } from '../store/gameStore';
import { interpolationBuffer } from '../systems/Interpolator';

const MAX_LINES = 100;

export default function AttackLines() {
  const linesRef = useRef<THREE.LineSegments>(null);
  const prevHpRef = useRef<Map<string, number>>(new Map());

  // Pre-allocate position buffer for MAX_LINES line segments (2 vertices each)
  const positionsBuffer = useMemo(
    () => new Float32Array(MAX_LINES * 2 * 3),
    []
  );

  const units = useGameStore((s) => s.units);

  useFrame(() => {
    if (!linesRef.current) return;
    const positions = interpolationBuffer.getInterpolatedPositions();

    // Find units that are attacking (activity === 'attacking') and units that lost HP
    const attackers: string[] = [];
    const damaged: Map<string, { pos: { x: number; y: number }; team: number }> = new Map();

    for (const [key, unit] of Object.entries(units)) {
      if (!unit.alive) continue;
      // Build attacker list and damaged list
      // ... (heuristic matching logic)
    }

    // Update buffer geometry
    const geo = linesRef.current.geometry;
    const attr = geo.getAttribute('position') as THREE.BufferAttribute;
    // ... set positions for line pairs, update drawRange
  });

  return (
    <lineSegments ref={linesRef}>
      <bufferGeometry>
        <bufferAttribute
          attach="attributes-position"
          array={positionsBuffer}
          count={MAX_LINES * 2}
          itemSize={3}
        />
      </bufferGeometry>
      <lineBasicMaterial
        color="#ff8800"
        transparent
        opacity={0.5}
        blending={THREE.AdditiveBlending}
        depthWrite={false}
      />
    </lineSegments>
  );
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| CPU particle pools (THREE.Points + manual update) | GPU-instanced particles (wawa-vfx, three.quarks) | 2025-2026 | 10x particle budget, no CPU bottleneck for lifecycle management |
| Per-particle React component | Imperative emit API (useVFX hook) | wawa-vfx v1.0 (Feb 2026) | Avoids React reconciliation overhead for transient effects |
| Custom camera shake via useFrame | drei CameraShake component | drei 10.x | Built-in decay, multi-axis, OrbitControls integration |

**Deprecated/outdated:**
- **three-nebula:** Unmaintained, CPU-based, not R3F-native. Use wawa-vfx instead.
- **Manual InstancedMesh particle pools:** Still works but wawa-vfx wraps this pattern with lifecycle/easing/GPU management.

## Event Pipeline Deep Dive

### Available Events (Server-Side, LOD1 filtered for viewer)

| Event Type String | Rust Enum | Data Fields | Relevant For |
|-------------------|-----------|-------------|--------------|
| `unit_died` | `UnitDied` | `unit_id: {team, index}, killer_id: Option<{team, index}>` | VFXC-01 death effect |
| `building_destroyed` | `BuildingDestroyed` | `building_id, building_type, team, position: (x, y)` | VFXC-02 destruction effect, VFXC-04 screen shake |
| `unit_under_attack` | `UnitUnderAttack` | `unit_id, attacker_id, pos: (x, y)` | VFXC-03 attack visualization |
| `building_under_attack` | `BuildingUnderAttack` | `building_id, attacker_id, pos: (x, y)` | VFXC-03 attack visualization |

### NOT Available at LOD1 (filtered out)

| Event | LOD Level | Note |
|-------|-----------|------|
| `DamageDealt` | LOD0 | Would be ideal for attack lines but not sent to viewer |
| `ProjectileFired` | LOD0 | Same -- would be perfect but filtered |
| `UnitMoved` | LOD0 | Position tracking already handled by snapshot interpolation |
| `SplashDamage` | LOD0 | Could trigger area explosion VFX if promoted to LOD1 |

### Event Data Path: Live WebSocket

```
Rust combat system -> EventLog.emit() -> build_observation() [LOD1 filter + fog filter]
-> ServerMessage::Observe { events: Vec<EventSnapshot> }
-> WebSocket JSON -> viewer WebSocketClient.onmessage
-> gameStore.updateFromObservation(msg)  // <-- CURRENTLY IGNORES obs.events
```

### Event Data Path: Replay

```
Rust simulation -> EventLog -> serialize_world_state() -> WorldStateData.events (ALL events)
-> replay binary -> export.rs -> JSON ExportSnapshot.events (ALL events, tick-filtered)
-> ReplayPlayer.loadFromUrl/File -> feedSnapshot() // <-- CURRENTLY HARDCODES events: []
```

### Key Insight: Dual Detection Strategy

Events provide rich data (killer_id, building_type, position) but may be unavailable in older replays. State diffing (comparing `alive` status between snapshots) is always reliable. Use events as primary, state diff as fallback.

For building destruction, events are essential since buildings completely disappear from the snapshot when destroyed (unlike units which remain with `alive: false`). The `building_destroyed` event provides the position where the building was.

## Open Questions

1. **Attack target data in UnitSnapshot**
   - What we know: `UnitSnapshot` has `activity: "attacking"` but no `attack_target_id` field. `unit_under_attack` events include `attacker_id` but only fire once (not continuously).
   - What's unclear: Whether the HP-delta heuristic is reliable enough for continuous attack line drawing, or whether `attack_target` should be added to the protocol.
   - Recommendation: For MVP, use `unit_under_attack` / `building_under_attack` events to trigger brief flash-lines (0.2s duration) rather than continuous lines. This avoids the target-matching problem entirely. Future phases can add continuous lines if `attack_target` is added to UnitSnapshot.

2. **wawa-vfx emit API exactness**
   - What we know: The `useVFX` hook provides an `emit(name, count, callback)` function. The callback returns particle properties. The library also has `VFXEmitterRef` with `emitAtPos()`.
   - What's unclear: The exact TypeScript signature of the callback return type, whether `emitAtPos` takes world coordinates directly, and edge cases with React Strict Mode double-mounting.
   - Recommendation: Install wawa-vfx first and inspect its TypeScript types directly from `node_modules/wawa-vfx/dist`. Write a minimal prototype component before building the full VFX system.

3. **Building destruction position for debris**
   - What we know: `building_destroyed` events include `position: (x, y)` as grid coordinates. Buildings have known footprints (BUILDING_FOOTPRINTS) and heights (BUILDING_HEIGHTS).
   - What's unclear: Whether the building is still in the `buildings` state when the destroyed event arrives (likely not -- it disappears from the snapshot in the same tick).
   - Recommendation: Use the event's `position` field + BUILDING_FOOTPRINTS/HEIGHTS lookups to compute debris center point. Do not rely on the building still being in the store.

4. **Replay event availability in existing replay files**
   - What we know: The export code (export.rs) correctly serializes events from WorldStateData into the JSON. The snapshot.rs serializer captures all events from EventLog.
   - What's unclear: Whether the EventLog is actually populated during replay recording (the binary replay snapshots). The existing `.mbreplay` files and `latest_match.json` appear to be from older v1.0 format with no events field.
   - Recommendation: Generate a fresh replay export with the current codebase to verify events are present. If not, the state-diff fallback handles death detection. Building destruction detection in replay mode may require comparing building lists between snapshots.

## Sources

### Primary (HIGH confidence)
- Codebase inspection: `src/types/event.rs` -- All 20+ GameEvent variants, LOD levels verified
- Codebase inspection: `src/server/observation.rs` -- Event fog filtering, EventSnapshot construction
- Codebase inspection: `src/server/protocol.rs` -- EventSnapshot struct (tick, event_type, data JSON)
- Codebase inspection: `src/cli/export.rs` -- Replay JSON includes events per snapshot
- Codebase inspection: `viewer/src/store/gameStore.ts` -- Confirmed events field is ignored
- Codebase inspection: `viewer/src/systems/ReplayPlayer.ts` -- Confirmed events hardcoded to []
- Codebase inspection: `viewer/src/components/Viewer.tsx` -- EffectComposer pipeline (Bloom + SSAO + ToneMapping)
- Codebase inspection: `viewer/src/components/Units.tsx` -- InstancedMesh pattern, dead units rendered gray
- drei docs: CameraShake component API (maxYaw, maxPitch, maxRoll, decay, decayRate, ShakeController ref)

### Secondary (MEDIUM confidence)
- [wawa-vfx blog announcement](https://wawasensei.dev/blog/wawa-vfx-open-source-particle-system-for-react-three-fiber-projects) -- VFXParticles/VFXEmitter components, settings, renderMode
- [wawa-vfx npm](https://www.npmjs.com/package/wawa-vfx) -- v1.0.14, deps, basic usage
- [wawa-vfx GitHub](https://github.com/wass08/wawa-vfx) -- Architecture, GPU instancing approach
- [CameraShake drei docs](https://drei.docs.pmnd.rs/staging/camera-shake) -- Props, ShakeController API, OrbitControls integration
- Prior project research: `.planning/research/STACK.md` -- wawa-vfx comparison table, particle budget analysis

### Tertiary (LOW confidence)
- WebSearch results for `useVFX emit callback` -- emit function signature inferred from multiple sources but not verified against actual TypeScript types in node_modules
- wawa-vfx tutorial examples (code not directly visible, inferred from descriptions)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- All libraries either already installed or pre-approved in STATE.md. Only wawa-vfx is new.
- Architecture: HIGH -- Event pipeline fully traced through Rust server to viewer. Component patterns follow existing codebase conventions.
- Event pipeline: HIGH -- Both live and replay paths verified at code level. The "events are ignored" finding is definitive.
- wawa-vfx API: MEDIUM -- Core architecture sound (GPU instanced, R3F-native) but exact TypeScript API needs verification from installed package.
- Pitfalls: HIGH -- Each pitfall verified against codebase patterns. CameraShake + OrbitControls interaction documented by drei.

**Research date:** 2026-02-20
**Valid until:** 2026-03-20 (30 days -- stack is stable, wawa-vfx may have minor releases)
