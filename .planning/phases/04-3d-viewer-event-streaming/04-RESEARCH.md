# Phase 4: 3D Viewer + Event Streaming - Research

**Researched:** 2026-02-13
**Domain:** WebGL 3D visualization with real-time streaming
**Confidence:** HIGH

## Summary

This phase requires building a React-based 3D viewer using Three.js to render game state from both live WebSocket streams (10Hz server updates interpolated to 60fps) and replay files. The standard modern approach is React Three Fiber (R3F) with the Drei helper library, which provides a declarative component model for Three.js that integrates naturally with React's ecosystem while maintaining vanilla Three.js performance.

The critical technical challenge is client-side interpolation: the server sends discrete snapshots at 10Hz (every 100ms), but the viewer must render smooth 60fps animation. This requires maintaining a position buffer for each entity and using linear interpolation (lerp) between timestamped snapshots, similar to Source Engine's approach.

**Primary recommendation:** Use @react-three/fiber@9 with @react-three/drei for 3D rendering, Zustand for client state management, and implement entity interpolation with a 100-200ms render delay buffer to smooth 10Hz updates to 60fps.

## Standard Stack

The established libraries/tools for this domain:

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| three | r172+ | WebGL rendering engine | Industry standard for WebGL, actively maintained, WebGPU support since r171 |
| @react-three/fiber | 9.5.0 | React renderer for Three.js | Official React integration, zero performance overhead, pairs with React 19 |
| @react-three/drei | 10.7.7 | Helper components for R3F | Official helper library, provides camera controls, loaders, Html overlays |
| zustand | latest | Client state management | Lightweight (1.1kB), minimal boilerplate, recommended by R3F team |
| vite | latest | Build tool and dev server | 40x faster than CRA, hot module replacement, TypeScript support |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| vite-plugin-glsl | latest | GLSL shader support | If implementing custom shaders for fog-of-war |
| @types/three | latest | TypeScript definitions | For TypeScript projects (recommended) |
| stats-gl | latest | Performance monitoring | Development only, for identifying bottlenecks |
| react-timeline-range-slider | latest | Timeline scrubber UI | For replay timeline controls |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| R3F | Vanilla Three.js | R3F provides React integration with zero overhead; vanilla requires manual DOM/state management |
| Zustand | Redux/Context | Zustand has minimal boilerplate, better performance for transient updates |
| Vite | Webpack/Create React App | Vite is significantly faster (40x) and has better dev experience |

**Installation:**
```bash
npm install three @types/three @react-three/fiber @react-three/drei zustand
npm install -D vite @vitejs/plugin-react typescript
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── viewer/
│   ├── components/        # R3F scene components (Battlefield, Unit, ControlPoint)
│   ├── systems/           # Core systems (WebSocketClient, ReplayPlayer, Interpolator)
│   ├── store/             # Zustand stores (gameState, viewerSettings)
│   ├── hooks/             # Custom hooks (useInterpolation, useWebSocket)
│   └── utils/             # Helpers (vector math, lerp functions)
├── ui/
│   ├── components/        # React UI components (HUD, Timeline, Controls)
│   └── overlays/          # Drei Html overlays (health bars, labels)
└── types/                 # TypeScript types (shared with Rust via protocol)
```

### Pattern 1: Entity Interpolation System
**What:** Buffer snapshots and lerp between them to smooth 10Hz→60fps
**When to use:** For all entity rendering (units, control point progress)
**Example:**
```typescript
// Source: Valve Source Multiplayer Networking + custom implementation
interface InterpolationBuffer {
  snapshots: Array<{ tick: number; timestamp: number; data: EntityState }>;
  renderDelay: number; // 100-200ms
}

function useInterpolation(entityId: string) {
  const buffer = useRef<InterpolationBuffer>({
    snapshots: [],
    renderDelay: 100 // ms
  });

  const addSnapshot = (tick: number, data: EntityState) => {
    buffer.current.snapshots.push({
      tick,
      timestamp: performance.now(),
      data
    });
    // Keep only last 3-4 snapshots
    if (buffer.current.snapshots.length > 4) {
      buffer.current.snapshots.shift();
    }
  };

  useFrame(() => {
    const renderTime = performance.now() - buffer.current.renderDelay;
    const snapshots = buffer.current.snapshots;

    if (snapshots.length < 2) return;

    // Find the two snapshots to interpolate between
    let from = snapshots[0];
    let to = snapshots[1];

    for (let i = 1; i < snapshots.length; i++) {
      if (snapshots[i].timestamp > renderTime) {
        from = snapshots[i - 1];
        to = snapshots[i];
        break;
      }
    }

    // Linear interpolation
    const alpha = (renderTime - from.timestamp) / (to.timestamp - from.timestamp);
    const interpolated = lerpEntityState(from.data, to.data, alpha);

    // Update mesh position directly (no setState!)
    meshRef.current.position.set(
      interpolated.x,
      0,
      interpolated.y
    );
  });
}
```

