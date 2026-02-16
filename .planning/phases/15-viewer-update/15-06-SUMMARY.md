---
phase: 15-viewer-update
plan: 06
subsystem: viewer-ui
tags: [typescript, react-three-fiber, html-overlay, production-queues]
requires: [15-01-gameStore-protocol, 15-03-buildings-construction]
provides:
  - Production queue visualization on buildings
  - Amber progress bars for unit production
  - Queued unit type display with count badges
affects: []
tech-stack:
  added: []
  patterns:
    - "Html overlay for production indicators"
    - "Building center positioning for overlays"
    - "Unit type abbreviation dictionary"
key-files:
  created:
    - viewer/src/components/ProductionIndicators.tsx
  modified:
    - viewer/src/components/Battlefield.tsx
decisions:
  - title: "Production indicators positioned at centerY + 1.6"
    rationale: "Below health bars (centerY + 1.0), consistent spacing for visual hierarchy"
    impact: "Production progress visible without overlapping health bars"
  - title: "Amber (#fbbf24) for production progress bar"
    rationale: "Matches construction glow color for visual consistency"
    impact: "Clear association between construction and production states"
  - title: "3-letter abbreviations for unit types"
    rationale: "Compact display avoids clutter on small overlays"
    impact: "All 8 unit types fit in 36px wide progress bar"
  - title: "Empty queues render nothing"
    rationale: "Reduces visual clutter, shows only active production"
    impact: "Clean battlefield view, overlays appear/disappear as production starts/completes"
metrics:
  tasks: 2
  commits: 2
  duration: "1.6 min"
  completed: "2026-02-16"
---

# Phase 15 Plan 06: Production Queue Visualization Summary

Production queues now render as amber progress bars on buildings with active unit production.

## One-liner

Html overlays with amber progress bars and abbreviated unit labels show production progress on buildings with non-empty queues.

## What Was Built

### ProductionIndicators Component

**Component structure:**
- Read `productionQueues` and `buildings` from `gameStore` via `useGameStore`
- Filter queues with `queue.length > 0` (only render active production)
- Map to building positions using `getBuildingCenter()` helper
- Type narrow with `.filter((ind): ind is NonNullable<typeof ind> => ind !== null)` for TypeScript strictness

