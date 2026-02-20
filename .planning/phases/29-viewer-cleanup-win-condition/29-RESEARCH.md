# Phase 29: Viewer Cleanup & Win Condition - Research

**Researched:** 2026-02-20
**Domain:** React Three Fiber viewer — dead code removal, scoreboard rework, R3F performance anti-pattern fix
**Confidence:** HIGH

## Summary

Phase 29 is a viewer-only cleanup phase with four distinct workstreams: (1) deleting the vestigial ControlPoints component and all VP display code, (2) replacing the VP-based scoreboard with a building-count scoreboard, (3) fixing the HealthBars useState/useFrame anti-pattern that causes 60fps React re-renders, and (4) ensuring old replays (v1 format or missing fields) load gracefully.

The Rust server already completed its half in Phase 27: `ServerMessage::Observe` now sends `building_counts: [u32; 2]` instead of `vp` and `control_points`. `ServerMessage::MatchEnd` sends `building_counts`, `unit_counts`, `winner: Option<u8>`, and `reason: String` (no `final_vp`). The viewer TypeScript types are stale and still define the old protocol shape. This phase brings the viewer in sync.

The HealthBars anti-pattern is a well-known R3F pitfall: calling `useState` setter inside `useFrame` triggers React reconciliation at 60fps. The fix is to use `useRef` to mutate DOM/Three.js objects imperatively, identical to how `Units.tsx` already works in this codebase.

**Primary recommendation:** Update protocol.ts types to match the Rust server, delete ControlPoints.tsx and all VP references from gameStore/Scoreboard/CSS, rewrite HealthBars to use `useRef` instead of `useState`, and add defensive defaults for missing fields in ReplayPlayer.

## Standard Stack

### Core (already installed)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `@react-three/fiber` | ^9.0.0 | React renderer for Three.js | Already in use; provides `useFrame` hook |
| `@react-three/drei` | ^10.0.0 | R3F helper components | Already in use; provides `Html` component for health bars |
| `zustand` | ^5.0.2 | State management | Already in use for `gameStore` and `viewerStore` |
| `three` | ^0.171.0 | 3D engine | Already in use |
| `react` | ^19.0.0 | UI framework | Already in use |

### Supporting
No new dependencies needed for this phase.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `useRef` + imperative DOM for health bars | Zustand transient updates (`useStore.getState()`) | Zustand is better for cross-component sharing; `useRef` is simpler for single-component frame-loop updates. Both avoid React reconciliation. Use `useRef` since health bars are self-contained. |
| `Html` component for health bars | Pure Three.js sprites/textures | Sprites are more performant but harder to style. `Html` is fine for current scale; migration to sprites is a future optimization. |

**Installation:** No new packages needed.

## Architecture Patterns

### Current Viewer Structure
```
viewer/src/
├── components/
│   ├── Battlefield.tsx      # Composes all 3D scene children
│   ├── Buildings.tsx         # Building meshes
│   ├── ControlPoints.tsx     # *** DELETE THIS ***
│   ├── HealthBars.tsx        # *** FIX useState/useFrame anti-pattern ***
│   ├── HUD.tsx               # Overlay container (Scoreboard + FogOfWar)
│   ├── Scoreboard.tsx        # *** REWRITE to show building counts ***
│   ├── Units.tsx             # Uses useRef + useFrame correctly (good reference)
│   └── ...
├── store/
│   ├── gameStore.ts          # *** REMOVE vp, controlPoints, finalVp ***
│   └── viewerStore.ts
├── systems/
│   ├── ReplayPlayer.ts       # *** ADD graceful old-replay handling ***
│   └── ...
└── types/
    └── protocol.ts           # *** UPDATE to match Rust server protocol ***
```