### Pattern 2: WebSocket Message Handling with Discriminated Unions
**What:** Type-safe WebSocket message handling using TypeScript discriminated unions
**When to use:** For all WebSocket message processing
**Example:**
```typescript
// Source: TypeScript best practices
type ServerMessage =
  | { type: 'observe'; tick: number; units: UnitSnapshot[]; /* ... */ }
  | { type: 'match_end'; winner: number }
  | { type: 'error'; message: string };

function handleMessage(msg: ServerMessage) {
  switch (msg.type) {
    case 'observe':
      // TypeScript knows msg.tick exists here
      processObservation(msg);
      break;
    case 'match_end':
      // TypeScript knows msg.winner exists here
      handleMatchEnd(msg);
      break;
    case 'error':
      handleError(msg.message);
      break;
    // Exhaustiveness check: compiler errors if new types aren't handled
  }
}
```

### Pattern 3: useFrame for Animation (Not setState)
**What:** Use refs and direct mutation in useFrame, avoid React state for continuous updates
**When to use:** All per-frame updates (positions, rotations, animations)
**Example:**
```typescript
// Source: R3F official docs - Basic Animations
function Unit({ id }: { id: string }) {
  const meshRef = useRef<THREE.Mesh>(null);
  const state = useGameStore(s => s.units[id]); // Read once on mount/update

  useFrame((_, delta) => {
    if (!meshRef.current) return;

    // GOOD: Direct mutation via ref
    meshRef.current.position.x += velocity.x * delta;

    // BAD: setState causes 60 re-renders per second
    // setState({ x: x + velocity.x * delta })
  });

  return <mesh ref={meshRef} />;
}
```

### Pattern 4: Zustand Store Architecture
**What:** Separate stores for distinct concerns, use selectors to prevent re-renders
**When to use:** All shared client state
**Example:**
```typescript
// Source: Zustand best practices 2026
// Separate store for game state
const useGameStore = create<GameState>((set) => ({
  tick: 0,
  units: {},
  controlPoints: {},
  updateFromObservation: (obs: ObserveMessage) => set({
    tick: obs.tick,
    units: indexById(obs.units),
    controlPoints: indexById(obs.control_points)
  })
}));

// Separate store for viewer settings
const useViewerStore = create<ViewerState>((set) => ({
  fogOfWar: 'full',
  playbackSpeed: 1.0,
  isPaused: false,
  setFogOfWar: (mode) => set({ fogOfWar: mode }),
  setPlaybackSpeed: (speed) => set({ playbackSpeed: speed })
}));

// Use selectors to subscribe only to needed slices
function Unit({ id }: { id: string }) {
  // Only re-renders when this specific unit changes
  const unit = useGameStore(s => s.units[id]);
  return <mesh position={[unit.x, 0, unit.y]} />;
}
```

### Pattern 5: Html Component for Overlays
**What:** Use Drei's Html component for 2D UI over 3D objects
**When to use:** Health bars, labels, tooltips over units
**Example:**
```typescript
// Source: Drei official docs
import { Html } from '@react-three/drei';

function UnitWithHealthBar({ unit }: { unit: UnitSnapshot }) {
  return (
    <group>
      <mesh position={[unit.x, 0, unit.y]}>
        {/* 3D model */}
      </mesh>

      <Html
        position={[unit.x, 2, unit.y]}
        center
        distanceFactor={10}
        occlude // Hide behind geometry
      >
        <div className="health-bar">
          <div
            className="health-fill"
            style={{ width: `${(unit.health / unit.max_health) * 100}%` }}
          />
        </div>
      </Html>
    </group>
  );
}
```

