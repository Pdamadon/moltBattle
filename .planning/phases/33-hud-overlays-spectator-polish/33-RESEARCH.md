# Phase 33: HUD Overlays & Spectator Polish - Research

**Researched:** 2026-02-20
**Domain:** React HUD overlays, real-time data display, 2D Canvas minimap, replay UX
**Confidence:** HIGH

## Summary

Phase 33 adds four HUD components (army sidebar, kill feed, minimap, replay controls polish) and tunes the default playback speed. All five requirements (VHUD-01 through VHUD-04 plus BALN-02) are UI-layer work in the existing React/R3F viewer, requiring no new npm dependencies and no server-side changes.

The data required for all features already exists in the viewer stores:
- **Army sidebar:** `gameStore.units` contains every unit with `unit_type`, `alive`, and `unit_id.team` -- grouping and counting is a `useMemo` derivation.
- **Kill feed:** `gameStore` already processes `events` from `ObserveMessage` (unit_died, building_destroyed, unit_produced, upgrade_complete, etc.). The replay export pipeline includes events in every snapshot. A new lightweight zustand store or extension of the existing event flow can capture these for display.
- **Minimap:** `gameStore.units`, `gameStore.buildings`, `gameStore.mapWidth/mapHeight` provide all positions. A 2D `<canvas>` element is the standard approach.
- **Replay controls:** Existing `ReplayControls.tsx` already has play/pause, speed, seek, and match info. Polish means better styling, speed indicator, and match outcome display.

**Primary recommendation:** Build all HUD elements as standard React DOM overlays (not R3F `<Html>`) positioned with CSS fixed/absolute. Use the existing zustand store selectors for data. Use a 2D `<canvas>` for the minimap. Keep the event/kill feed as a new zustand store slice to decouple it from the rendering loop.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| React 19 | ^19.0.0 | Component framework | Already installed, all HUD is React DOM |
| Zustand 5 | ^5.0.2 | State management | Already used for gameStore, viewerStore, vfxStore |
| CSS (plain) | n/a | HUD styling | Project uses .css files for HUD components (Scoreboard.css, HUD.css, FogOfWar.css) |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| Canvas 2D API | (browser native) | Minimap rendering | Drawing unit dots, buildings, map bounds |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| CSS .css files | Inline styles | Some components (ReplayControls, ConnectionPanel) already use inline styles. Follow existing patterns per component -- new HUD components should use .css files to match Scoreboard/HUD pattern |
| 2D Canvas minimap | drei Minimap / R3F orthographic camera | Canvas is simpler, avoids a second render pass, more performant for dot-rendering. R3F camera approach would require portal rendering and is overkill for position dots |
| New zustand store for events | Extending gameStore | Separate store keeps concerns clean: gameStore is snapshot data, eventStore is time-windowed feed entries with TTL |

**Installation:**
```bash
# No new dependencies needed -- all capabilities exist in current stack
```

## Architecture Patterns

### Recommended Project Structure
```
viewer/src/
├── components/
│   ├── HUD.tsx                    # (existing) Container -- add ArmySidebar, KillFeed
│   ├── HUD.css                   # (existing) Container styles
│   ├── Scoreboard.tsx            # (existing) Top-center scoreboard
│   ├── Scoreboard.css            # (existing)
│   ├── ArmySidebar.tsx           # NEW: VHUD-01 army composition panels
│   ├── ArmySidebar.css           # NEW
│   ├── KillFeed.tsx              # NEW: VHUD-02 event log
│   ├── KillFeed.css              # NEW
│   ├── Minimap.tsx               # NEW: VHUD-03 canvas minimap
│   ├── Minimap.css               # NEW
│   ├── ReplayControls.tsx        # (existing) VHUD-04 polish
│   ├── ReplayControls.css        # NEW: extract from inline styles
│   └── ViewerApp.tsx             # (existing) Wire new components
├── store/
│   ├── gameStore.ts              # (existing) Unit/building data source
│   ├── viewerStore.ts            # (existing) Playback state
│   ├── vfxStore.ts               # (existing) VFX events
│   └── eventFeedStore.ts         # NEW: Kill feed event buffer with TTL
└── ...
```