### Pattern 1: useRef for Frame-Loop Updates (from Units.tsx)
**What:** Use `useRef` to hold mutable state that changes every frame, avoiding React re-renders.
**When to use:** Any component that needs to update visual state inside `useFrame`.
**Example (already in codebase):**
```typescript
// Source: viewer/src/components/Units.tsx (existing working pattern)
function UnitTypeGroup({ unitType, units }: UnitTypeGroupProps) {
  const meshRef = useRef<THREE.InstancedMesh>(null);
  const tempMatrix = useMemo(() => new THREE.Matrix4(), []);

  useFrame(() => {
    if (!meshRef.current) return;
    const interpolatedPositions = interpolationBuffer.getInterpolatedPositions();
    // Direct mutation via ref — no React re-render
    units.forEach((unit, i) => {
      const pos = interpolatedPositions.get(key);
      if (pos) {
        tempMatrix.setPosition(pos.x, 0.5, pos.y);
        meshRef.current!.setMatrixAt(i, tempMatrix);
      }
    });
    meshRef.current.instanceMatrix.needsUpdate = true;
  });
  // ...
}
```

### Pattern 2: Protocol Type Alignment
**What:** Viewer TypeScript types must mirror the Rust `ServerMessage` enum exactly.
**When to use:** After any protocol change on the server side.
**Current mismatch (viewer vs server):**
```
# Viewer protocol.ts (STALE)          # Rust protocol.rs (CURRENT)
ObserveMessage {                       ServerMessage::Observe {
  control_points: ControlPointSnapshot[]    // DELETED
  vp: [number, number]                      // DELETED
  ...                                       building_counts: [u32; 2]  // NEW
}                                      }

MatchEndMessage {                      ServerMessage::MatchEnd {
  final_vp: [number, number]               // DELETED
  winner: number                            winner: Option<u8>        // changed to optional
                                            reason: String            // NEW
                                            building_counts: [u32; 2] // NEW
                                            unit_counts: [u32; 2]     // NEW
}                                      }
```

### Pattern 3: Graceful Replay Degradation
**What:** Use optional chaining and default values when reading replay JSON fields.
**When to use:** Any field that might be missing in older replay exports.
**Example:**
```typescript
const observeMsg: ObserveMessage = {
  type: 'observe',
  tick: snapshot.tick,
  units: snapshot.units || [],
  resource_nodes: snapshot.resource_nodes || [],
  building_counts: snapshot.building_counts || [0, 0],  // v1 replays lack this
  // ...
};
```

### Anti-Patterns to Avoid
- **useState inside useFrame:** This is the HealthBars bug. `setInterpolatedUnits(updated)` inside `useFrame` triggers 60 React reconciliations per second. Each one diffs the component tree and creates new DOM elements.
- **Keeping vestigial protocol types:** Leaving `ControlPointSnapshot` and `vp` in protocol.ts creates confusion and dead code paths.
- **Tight coupling between protocol types and store:** The gameStore currently indexes `control_points` and stores `vp` — these must be removed alongside the protocol type changes.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Per-frame DOM updates for health bars | Custom requestAnimationFrame loop | `useFrame` + `useRef` + `Html` ref | R3F's `useFrame` is already synced to the render loop; a separate rAF would fight it |
| Building count computation in viewer | Manual iteration over buildings in component | Zustand selector `(s) => s.buildings` + derive in Scoreboard | Zustand selectors already trigger re-renders only when the selected slice changes |

**Key insight:** The viewer already has the correct patterns in Units.tsx — the task is to apply the same pattern to HealthBars.tsx, not invent something new.

## Common Pitfalls

### Pitfall 1: useState in useFrame (THE Anti-Pattern)
**What goes wrong:** Calling `setState` inside `useFrame` triggers React reconciliation at 60fps. For HealthBars, this creates/destroys `<Html>` components every frame, causing DOM thrashing and jank.
**Why it happens:** Developers new to R3F treat `useFrame` like a React event handler where `setState` is the normal way to update UI. But `useFrame` runs in the imperative Three.js render loop, outside React's batching.
**How to avoid:** Use `useRef` to hold mutable data. Mutate DOM nodes directly via refs. Never call `useState` setters inside `useFrame`.
**Warning signs:** React DevTools showing 60 renders/second for a component inside a Canvas.