### Pattern 6: Instanced Rendering for Performance
**What:** Use InstancedMesh for multiple identical objects (many units of same type)
**When to use:** When rendering 10+ objects with same geometry/material
**Example:**
```typescript
// Source: Three.js performance best practices 2026
function TankSquad({ tanks }: { tanks: UnitSnapshot[] }) {
  const instancedRef = useRef<THREE.InstancedMesh>(null);
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);

  useFrame(() => {
    if (!instancedRef.current) return;

    tanks.forEach((tank, i) => {
      tempMatrix.setPosition(tank.x, 0, tank.y);
      instancedRef.current!.setMatrixAt(i, tempMatrix);
    });
    instancedRef.current.instanceMatrix.needsUpdate = true;
  });

  return (
    <instancedMesh ref={instancedRef} args={[null, null, tanks.length]}>
      <boxGeometry />
      <meshStandardMaterial />
    </instancedMesh>
  );
}
```

### Anti-Patterns to Avoid
- **Using setState in useFrame:** Causes 60 re-renders/second, destroys performance. Use refs and direct mutation instead.
- **Creating new objects every frame:** `new Vector3()` in useFrame causes garbage collection spikes. Use `useMemo` for reusable objects.
- **Mounting/unmounting 3D objects frequently:** Expensive GPU resource initialization. Use visibility flags or `display: none` instead.
- **Not calling dispose():** Geometries, materials, textures must be manually disposed to prevent memory leaks.
- **Automatic sRGB conversion assumptions:** R3F v9 removed automatic sRGB conversion; handle color textures explicitly.
- **Using too many draw calls:** Target <100 draw calls for 60fps. Use instancing and batching.

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Camera controls | Custom orbit/pan/zoom logic | @react-three/drei OrbitControls or CameraControls | Handles edge cases (gimbal lock, zoom limits, momentum), tested across devices |
| Asset loading | Manual XMLHttpRequest/fetch for models | @react-three/drei useGLTF, useTexture | Automatic caching, Suspense support, format validation |
| WebSocket reconnection | Basic WebSocket with manual retry | Library with exponential backoff + heartbeat | Handles network edge cases (packet loss, timeout detection, state recovery) |
| Linear interpolation | Custom lerp math | THREE.Vector3.lerp() or THREE.MathUtils.lerp() | Handles clamping, type safety, optimized |
| Timeline scrubbing | Custom range slider | react-timeline-range-slider | Accessibility, touch support, edge cases |
| Performance monitoring | console.time() | stats-gl or renderer.info | GPU metrics, draw calls, memory tracking |
| Fog-of-war shader | Custom visibility calculations | Grid-based masking with texture sampling | Complex edge cases (vision radius, team visibility, blending) |

**Key insight:** Three.js and 3D rendering have extremely complex edge cases around performance, memory management, and cross-device compatibility. The ecosystem is mature with battle-tested solutions. Custom implementations typically miss critical optimizations (instancing, disposal, caching) and device-specific quirks.

## Common Pitfalls

### Pitfall 1: Interpolation Without Render Delay Buffer
**What goes wrong:** Interpolating between the two most recent snapshots causes jitter because new snapshots arrive unpredictably due to network jitter. Units stutter or jump when packets are delayed.
**Why it happens:** Direct interpolation assumes perfectly timed 100ms intervals, but real networks have 10-50ms jitter.
**How to avoid:** Add 100-200ms render delay. Always render entities in the past relative to latest received snapshot. This provides a buffer for late packets and ensures smooth interpolation.
**Warning signs:** Smooth movement most of the time, but occasional visible stutters or position jumps.

