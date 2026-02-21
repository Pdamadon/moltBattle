---
phase: 33-hud-overlays-spectator-polish
plan: 01
subsystem: viewer-hud
tags: [zustand, react, hud, overlay, kill-feed, army-sidebar]
depends_on:
  requires: [32-combat-visual-feedback]
  provides: [event-feed-store, army-sidebar-component, kill-feed-component]
  affects: [33-02]
tech_stack:
  added: []
  patterns: [ring-buffer-store, derived-data-useMemo, event-pipeline-extension]
key_files:
  created:
    - viewer/src/store/eventFeedStore.ts
    - viewer/src/components/ArmySidebar.tsx
    - viewer/src/components/ArmySidebar.css
    - viewer/src/components/KillFeed.tsx
    - viewer/src/components/KillFeed.css
  modified:
    - viewer/src/store/gameStore.ts
    - viewer/src/components/HUD.tsx
    - viewer/src/components/HUD.css
decisions:
  - Event feed store is separate zustand store (not gameStore extension) for concern separation
  - Ring buffer max 20 entries with FIFO drop for memory bound
  - Kill feed shows max 8 visible entries, newest on top
  - Unicode symbols for event type icons (skull for death, house for building)
  - ArmySidebar includes compact resource summary (minerals/gas/supply) above unit counts
metrics:
  duration: 3m
  completed: 2026-02-20
---

# Phase 33 Plan 01: Event Feed, Army Sidebar, Kill Feed Summary

Event feed data pipeline with ring-buffer zustand store, army composition sidebar with per-type unit counts and resource summary, and kill feed overlay with team-colored combat event display.

## What Was Done

### Task 1: eventFeedStore + gameStore wiring
- Created `eventFeedStore.ts` with `FeedEntry` interface, `pushEntry` (auto-id, auto-timestamp, max 20 ring buffer), and `clear` actions
- Modified `gameStore.ts` to import eventFeedStore and push `unit_died` / `building_destroyed` events from the existing vfxEvents array
- Added `clear()` call in gameStore `reset` action

### Task 2: ArmySidebar and KillFeed components
- `ArmySidebar.tsx`: Subscribes to `gameStore.units` via fine-grained selector, derives per-type counts with `useMemo`, renders team-A (blue) and team-B (red) counts for all 9 unit types (only rows with non-zero counts shown), includes compact resource summary row
- `KillFeed.tsx`: Subscribes to `eventFeedStore.entries`, renders most recent 8 entries newest-first with team color dot, event type icon, text, and tick number; slide-in CSS animation on entry
- CSS: Fixed positioning (sidebar left-center, kill feed right-center), semi-transparent dark backgrounds with blur, `pointer-events: none` on containers

### Task 3: HUD integration
- Added imports and rendering of `<ArmySidebar />` and `<KillFeed />` in `HUD.tsx`
- Added `pointer-events: auto` override rules in `HUD.css` for new components

## Data Flow

```
ObserveMessage -> gameStore.updateFromObservation()
                    |-> vfxEvents detection (existing)
                    |-> eventFeedStore.pushEntry() for unit_died/building_destroyed (NEW)
                    |-> state update (existing)

eventFeedStore.entries -> KillFeed component (selector subscription)
gameStore.units -> ArmySidebar component (selector + useMemo derivation)
```

## Commits

| Task | Commit | Description |
|------|--------|-------------|
| 1 | b801515 | Create eventFeedStore and wire gameStore event push |
| 2 | 7e314b1 | Create ArmySidebar and KillFeed components |
| 3 | ddfb3a8 | Mount ArmySidebar and KillFeed in HUD |

## Deviations from Plan

None - plan executed exactly as written.

## Verification Results

- `tsc --noEmit`: PASS (no type errors)
- `npm run build`: PASS (production build successful)
- key_links verified: all 4 required import/usage patterns confirmed via grep
- Artifact line counts: ArmySidebar.tsx 64 lines, KillFeed.tsx 40 lines (both above 30-line minimums)

## Next Phase Readiness

Plan 33-02 (Minimap + Replay Controls polish) can proceed. The event feed store and HUD container are ready for additional components.