### Pitfall 2: Breaking Live WebSocket by Removing Protocol Fields
**What goes wrong:** If you remove `control_points` and `vp` from the TypeScript `ObserveMessage` type but the server still sends them (e.g., in live mode), TypeScript won't error at runtime but you lose type safety.
**Why it happens:** The Rust server already removed these fields from Observe. But the WebSocket connection might still receive them if there's a version mismatch.
**How to avoid:** The Rust server already sends `building_counts` instead. Update the TS types to match. The old fields (`control_points`, `vp`) are simply not present in the JSON. Any code reading them gets `undefined`, which is fine — we're deleting all code that reads them.
**Warning signs:** `Cannot read property of undefined` errors in the console when connecting to the live server.

### Pitfall 3: Forgetting to Remove Import/Usage Sites After Deletion
**What goes wrong:** Deleting `ControlPoints.tsx` but forgetting to remove its import from `Battlefield.tsx` breaks the build.
**Why it happens:** TypeScript will catch missing imports, but you need to check ALL import sites, store subscriptions, and CSS class references.
**How to avoid:** After each deletion, run `tsc --noEmit` to catch compile errors. Grep for the deleted symbol name across the entire viewer.
**Warning signs:** Build failures mentioning the deleted file.

### Pitfall 4: HealthBars Html Component Pool Size
**What goes wrong:** The `<Html>` component from drei creates a real DOM element per instance. With 50+ units + buildings, this means 50+ DOM overlays being managed.
**Why it happens:** `<Html>` is convenient but not designed for large counts of overlays.
**How to avoid:** For Phase 29, the fix is just removing the useState re-render. The Html-per-entity approach is acceptable at current scale (typical match: ~30 units + ~10 buildings). A future phase could migrate to Three.js sprites if needed.
**Warning signs:** Visible DOM element count growing in Elements panel.

### Pitfall 5: Replay Player Not Handling Missing building_counts
**What goes wrong:** Old replay JSON exports (from before Phase 28) won't have `building_counts` in metadata or snapshots. The viewer would show `NaN` or crash.
**Why it happens:** Phase 28 added enriched replay export, but the viewer might encounter pre-Phase-28 JSON files.
**How to avoid:** Use `|| [0, 0]` defaults for building_counts. The ReplayPlayer already does this for `control_points: []` and `vp: [0, 0]` — apply the same pattern for any new fields.
**Warning signs:** `NaN` displayed in the scoreboard during replay playback.

## Code Examples

### Example 1: HealthBars Rewrite (useRef instead of useState)
```typescript
// Source: Pattern derived from existing Units.tsx in this codebase
import { useRef } from 'react';
import { Html } from '@react-three/drei';
import { useFrame } from '@react-three/fiber';
import { useGameStore } from '../store/gameStore';
import { interpolationBuffer } from '../systems/Interpolator';
import { getBuildingCenter } from './Buildings';

interface BarData {
  key: string;
  x: number;
  y: number;
  hp: number;
  maxHp: number;
  heightOffset: number;
}

export default function HealthBars() {
  const units = useGameStore((s) => s.units);
  const buildings = useGameStore((s) => s.buildings);
  // Store bar data in a ref — mutations don't trigger React re-renders
  const barsRef = useRef<BarData[]>([]);
  // Ref to the container group for imperative updates
  const groupRef = useRef<THREE.Group>(null);

  useFrame(() => {
    const interpolatedPositions = interpolationBuffer.getInterpolatedPositions();
    const updated: BarData[] = [];

    Object.values(units).forEach((unit) => {
      if (!unit.alive) return;
      const key = `${unit.unit_id.team}_${unit.unit_id.index}`;
      const pos = interpolatedPositions.get(key);
      if (pos) {
        updated.push({
          key, x: pos.x, y: pos.y,
          hp: unit.hp, maxHp: unit.max_hp, heightOffset: 1.5,
        });
      }
    });

    Object.values(buildings).forEach((building) => {
      const [cx, cy, cz] = getBuildingCenter(building);
      updated.push({
        key: `building_${building.building_id}`,
        x: cx, y: cz, hp: building.hp, maxHp: building.max_hp,
        heightOffset: cy + 1.0,
      });
    });

    barsRef.current = updated;

    // Imperatively update Html positions and widths via DOM refs
    // (See approach details below)
  });

  // Render the bars based on the ref data
  // Key insight: The Html components still render via React,
  // but we avoid re-creating them every frame by using a stable
  // entity list from the zustand store (which only updates on tick,
  // not every frame)
  // ...
}
```