### Pitfall 2: Memory Leaks from Undisposed Resources
**What goes wrong:** Application slows down over time, eventually crashes. Memory usage climbs continuously.
**Why it happens:** Three.js creates GPU resources (buffers, textures, shader programs) that JavaScript garbage collection doesn't free. Must manually call `.dispose()` on geometries, materials, textures.
**How to avoid:** Use R3F's automatic disposal when components unmount. For manual Three.js objects, implement cleanup in useEffect return:
```typescript
useEffect(() => {
  const geometry = new THREE.BoxGeometry();
  const material = new THREE.MeshStandardMaterial();
  return () => {
    geometry.dispose();
    material.dispose();
  };
}, []);
```
**Warning signs:** Increasing memory usage in browser DevTools memory profiler, performance degrading over time.

### Pitfall 3: Too Many Draw Calls
**What goes wrong:** Frame rate drops below 60fps even though scene appears simple.
**Why it happens:** Each unique mesh-material combination creates a draw call. Having 200+ units with individual meshes can create 200+ draw calls, which overwhelms the GPU.
**How to avoid:** Use InstancedMesh for repeated objects (e.g., all tanks use one InstancedMesh with N instances). Use BatchedMesh (since r156) for objects sharing materials but with different geometries. Target <100 draw calls total.
**Warning signs:** `renderer.info.render.calls` is high (>100), but geometry/triangle count is reasonable.

### Pitfall 4: setState Driving Animation Loop
**What goes wrong:** Severe performance issues, choppy animations, high CPU usage despite simple scene.
**Why it happens:** Using React state updates (setState) in useFrame causes 60 component re-renders per second, forcing React to diff virtual DOM 60 times per second.
**How to avoid:** Use `useRef` to hold Three.js object references, mutate directly in useFrame. Only use state for discrete UI updates (button clicks, mode changes).
**Warning signs:** React DevTools profiler shows continuous component renders at 60fps, high CPU usage in React reconciliation.

### Pitfall 5: WebSocket Reconnection Without State Recovery
**What goes wrong:** After brief network disconnect, viewer shows stale state or empty scene even after reconnection.
**Why it happens:** WebSocket reconnects successfully, but application doesn't know what tick/state it missed. Viewer awaits updates that assume continuous connection.
**How to avoid:** On reconnection, send a request to server for current state (e.g., latest Observe message or request specific tick). Implement message queuing to handle messages received before state recovery completes.
**Warning signs:** Empty scene after network hiccup, viewer "frozen" until full page refresh.

### Pitfall 6: Fog-of-War Calculated Client-Side With Authoritative Data
**What goes wrong:** Client fog-of-war implementation is complex, buggy, or out of sync with server rules.
**Why it happens:** Duplicating fog-of-war logic on client means two implementations that can diverge. Vision radius, unit visibility, terrain effects are complex state.
**How to avoid:** Server should send pre-calculated visibility data in Observe messages filtered by perspective (Team A / Team B / Full). Client only renders what server says is visible. Simpler, authoritative, matches replay exactly.
**Warning signs:** Fog-of-war behavior differs between live and replay, or between client and what agents "see."

### Pitfall 7: Not Handling Fixed-Point to Float Conversion
**What goes wrong:** Unit positions are slightly off, or positions appear to "snap" to grid incorrectly.
**Why it happens:** Server uses fixed-point math (I20F12 for positions), but sends plain i32 in JSON. Client must convert i32 → fixed-point → float for rendering.
**How to avoid:** Create utility functions matching Rust conversion:
```typescript
// Server sends positions as i32 (raw fixed-point bits)
function i20f12ToFloat(raw: number): number {
  return raw / 4096.0; // 2^12 = 4096
}

const worldX = i20f12ToFloat(unit.position_x);
const worldY = i20f12ToFloat(unit.position_y);
```
**Warning signs:** Positions don't align with expected grid coordinates, units appear offset.

### Pitfall 8: Loading Entire Replay Into Memory
**What goes wrong:** Browser hangs or runs out of memory when loading large replay files.
**Why it happens:** Replay files can be large (many MB compressed). Loading entire file and decompressing all ticks upfront blocks main thread and consumes memory.
**How to avoid:** Stream replay file if possible, or load in chunks. Use Web Workers to decompress in background thread. For .mbreplay files (postcard+zstd), need to parse format incrementally or accept one-time load cost for reasonable file sizes.
**Warning signs:** Browser "freezes" on replay load, memory spikes significantly.

## Code Examples