### Pattern 1: HUD Overlay Container (existing pattern)
**What:** Full-viewport `position: fixed` container with `pointer-events: none`, individual child elements opt-in with `pointer-events: auto`.
**When to use:** All HUD elements that overlay the 3D canvas.
**Example:**
```tsx
// Already used in HUD.tsx + HUD.css
// .hud-container { position: fixed; pointer-events: none; z-index: 100; }
// Children with .scoreboard, .fog-toggle get pointer-events: auto
```

### Pattern 2: Derived Data via useMemo (HIGH confidence)
**What:** Derive display data from gameStore snapshot using `useMemo`, subscribe with fine-grained selectors.
**When to use:** Army counts, unit type grouping, building counts.
**Example:**
```tsx
// ArmySidebar pattern -- derive unit counts from flat units record
const units = useGameStore((s) => s.units);
const armyCounts = useMemo(() => {
  const counts: Record<string, [number, number]> = {};
  for (const unit of Object.values(units)) {
    if (!unit.alive) continue;
    const type = unit.unit_type;
    if (!counts[type]) counts[type] = [0, 0];
    counts[type][unit.unit_id.team]++;
  }
  return counts;
}, [units]);
```

### Pattern 3: Event Feed Store with Ring Buffer (HIGH confidence)
**What:** Separate zustand store for kill feed entries. Events are pushed from gameStore's `updateFromObservation` (where VFX events are already detected) and auto-expire after a time window.
**When to use:** Kill feed / event log display.
**Example:**
```tsx
// eventFeedStore.ts
interface FeedEntry {
  id: number;
  tick: number;
  timestamp: number; // performance.now() for TTL
  type: 'unit_died' | 'building_destroyed' | 'unit_produced' | 'upgrade_complete';
  team: number;
  text: string; // Pre-formatted display text
}

interface EventFeedState {
  entries: FeedEntry[];
  pushEntry: (entry: Omit<FeedEntry, 'id' | 'timestamp'>) => void;
  pruneOld: (maxAge: number) => void;
}
// Max ~20 entries visible, prune entries older than 10 seconds (or 100 ticks in replay)
```

### Pattern 4: 2D Canvas Minimap (HIGH confidence)
**What:** A `<canvas>` element rendered outside the R3F Canvas, updated via `useEffect` when unit/building positions change.
**When to use:** VHUD-03 minimap.
**Example:**
```tsx
// Minimap.tsx -- renders unit positions as colored dots on a scaled canvas
const canvasRef = useRef<HTMLCanvasElement>(null);
const units = useGameStore((s) => s.units);
const buildings = useGameStore((s) => s.buildings);
const mapWidth = useGameStore((s) => s.mapWidth);
const mapHeight = useGameStore((s) => s.mapHeight);

useEffect(() => {
  const ctx = canvasRef.current?.getContext('2d');
  if (!ctx) return;
  const scale = MINIMAP_SIZE / mapWidth; // e.g., 200px / 96 = ~2.08px per grid cell

  // Clear
  ctx.fillStyle = '#1a1a2e';
  ctx.fillRect(0, 0, MINIMAP_SIZE, MINIMAP_SIZE);

  // Draw buildings as squares
  for (const b of Object.values(buildings)) {
    ctx.fillStyle = b.team === 0 ? '#3b82f6' : '#ef4444';
    ctx.fillRect(b.x * scale - 2, b.y * scale - 2, 4, 4);
  }

  // Draw units as dots
  for (const u of Object.values(units)) {
    if (!u.alive) continue;
    ctx.fillStyle = u.unit_id.team === 0 ? '#60a5fa' : '#f87171';
    ctx.beginPath();
    ctx.arc(u.x * scale, u.y * scale, 1.5, 0, Math.PI * 2);
    ctx.fill();
  }
}, [units, buildings, mapWidth, mapHeight]);
```