**IMPORTANT NOTE on the HealthBars approach:** The full fix has two viable strategies:

**Strategy A (Recommended): Decouple frame-rate updates from React renders**
- Keep `<Html>` components rendered by React, but keyed on entity IDs from the zustand store (updates at tick rate, ~10Hz, not frame rate)
- Use `useFrame` + `useRef` ONLY for position interpolation, updating the `<Html>` wrapper's Three.js `group.position` directly
- HP percentage and color are derived from zustand store data (which updates at tick rate, not frame rate)
- This eliminates the 60fps React re-render while keeping HTML health bars

**Strategy B (Alternative): Replace Html with Three.js sprites**
- Replace `<Html>` entirely with Three.js plane geometries + shader materials
- More performant but harder to style and maintain
- Overkill for current entity counts

### Example 2: Updated Scoreboard with Building Counts
```typescript
// Source: Derived from current Scoreboard.tsx + server protocol changes
import { useGameStore } from '../store/gameStore';
import './Scoreboard.css';

export default function Scoreboard() {
  const buildingCounts = useGameStore((s) => s.buildingCounts);
  const tick = useGameStore((s) => s.tick);
  const matchEnded = useGameStore((s) => s.matchEnded);
  const winner = useGameStore((s) => s.winner);

  return (
    <div className="scoreboard">
      <div className="team team-a">
        <span className="team-label">Team A</span>
        <span className="building-count">{buildingCounts[0]}</span>
        <span className="count-label">buildings</span>
      </div>
      <div className="center">
        <span className="tick">Tick {tick}</span>
        {matchEnded && winner !== null && (
          <span className="winner">
            Winner: Team {winner === 0 ? 'A' : 'B'}
          </span>
        )}
      </div>
      <div className="team team-b">
        <span className="building-count">{buildingCounts[1]}</span>
        <span className="count-label">buildings</span>
        <span className="team-label">Team B</span>
      </div>
    </div>
  );
}
```

### Example 3: Updated Protocol Types
```typescript
// Key changes to protocol.ts:
// 1. Remove ControlPointSnapshot interface entirely
// 2. Update ObserveMessage:
export interface ObserveMessage {
  type: 'observe';
  tick: number;
  units: UnitSnapshot[];
  resource_nodes: ResourceNodeSnapshot[];
  building_counts: [number, number];  // replaces vp and control_points
  energy: number;
  events: EventSnapshot[];
  minerals: number;
  gas: number;
  supply_used: number;
  supply_cap: number;
  buildings: BuildingSnapshot[];
  upgrades: string[];
  production_queues: ProductionQueueSnapshot[];
}

// 3. Update MatchEndMessage:
export interface MatchEndMessage {
  type: 'match_end';
  winner: number | null;       // was: number (now nullable for draws)
  reason: string;              // NEW
  building_counts: [number, number]; // replaces final_vp
  unit_counts: [number, number];     // NEW
}
```

## Detailed File-by-File Change Analysis

### Files to DELETE
| File | Reason |
|------|--------|
| `viewer/src/components/ControlPoints.tsx` | VP/CP vestigial since v2.0; server no longer sends control_points data |

### Files to MODIFY