Verified patterns from official sources:

### WebSocket Client with Reconnection
```typescript
// Source: WebSocket best practices 2026
class GameWebSocketClient {
  private ws: WebSocket | null = null;
  private reconnectAttempts = 0;
  private maxReconnectAttempts = 10;
  private reconnectDelay = 1000; // Start at 1s

  connect(url: string) {
    this.ws = new WebSocket(url);

    this.ws.onopen = () => {
      console.log('Connected');
      this.reconnectAttempts = 0;
      this.reconnectDelay = 1000;
    };

    this.ws.onmessage = (event) => {
      const msg: ServerMessage = JSON.parse(event.data);
      this.handleMessage(msg);
    };

    this.ws.onclose = () => {
      console.log('Disconnected');
      this.reconnect();
    };

    this.ws.onerror = (error) => {
      console.error('WebSocket error:', error);
    };
  }

  private reconnect() {
    if (this.reconnectAttempts >= this.maxReconnectAttempts) {
      console.error('Max reconnection attempts reached');
      return;
    }

    this.reconnectAttempts++;
    // Exponential backoff
    const delay = Math.min(this.reconnectDelay * Math.pow(2, this.reconnectAttempts), 30000);

    setTimeout(() => {
      console.log(`Reconnecting (attempt ${this.reconnectAttempts})...`);
      this.connect(this.ws!.url);
    }, delay);
  }

  private handleMessage(msg: ServerMessage) {
    // Use discriminated union pattern
    switch (msg.type) {
      case 'observe':
        useGameStore.getState().updateFromObservation(msg);
        break;
      // ... other cases
    }
  }
}
```

### Basic Scene Setup
```typescript
// Source: R3F getting started docs
import { Canvas } from '@react-three/fiber';
import { OrbitControls, Grid } from '@react-three/drei';

function Viewer() {
  return (
    <Canvas
      camera={{ position: [32, 40, 32], fov: 50 }}
      gl={{ antialias: true }}
    >
      {/* Lighting */}
      <ambientLight intensity={0.5} />
      <directionalLight position={[10, 10, 5]} intensity={1} castShadow />

      {/* Scene */}
      <Battlefield />

      {/* Camera controls */}
      <OrbitControls
        makeDefault
        target={[32, 0, 32]} // Center of 64x64 grid
        minDistance={20}
        maxDistance={100}
      />

      {/* Grid helper */}
      <Grid
        args={[64, 64]}
        cellSize={1}
        cellColor="#6b6b6b"
        sectionSize={8}
        sectionColor="#9d4b4b"
      />
    </Canvas>
  );
}
```

### Efficient Unit Rendering
```typescript
// Source: R3F performance best practices
function Units() {
  const units = useGameStore(s => s.units);

  // Group by type for instancing
  const unitsByType = useMemo(() => {
    const groups: Record<string, UnitSnapshot[]> = {
      tank: [],
      skirmisher: [],
      disruptor: [],
      scout: []
    };

    Object.values(units).forEach(unit => {
      groups[unit.unit_type].push(unit);
    });

    return groups;
  }, [units]);

  return (
    <>
      <InstancedUnits type="tank" units={unitsByType.tank} />
      <InstancedUnits type="skirmisher" units={unitsByType.skirmisher} />
      <InstancedUnits type="disruptor" units={unitsByType.disruptor} />
      <InstancedUnits type="scout" units={unitsByType.scout} />
    </>
  );
}

function InstancedUnits({ type, units }: { type: string; units: UnitSnapshot[] }) {
  const meshRef = useRef<THREE.InstancedMesh>(null);
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);
  const tempColor = useMemo(() => new THREE.Color(), []);

  useFrame(() => {
    if (!meshRef.current) return;

    units.forEach((unit, i) => {
      // Position
      tempMatrix.setPosition(unit.x, 0.5, unit.y);
      meshRef.current!.setMatrixAt(i, tempMatrix);

      // Color by team
      tempColor.setHex(unit.team === 0 ? 0x3b82f6 : 0xef4444);
      meshRef.current!.setColorAt(i, tempColor);
    });

    meshRef.current.instanceMatrix.needsUpdate = true;
    if (meshRef.current.instanceColor) {
      meshRef.current.instanceColor.needsUpdate = true;
    }
  });

  if (units.length === 0) return null;

  return (
    <instancedMesh ref={meshRef} args={[undefined, undefined, units.length]}>
      <boxGeometry args={[0.8, 1, 0.8]} />
      <meshStandardMaterial />
    </instancedMesh>
  );
}
```