**Visual design:**
- **Progress bar:** 36px × 3px, dark background (#1a202c), amber fill (#fbbf24)
- **Current progress:** 0-100% width from `current_progress` field
- **Unit label:** 7px font, light gray (#e2e8f0), abbreviated unit name (e.g., "Mar" for Marine)
- **Queue count:** If queue has > 1 item, show "+N" (e.g., "Mar +2" for Marine with 2 more queued)

**Positioning:**
- Overlay at `getBuildingCenter(building)` position
- Y offset: `centerY + 1.6` (below health bars at `centerY + 1.0`)
- Uses `@react-three/drei` `Html` component with `sprite` mode for billboard effect

**Unit abbreviations:**
```typescript
Worker: 'Wkr', Marine: 'Mar', Marauder: 'Mrd', Tank: 'Tnk',
Firebat: 'Fbt', Scout: 'Sct', Disruptor: 'Dis', Sniper: 'Snp'
```

### Battlefield Integration

**Updated render tree:**
```tsx
<Terrain />
<MineralPatches />
<Buildings />
<Units />
<ControlPoints />
<ResourceNodes />
<HealthBars />
<ProductionIndicators /> ← NEW
```

**Order rationale:** Production indicators are Html overlays like HealthBars, so placed together at end of render tree. CSS z-ordering handles overlap, not Three.js render order.

## Deviations from Plan

None - plan executed exactly as written.

## Decisions Made

**1. Type narrowing with custom type guard**
- **Context:** `.filter(Boolean)` doesn't narrow types in TypeScript strict mode
- **Decision:** Use `.filter((ind): ind is NonNullable<typeof ind> => ind !== null)`
- **Impact:** TypeScript compiles clean, no `possibly null` errors

**2. No useFrame hook**
- **Context:** Production queue data only changes on tick updates (via `updateFromObservation`)
- **Decision:** Rely on React re-renders from zustand state changes, not per-frame updates
- **Rationale:** Production progress updates are discrete (per tick), not continuous like unit movement
- **Impact:** Simpler component, no animation overhead

**3. Fallback for unknown unit types**
- **Context:** `UNIT_ABBREV` might not have entry for unit type (future expansion)
- **Decision:** Use `ind.queue[0]?.substring(0, 3)` as fallback
- **Impact:** Graceful degradation for unknown unit types

## Testing & Verification

**TypeScript compilation:**
```bash
npx tsc --noEmit
# ✅ No errors
```

**Production build:**
```bash
npm run build
# ✅ Built in 2.00s
# dist/assets/index-D7UaZNHh.js: 1,096.86 kB (gzip: 305.23 kB)
```

**Key link verification:**
```bash
grep -n "productionQueues" viewer/src/components/ProductionIndicators.tsx
# 17:  const productionQueues = useGameStore((s) => s.productionQueues);
# 20:  const indicators = Object.values(productionQueues)

grep -n "ProductionIndicators" viewer/src/components/Battlefield.tsx
# 8:import ProductionIndicators from './ProductionIndicators';
# 20:      <ProductionIndicators />
```

**Must-have verification:**

| Must-Have | Status | Evidence |
|-----------|--------|----------|
| Buildings with active queues show progress bar | ✅ | `.filter((q) => q.queue.length > 0)` |
| Progress bar updates as current_progress changes | ✅ | `width: ${ind.current_progress}%` |
| Empty queues render nothing | ✅ | Early filter removes queues with length 0 |
| ProductionIndicators.tsx provides production queue visualization | ✅ | Component created with productionQueues access |
| Battlefield.tsx includes ProductionIndicators | ✅ | Import + render tree integration |
| useGameStore((s) => s.productionQueues) pattern | ✅ | Line 17 of ProductionIndicators.tsx |
| useGameStore((s) => s.buildings) pattern | ✅ | Line 18 of ProductionIndicators.tsx |
| import ProductionIndicators pattern | ✅ | Line 8 of Battlefield.tsx |

## Architecture & Patterns

**Data flow:**
```
gameStore.productionQueues (updated by ReplayPlayer/WebSocket)
  ↓
ProductionIndicators reads via useGameStore
  ↓
Filter for non-empty queues
  ↓
Map to building positions via getBuildingCenter
  ↓
Render Html overlays with progress bars
```

**Reused patterns from phase:**
- `Html` component from `@react-three/drei` (same as HealthBars.tsx)
- `getBuildingCenter()` helper for position calculation (from Buildings.tsx)
- `useGameStore` selector pattern for efficient re-rendering

**New patterns introduced:**
- Unit type abbreviation dictionary for compact display
- Queue count badge for multi-item production queues
- Y-offset stacking for multiple overlay types (health + production)

## Next Phase Readiness

**Phase 16 (Spectator Mode) can proceed:**
- ✅ All viewer components complete (units, buildings, resources, production)
- ✅ Full v2.0 protocol visualization implemented
- ✅ Ready for spectator mode implementation

**No blockers or concerns.**

## Task Breakdown

| Task | Name | Commit | Files Modified |
|------|------|--------|----------------|
| 1 | Create ProductionIndicators component | ffd5765 | ProductionIndicators.tsx |
| 2 | Wire ProductionIndicators into Battlefield | cf703b0 | Battlefield.tsx |

**Total commits:** 2 (both task commits)
**Execution time:** 1.6 minutes
**Files created:** 1 (ProductionIndicators.tsx)
**Files modified:** 1 (Battlefield.tsx)

## Code Metrics

**ProductionIndicators.tsx:**
- Lines: 70
- Imports: 3 (Html, useGameStore, getBuildingCenter)
- Exports: 1 (default component)
- Constants: 1 (UNIT_ABBREV dictionary)
- zustand hooks: 2 (productionQueues, buildings)

**Battlefield.tsx changes:**
- Lines added: 2 (+import, +component render)
- Render tree depth: unchanged (all siblings in single group)

## Visual Design Consistency

**Color palette alignment:**
- Progress bar background: `#1a202c` (matches health bar background)
- Progress bar fill: `#fbbf24` (amber, matches construction glow)
- Text color: `#e2e8f0` (light gray, matches UI text)

**Sizing consistency:**
- Health bars: 40px × 4px
- Production bars: 36px × 3px (slightly smaller, less visual weight)
- Both use `distanceFactor={15}` for consistent scaling with camera distance

**Positioning hierarchy:**
- Health bars: `centerY + 1.0`
- Production indicators: `centerY + 1.6`
- Clear vertical separation prevents overlap

## Known Limitations

**1. No per-building production visibility filtering**
- Current: All production queues in `gameStore` are rendered
- Reality: Protocol filters production queues to own team only (14-01 decision)
- Impact: None for agents (only see own production), could show enemy production for spectators in full perspective

**2. No building destruction handling**
- Current: Relies on `buildings[q.building_id]` lookup returning undefined
- Impact: Production indicators disappear when building is removed from gameStore (correct behavior)

**3. Queue display limited to first item**
- Current: Shows only `queue[0]` unit type with count of remaining items
- Alternative: Could show all queued unit types in sequence
- Rationale: Compact display prioritized over full queue visibility

**4. Static progress bar width**
- Current: 36px fixed width regardless of building size
- Impact: Consistent sizing, but large buildings (TownHall) have smaller relative indicators

None of these are issues requiring immediate fixes - all are acceptable tradeoffs for the current design.

---

**Status:** ✅ Complete
**Phase 15 progress:** 6/6 plans (100%)