| File | Changes Required | Confidence |
|------|-----------------|------------|
| `viewer/src/types/protocol.ts` | Remove `ControlPointSnapshot` interface. Remove `control_points` and `vp` from `ObserveMessage`. Add `building_counts`. Update `MatchEndMessage` to remove `final_vp`, add `reason`, `building_counts`, `unit_counts`. Make `winner` nullable. | HIGH |
| `viewer/src/store/gameStore.ts` | Remove `controlPoints`, `vp`, `finalVp` from state. Remove `ControlPointSnapshot` import. Add `buildingCounts: [number, number]`. Update `updateFromObservation` to read `building_counts` instead of `control_points`/`vp`. Update `handleMatchEnd` to read new fields. | HIGH |
| `viewer/src/components/Battlefield.tsx` | Remove `import ControlPoints` and `<ControlPoints />` from JSX. | HIGH |
| `viewer/src/components/Scoreboard.tsx` | Replace `vp` display with `buildingCounts` display. Show building count per team as win condition indicator. | HIGH |
| `viewer/src/components/Scoreboard.css` | Rename `.vp` class to `.building-count`. Add `.count-label` style. | HIGH |
| `viewer/src/components/HealthBars.tsx` | Replace `useState` + `setInterpolatedUnits` with `useRef`-based approach. Eliminate 60fps React re-renders. | HIGH |
| `viewer/src/systems/ReplayPlayer.ts` | Update `feedSnapshot` to provide `building_counts` instead of `vp`/`control_points`. Derive building counts from `snapshot.buildings` array. Add defensive defaults for missing fields in old replay JSON. | HIGH |

### Files UNCHANGED
- `viewer/src/components/HUD.tsx` — no VP/CP references, just renders Scoreboard
- `viewer/src/components/Viewer.tsx` — no VP/CP references
- `viewer/src/store/viewerStore.ts` — no VP/CP references
- `viewer/src/systems/WebSocketClient.ts` — dispatches to gameStore, no VP/CP logic
- `viewer/src/systems/Interpolator.ts` — position-only, no VP/CP

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| VP/Control Points as win condition | Building elimination as win condition | Phase 27 (server) | Viewer still shows VP; must catch up |
| `control_points` + `vp` in Observe | `building_counts` in Observe | Phase 27 (server) | Viewer types stale; live mode may already be broken |
| `final_vp` in MatchEnd | `building_counts` + `unit_counts` + `reason` in MatchEnd | Phase 27 (server) | Viewer MatchEnd handling stale |
| `useState` in useFrame | `useRef` in useFrame | R3F best practice (always) | HealthBars has the known anti-pattern |
| v1 replay format | v2 replay format (enriched with buildings/resources) | Phase 28 | Binary replay rejects v1; JSON export may have missing fields |

**Deprecated/outdated:**
- `ControlPointSnapshot` type: Server no longer sends this. Delete from viewer.
- `vp: [number, number]` in ObserveMessage: Replaced by `building_counts`. Delete.
- `final_vp` in MatchEndMessage: Replaced by `building_counts` + `unit_counts`. Delete.

## Replay Compatibility Analysis

### Binary Replays (.mbrs)
- Format version = 2 (exact match required). v1 replays are **rejected** at load time by the Rust replay loader.
- The viewer's `ReplayPlayer` does not load `.mbrs` files directly — it loads JSON exports.
- No backward compatibility concern for binary format.

### JSON Replay Exports
- Phase 28 added enriched export with `buildings`, `team_resources`, `team_upgrades` per snapshot.
- Pre-Phase-28 JSON exports may lack these fields.
- The `ReplayPlayer.feedSnapshot()` already uses `|| []` defaults for `resource_nodes`, `buildings`.
- **New concern:** The scoreboard will read `building_counts` from the store. For replays, this needs to be derived from the buildings array in each snapshot, since `building_counts` is a protocol-level field (not in replay snapshots).
- **Solution:** In `ReplayPlayer.feedSnapshot()`, compute `building_counts` from `snapshot.buildings` by counting buildings per team:
  ```typescript
  const buildingCounts: [number, number] = [0, 0];
  (snapshot.buildings || []).forEach(b => {
    if (b.team === 0) buildingCounts[0]++;
    if (b.team === 1) buildingCounts[1]++;
  });
  ```

### Old Replays (Missing Fields)
- `snapshot.buildings` might be `undefined` in very old exports -> default to `[]`
- `snapshot.team_resources` might be `undefined` -> default to `[{minerals:0, gas:0, supply_used:0, supply_cap:0}, ...]`
- `snapshot.team_upgrades` might be `undefined` -> default to `[{weapon_level:0, armor_level:0, abilities:[]}, ...]`
- **All of these are already handled** by `ReplayPlayer.feedSnapshot()` using optional chaining.
- VCLN-04 is largely already satisfied. The remaining work is ensuring the new `building_counts` field defaults correctly.