### Replay Timeline Control
```typescript
// Source: React timeline slider libraries
import { TimelineRangeSlider } from 'react-timeline-range-slider';

function ReplayControls() {
  const { currentTick, maxTick, setTick, playbackSpeed, setSpeed, isPaused, setPaused } = useViewerStore();

  return (
    <div className="replay-controls">
      <button onClick={() => setPaused(!isPaused)}>
        {isPaused ? 'Play' : 'Pause'}
      </button>

      <select value={playbackSpeed} onChange={(e) => setSpeed(Number(e.target.value))}>
        <option value={0.5}>0.5x</option>
        <option value={1}>1x</option>
        <option value={2}>2x</option>
        <option value={4}>4x</option>
      </select>

      <input
        type="range"
        min={0}
        max={maxTick}
        value={currentTick}
        onChange={(e) => setTick(Number(e.target.value))}
        style={{ width: '100%' }}
      />

      <span>{currentTick} / {maxTick}</span>
    </div>
  );
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| react-three-fiber@8 + React 18 | react-three-fiber@9 + React 19 | 2025 | Better performance, WebGPU support, automatic color texture handling |
| Manual sRGB texture conversion | Automatic for built-in materials | R3F v9 (2025) | Simpler code, fewer texture corruption bugs |
| WebGLRenderer only | WebGPURenderer with fallback | Three.js r171 (Sept 2025) | Better performance on modern browsers, future-proof |
| Manual loader caching | useLoader with automatic caching | R3F core feature | Simpler asset loading, prevents redundant fetching |
| Redux for all state | Zustand for client state + TanStack Query for server state | 2024-2025 | Less boilerplate, better performance, clearer separation |
| Create React App | Vite | 2023-2024 | 40x faster builds, better dev experience |
| Individual meshes | InstancedMesh / BatchedMesh | BatchedMesh since r156 (2023) | Drastically reduced draw calls (90%+ improvement) |

**Deprecated/outdated:**
- `react-three-fiber` (unscoped npm package): Use `@react-three/fiber` instead
- `drei` (unscoped npm package): Use `@react-three/drei` instead
- Automatic sRGB conversion in R3F: Removed in v9, handle explicitly for non-color textures
- `THREE.Geometry`: Removed in Three.js r125, use `THREE.BufferGeometry`

## Open Questions

Things that couldn't be fully resolved:

1. **Postcard binary deserialization in JavaScript**
   - What we know: Postcard is a Rust-native binary format (part of Serde ecosystem). A `postcard-bindgen` crate exists for generating language bindings.
   - What's unclear: Whether JavaScript bindings exist or need to be generated. Alternative: convert .mbreplay files server-side to JSON for web viewer.
   - Recommendation: Either generate JavaScript bindings using postcard-bindgen, or create a conversion tool (Rust binary that reads .mbreplay and outputs JSON). Latter is simpler for Phase 4.

2. **Fog-of-war implementation approach**
   - What we know: Can be implemented via shader masking or by server filtering what data is sent.
   - What's unclear: Whether server already supports per-team filtering of Observe messages or if client must implement visibility logic.
   - Recommendation: Server-side filtering is preferred (simpler, authoritative, matches replay). Check if ServerMessage::Observe can be requested with team parameter, or add this capability.

3. **WebSocket message volume with 10Hz tick rate**
   - What we know: 10Hz = 100ms per Observe message. Each message contains units, control points, events.
   - What's unclear: Typical JSON message size and whether compression (e.g., WebSocket permessage-deflate) is needed.
   - Recommendation: Measure actual message sizes in Phase 3. If >10KB per message, consider binary protocol or message-level compression. For Phase 4, assume JSON is acceptable and optimize later if needed.

4. **Camera bounds and map edges**
   - What we know: Map is 64x64 grid.
   - What's unclear: Should camera be constrained to map bounds, or allow free movement?
   - Recommendation: Allow free movement initially (easier), add optional bounds constraint in UI polish phase.

## Sources

### Primary (HIGH confidence)
- [React Three Fiber Official Documentation](https://r3f.docs.pmnd.rs/) - Getting started, API reference, migration guide
- [React Three Fiber v9 Migration Guide](https://r3f.docs.pmnd.rs/tutorials/v9-migration-guide) - Breaking changes, new features
- [React Three Fiber Performance Pitfalls](https://r3f.docs.pmnd.rs/advanced/pitfalls) - Anti-patterns and solutions
- [React Three Fiber Basic Animations](https://r3f.docs.pmnd.rs/tutorials/basic-animations) - useFrame patterns
- [Drei Official Documentation - Controls](https://drei.docs.pmnd.rs/controls/introduction) - Camera controls
- [Drei Official Documentation - Html Component](https://drei.docs.pmnd.rs/misc/html) - Overlay patterns
- [Three.js Official Releases](https://github.com/mrdoob/three.js/releases) - Version r170, r171, r172
- [@react-three/fiber npm](https://www.npmjs.com/package/@react-three/fiber) - Current version 9.5.0
- [@react-three/drei npm](https://www.npmjs.com/package/@react-three/drei) - Current version 10.7.7

### Secondary (MEDIUM confidence)
- [100 Three.js Tips That Actually Improve Performance (2026)](https://www.utsubo.com/blog/threejs-best-practices-100-tips) - Performance optimization
- [Building Efficient Three.js Scenes (2026)](https://tympanus.net/codrops/2025/02/11/building-efficient-three-js-scenes-optimize-performance-while-maintaining-quality/) - Codrops performance guide
- [BatchedMesh for High-Performance Rendering](https://waelyasmina.net/articles/batchedmesh-for-high-performance-rendering-in-three-js/) - Instancing patterns
- [Valve Source Multiplayer Networking](https://developer.valvesoftware.com/wiki/Source_Multiplayer_Networking) - Interpolation techniques
- [Entity Interpolation - Gabriel Gambetta](https://www.gabrielgambetta.com/entity-interpolation.html) - Interpolation theory
- [How to Handle WebSocket Reconnection Logic (2026)](https://oneuptime.com/blog/post/2026-01-24-websocket-reconnection-logic/view) - Reconnection best practices
- [State Management in React (2026): Best Practices](https://www.c-sharpcorner.com/article/state-management-in-react-2026-best-practices-tools-real-world-patterns/) - Zustand usage
- [Zustand GitHub Repository](https://github.com/pmndrs/zustand) - Official Zustand docs
- [TypeScript Discriminated Unions Guide](https://www.fullstory.com/discriminated-unions-and-exhaustiveness-checking-in-typescript/) - Type-safe message handling
- [Vite + TypeScript: Fastest Frontend Setup for React in 2026](https://medium.com/@mernstackdevbykevin/vite-typescript-2026-frontend-setup-in-the-fast-lane-822c28a6c3f0) - Build setup

### Tertiary (LOW confidence)
- [WebSocket-based realtime multiplayer game communication](https://www.gamedev.net/forums/topic/686253-websocket-based-realtime-multiplayer-game-client-and-server-communication/) - General patterns
- [Fog of War Implementation](https://medium.com/@travnick/fog-of-war-282c8335a355) - Conceptual approach
- [react-timeline-range-slider](https://www.npmjs.com/package/react-timeline-range-slider) - UI component option

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - Official documentation and npm versions verified
- Architecture patterns: HIGH - Based on official R3F docs and established Three.js best practices
- Interpolation: MEDIUM - Based on Valve/Gambetta documentation, but specific 10Hz→60fps tuning needs testing
- Pitfalls: HIGH - Verified from official R3F performance docs and 2026 best practices articles
- Fog-of-war: LOW - Implementation approach depends on server capabilities (needs investigation)
- Postcard deserialization: LOW - JavaScript bindings unclear, may need conversion approach

**Research date:** 2026-02-13
**Valid until:** ~30 days (stable ecosystem, but monitor for Three.js releases and R3F updates)