### Anti-Patterns to Avoid
- **R3F `<Html>` for HUD elements:** Html component inside Canvas re-renders on every camera move and creates costly DOM-to-3D projection. Use standard React DOM overlays outside the Canvas instead.
- **useFrame for HUD data:** HUD elements update at ~10Hz (zustand store update rate), not 60fps. Do NOT use useFrame for reading HUD data -- use zustand selectors which batch at store update frequency.
- **Reading entire gameStore in one selector:** `useGameStore()` (no selector) causes re-render on ANY state change. Always use fine-grained selectors: `useGameStore((s) => s.units)`.
- **Putting derived counts in the store:** Army counts, kill feed entries are derived data. Use `useMemo` in components, not store actions, to avoid unnecessary store writes.
- **Continuous canvas redraw at 60fps for minimap:** The minimap only needs to update when units/buildings change (~10Hz), not every frame. Use `useEffect` dependency on the `units` object reference, which only changes when a new snapshot arrives.

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Event detection for kill feed | Parse raw events from scratch | Extend existing death-detection code in `gameStore.updateFromObservation` | Already detects unit_died, building_destroyed, unit_under_attack; just need to also push to eventFeedStore |
| Minimap camera viewport indicator | Custom math for viewport-to-minimap mapping | N/A -- skip for MVP | Camera frustum projection onto minimap is complex and low-value for spectator use case |
| Replay timeline styling | Custom slider component | Style the native `<input type="range">` with CSS | Native range input works well, just needs visual polish with `accent-color` and track/thumb pseudo-elements |
| Unit type icons in sidebar | SVG icon system | Colored circles/squares with text labels | Matches the project's minimalist visual style, no asset pipeline needed |

**Key insight:** All data for the HUD already exists in zustand stores. The work is purely presentational -- deriving display data and rendering it. No new data pipelines, no server changes, no new dependencies.

## Common Pitfalls

### Pitfall 1: Kill Feed Flooding During Intense Combat
**What goes wrong:** During large battles, dozens of unit_died events fire per snapshot (100 ticks). The kill feed becomes an unreadable wall of text.
**Why it happens:** Every death generates an event, and snapshot intervals contain all events in that 100-tick window.
**How to avoid:** Cap visible entries to ~8-10 max, use a ring buffer, auto-prune entries older than a time window. For batch deaths (5+ same-tick deaths of same type), aggregate into "5 Marines died" instead of 5 separate entries.
**Warning signs:** Feed scrolling past the viewport, entries appearing and disappearing too fast to read.

### Pitfall 2: Minimap Canvas Not Clearing Properly
**What goes wrong:** Ghost dots from previous frames remain on the minimap.
**Why it happens:** Canvas state is persistent -- you must clear the entire canvas before each redraw.
**How to avoid:** Always `ctx.clearRect(0, 0, w, h)` or `ctx.fillRect(0, 0, w, h)` with background color at the start of each draw call.
**Warning signs:** Dots appearing to trail or accumulate.

### Pitfall 3: HUD z-index Conflicts with ReplayControls
**What goes wrong:** New HUD elements overlap or appear behind the ReplayControls bar at the bottom.
**Why it happens:** ReplayControls uses `z-index: 1000`, HUD container uses `z-index: 100`. New elements need careful z-index layering.
**How to avoid:** Use a single z-index strategy: HUD container at z-100, ReplayControls at z-1000. New components inside HUD container inherit z-100. Keep interactive elements with `pointer-events: auto`.
**Warning signs:** Click targets not responding, elements visually overlapping.

### Pitfall 4: Army Sidebar Re-rendering Too Often
**What goes wrong:** The army sidebar re-renders on every store update (tick, energy, etc.) even though unit composition rarely changes.
**Why it happens:** Using a broad selector like `useGameStore()` or even `useGameStore((s) => s.units)` triggers on every snapshot since the `units` object reference changes every tick.
**How to avoid:** Accept that `units` reference changes every tick (~10Hz) and ensure the `useMemo` derivation is cheap (O(n) scan of units array, which is ~20-50 units). This is negligible cost. Alternatively, use `zustand` shallow equality check: `useGameStore((s) => s.units, shallow)` -- but since the units object is recreated each tick, this won't help. Just keep the derivation cheap.
**Warning signs:** React DevTools showing excessive re-renders on ArmySidebar.

### Pitfall 5: Event Data Shape Differences Between Live and Replay
**What goes wrong:** Kill feed works in one mode but not the other because event data has different shapes.
**Why it happens:** Live mode events come through `ObserveMessage.events` with `{tick, event_type, data}` shape. Replay export events are serialized GameEvent enums (e.g., `{"UnitDied": {"unit_id": ..., "killer_id": ...}}`). The gameStore already normalizes VFX events for both paths, but the event_type field formats differ.
**How to avoid:** Use the existing death-detection pattern in `updateFromObservation` (alive-state diff) as the primary kill feed source, supplemented by the events array. The alive-state diff works identically for both live and replay modes. For non-death events (building_destroyed, unit_produced), parse the events array with defensive fallbacks for both formats.
**Warning signs:** Kill feed showing entries in live mode but not replay, or vice versa.