## Open Questions

1. **Should building_counts include buildings under construction?**
   - What we know: The Rust server's `building_counts` only counts completed buildings (no `ConstructionState` component). For replay-derived counts, we should match: skip buildings where `is_constructing === true`.
   - Recommendation: Filter out constructing buildings when deriving counts from replay snapshots, to match server behavior.

2. **Should the scoreboard show both building counts or a "buildings remaining" indicator?**
   - What we know: The requirement says "scoreboard shows building counts as win condition indicator." Building elimination = loss. So both counts are relevant.
   - Recommendation: Show both teams' completed building counts. Could also show a small icon or label like "Buildings" to make the meaning clear.

3. **What should the HealthBars approach be for the Html position updates?**
   - What we know: Strategy A (keep Html, decouple frame-rate from React) is recommended. The `<Html>` components can be positioned by setting the parent `<group>` position, which R3F handles without re-render.
   - Recommendation: Use Strategy A. Render `<Html>` elements keyed on stable entity IDs from zustand store. Use `useFrame` only for position interpolation via Three.js group manipulation, not React state.

## Sources

### Primary (HIGH confidence)
- `viewer/src/components/ControlPoints.tsx` — 50 lines, reads `controlPoints` from gameStore, renders cylinder meshes. Confirmed vestigial (server sends empty array).
- `viewer/src/components/Scoreboard.tsx` — 30 lines, displays `vp[0]` and `vp[1]`. Confirmed stale (server no longer sends vp).
- `viewer/src/components/HealthBars.tsx` — 110 lines, line 20: `const [interpolatedUnits, setInterpolatedUnits] = useState<InterpolatedUnit[]>([])`, line 61: `setInterpolatedUnits(updated)` inside `useFrame`. Confirmed anti-pattern.
- `viewer/src/store/gameStore.ts` — Lines 26-28: `controlPoints`, `vp`, confirmed to be populated from obs. Lines 44, 76, 95, 154: `finalVp` references.
- `viewer/src/types/protocol.ts` — Lines 44-46: `control_points`, `vp` in ObserveMessage. Line 74: `final_vp` in MatchEndMessage. Lines 98-104: `ControlPointSnapshot` interface.
- `src/server/protocol.rs` — Lines 49-65: Current Rust Observe message with `building_counts: [u32; 2]`, no vp, no control_points. Lines 75-80: MatchEnd with `building_counts`, `unit_counts`, `winner: Option<u8>`, `reason: String`.
- `src/server/observation.rs` — Lines 153-163: `building_counts` computed from building query.
- `viewer/src/components/Units.tsx` — Lines 33-68: Working example of `useRef` + `useFrame` pattern (no useState).
- `viewer/src/systems/ReplayPlayer.ts` — Lines 260-276: `feedSnapshot` already zeros out vp/control_points. Lines 228-229: optional chaining for `team_resources`.
- `viewer/src/components/Battlefield.tsx` — Lines 5, 17: ControlPoints import and usage.

### Secondary (MEDIUM confidence)
- Phase 27 verification: `.planning/phases/27-server-vp-cp-removal/27-VERIFICATION.md` — Confirms all VP/CP removed from server, building_counts in protocol.
- Phase 28 verification: `.planning/phases/28-replay-export-pipeline/28-VERIFICATION.md` — Confirms enriched replay export format.

### Tertiary (LOW confidence)
- None. All findings verified directly from codebase inspection.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — No new dependencies; all libraries already installed and in use
- Architecture: HIGH — All patterns verified from existing codebase (Units.tsx as reference)
- Code changes: HIGH — Every file inspected, every change site identified with line numbers
- Pitfalls: HIGH — Anti-pattern confirmed by direct code inspection; mitigation pattern verified from same codebase

**Research date:** 2026-02-20
**Valid until:** 2026-03-20 (stable — viewer-only changes, no external dependency risk)