## Code Examples

### Army Sidebar Component Structure
```tsx
// ArmySidebar.tsx
// Two columns (Team A left, Team B right) showing unit counts per type
// Positioned at left edge of screen, vertically centered

const UNIT_TYPES = ['Worker', 'Marine', 'Marauder', 'Tank', 'Firebat', 'Scout', 'Disruptor', 'Sniper'];
const TEAM_COLORS = ['#3b82f6', '#ef4444']; // Blue, Red

export default function ArmySidebar() {
  const units = useGameStore((s) => s.units);

  const counts = useMemo(() => {
    const result: Record<string, [number, number]> = {};
    for (const type of UNIT_TYPES) {
      result[type] = [0, 0];
    }
    for (const unit of Object.values(units)) {
      if (!unit.alive) continue;
      const type = unit.unit_type;
      if (result[type]) {
        result[type][unit.unit_id.team]++;
      }
    }
    return result;
  }, [units]);

  return (
    <div className="army-sidebar">
      {UNIT_TYPES.map(type => {
        const [t0, t1] = counts[type] || [0, 0];
        if (t0 === 0 && t1 === 0) return null;
        return (
          <div key={type} className="army-row">
            <span className="count team-a">{t0}</span>
            <span className="unit-label">{type}</span>
            <span className="count team-b">{t1}</span>
          </div>
        );
      })}
    </div>
  );
}
```

### Kill Feed Event Processing
```tsx
// In gameStore.updateFromObservation, after VFX detection:
// Push relevant events to eventFeedStore

// Detect unit deaths (already computed as vfxEvents)
for (const evt of vfxEvents) {
  if (evt.type === 'unit_died') {
    useEventFeedStore.getState().pushEntry({
      tick: obs.tick,
      type: 'unit_died',
      team: evt.team,
      text: `${evt.entityType} destroyed`, // e.g., "Marine destroyed"
    });
  } else if (evt.type === 'building_destroyed') {
    useEventFeedStore.getState().pushEntry({
      tick: obs.tick,
      type: 'building_destroyed',
      team: evt.team,
      text: `${evt.entityType} razed`,
    });
  }
}

// Also parse obs.events for production/upgrade events
for (const evt of obs.events) {
  if (evt.event_type === 'unit_produced') {
    const data = evt.data as { unit_type?: string; team?: number };
    useEventFeedStore.getState().pushEntry({
      tick: obs.tick,
      type: 'unit_produced',
      team: data.team ?? 0,
      text: `${data.unit_type || 'Unit'} trained`,
    });
  }
}
```

### Minimap Click-to-Pan (optional stretch)
```tsx
// If implementing click-to-move camera on minimap:
const handleMinimapClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
  const rect = canvasRef.current!.getBoundingClientRect();
  const x = ((e.clientX - rect.left) / MINIMAP_SIZE) * mapWidth;
  const z = ((e.clientY - rect.top) / MINIMAP_SIZE) * mapHeight;
  // Update OrbitControls target -- requires ref to controls
};
```

### Polished Replay Controls
```tsx
// Key improvements to ReplayControls.tsx:
// 1. Replace inline styles with CSS file
// 2. Add current speed indicator badge
// 3. Show match outcome prominently at end
// 4. Format tick count as time (tick / 10 = seconds)
// 5. Style the range input track with progress fill

function formatTime(tick: number): string {
  const seconds = Math.floor(tick / 10);
  const minutes = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${minutes}:${secs.toString().padStart(2, '0')}`;
}
```

### Default Playback Speed (BALN-02)
```tsx
// In viewerStore.ts, change initial playbackSpeed:
playbackSpeed: 2, // Changed from 1 to 2 for comfortable watching

// In ReplayControls speed buttons, consider offering:
// [1x, 2x, 4x, 8x] instead of [0.5x, 1x, 2x, 4x]
// to give viewers faster options (matches last longer than expected)
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| drei `<Html>` for in-scene HUD | React DOM overlays outside Canvas | Standard since R3F v8 | Better performance, no camera-dependent re-renders |
| requestAnimationFrame minimap | useEffect + canvas on zustand change | React paradigm | Only redraws when data changes, not 60fps |
| Inline styles (ReplayControls) | CSS files (Scoreboard, HUD) | Project convention | Project is mixed; new components should use CSS files |

**Deprecated/outdated:**
- The project's test-match.json is v1 format (no buildings, no events, has control_points/vp). Phase 33 work should use replays from the current export pipeline which includes events.

## Open Questions

1. **Kill feed event aggregation threshold**
   - What we know: Large battles can produce 10+ deaths per snapshot interval (100 ticks). Showing each individually floods the feed.
   - What's unclear: Exact threshold for aggregation (3+? 5+?) and whether to aggregate by unit type or by team.
   - Recommendation: Start with simple per-entry display (max 8 visible, FIFO), aggregate if user feedback says it's noisy. Type-level aggregation ("3 Marines died") is a safe default.

2. **Minimap size and position**
   - What we know: Map is 96x96 (or 64x64 in older replays). Minimap needs to be visible but not obtrusive.
   - What's unclear: Exact pixel size and whether bottom-left or bottom-right is better.
   - Recommendation: 180px x 180px in the bottom-left corner, above the replay controls bar (which is 60px tall). Position at `bottom: 70px; left: 10px;`.

3. **Replay controls polish scope**
   - What we know: Current ReplayControls has play/pause, speed [0.5, 1, 2, 4], timeline slider, and match info. Uses inline styles.
   - What's unclear: Whether to add keyboard shortcuts (spacebar = pause, arrow keys = seek) in this phase.
   - Recommendation: Add keyboard shortcuts as they're trivial (a single `useEffect` with keydown listener). But mark it optional/stretch.

4. **Resource display in army sidebar**
   - What we know: Team resources (minerals, gas, supply) are available in gameStore. Army sidebar requirement says "unit counts per type."
   - What's unclear: Whether to also show resource totals in the sidebar.
   - Recommendation: Include a compact resource summary (minerals/gas/supply) above the unit list. It's already in the store and costs zero extra work.

## Existing Viewer Data Flow Summary

Understanding the data flow is critical for knowing where to tap in:

```
[Server/Replay] → ObserveMessage → gameStore.updateFromObservation()
                                       ├── units (Record<string, UnitSnapshot>)
                                       ├── buildings (Record<number, BuildingSnapshot>)
                                       ├── events (EventSnapshot[])
                                       ├── minerals/gas/supply
                                       └── pushEvents → vfxStore → CombatVFX drainEvents()

[gameStore]  ←── useGameStore((s) => s.units)    → Units.tsx, HealthBars.tsx, ArmySidebar.tsx (NEW)
             ←── useGameStore((s) => s.buildings) → Buildings.tsx, Minimap.tsx (NEW)
             ←── updateFromObservation()          → also push to eventFeedStore (NEW)

[viewerStore] ←── useViewerStore((s) => s.*)     → ReplayControls.tsx, HUD.tsx
```

## Sources

### Primary (HIGH confidence)
- Codebase analysis: All viewer source files in `viewer/src/` examined directly
- `viewer/src/store/gameStore.ts` -- confirmed data shape for units, buildings, events
- `viewer/src/types/protocol.ts` -- confirmed UnitSnapshot, BuildingSnapshot, EventSnapshot interfaces
- `viewer/src/types/event.rs` -- confirmed full GameEvent enum with all LOD1 event types
- `src/cli/export.rs` -- confirmed replay export includes events per snapshot
- `viewer/src/components/ReplayControls.tsx` -- confirmed current state and inline style pattern
- `viewer/src/components/HUD.tsx` + `HUD.css` -- confirmed overlay container pattern
- `viewer/src/components/Scoreboard.tsx` + `Scoreboard.css` -- confirmed CSS class pattern

### Secondary (MEDIUM confidence)
- React 19 + zustand 5 patterns -- based on project's existing working code and standard React practices
- Canvas 2D minimap approach -- standard pattern for RTS/strategy game viewers, widely documented

### Tertiary (LOW confidence)
- None -- all findings are verifiable from codebase

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- no new dependencies, all existing libraries
- Architecture: HIGH -- patterns directly observed in codebase (HUD container, zustand selectors, CSS files)
- Pitfalls: HIGH -- derived from analyzing existing data flow and known zustand re-render behavior
- Code examples: HIGH -- derived from actual project code patterns

**Research date:** 2026-02-20
**Valid until:** 2026-03-20 (stable -- no external dependency changes)
