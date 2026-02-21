---
phase: 33-hud-overlays-spectator-polish
plan: 02
subsystem: viewer-hud
tags: [canvas, minimap, replay-controls, keyboard-shortcuts, css]
depends_on:
  requires: [33-01]
  provides: [minimap-component, polished-replay-controls, default-2x-speed]
  affects: []
tech_stack:
  added: []
  patterns: [canvas-2d-rendering, keyboard-shortcut-hooks, css-extraction]
key_files:
  created:
    - viewer/src/components/Minimap.tsx
    - viewer/src/components/Minimap.css
    - viewer/src/components/ReplayControls.css
  modified:
    - viewer/src/components/ReplayControls.tsx
    - viewer/src/store/viewerStore.ts
    - viewer/src/components/HUD.tsx
    - viewer/src/components/HUD.css
decisions:
  - Default playback speed is 2x (BALN-02) with options [1, 2, 4, 8]
  - Minimap uses HTML5 Canvas 2D (not Three.js) for simplicity and performance
  - Time displayed as MM:SS with tick count in parentheses for both human and technical readability
  - Keyboard shortcuts only active in replay mode, ignored when typing in inputs
metrics:
  duration: 2m
  completed: 2026-02-20
---

# Phase 33 Plan 02: Minimap and Replay Controls Polish Summary

2D canvas minimap showing unit/building positions in team colors, polished replay controls with CSS extraction, MM:SS time formatting, [1,2,4,8] speed options with 2x default, keyboard shortcuts (space/arrows), and match outcome badge display.

## What Was Done

### Task 1: Minimap component with 2D canvas (VHUD-03)
- Created `Minimap.tsx` with 180x180 HTML5 canvas rendering unit dots and building squares
- Team colors: blue (#3b82f6/#60a5fa) for team 0, red (#ef4444/#f87171) for team 1
- Buildings drawn as 4x4 filled rectangles, alive units as radius-1.5 circles
- Fine-grained zustand selectors: units, buildings, mapWidth, mapHeight
- useEffect redraws on every state change (~10Hz in replay mode)
- CSS: fixed bottom-left at 70px above replay controls bar, with box-shadow and border

### Task 2: ReplayControls polish (VHUD-04 + BALN-02)
- Changed default `playbackSpeed` from 1 to 2 in viewerStore (BALN-02)
- Updated speed options from [0.5, 1, 2, 4] to [1, 2, 4, 8]
- Added `formatTime()` helper converting ticks to MM:SS format (tick / 10 = seconds)
- Extracted all inline styles to ReplayControls.css (143 lines)
- Active speed badge with distinct #4299e1 background
- Match outcome display: green "Wins" badge for winner, yellow "Draw" badge for draws
- Keyboard shortcuts via useEffect keydown listener:
  - Spacebar: toggle pause
  - ArrowLeft: seek -50 ticks
  - ArrowRight: seek +50 ticks
  - Cleanup on unmount, ignores input/textarea focus

### Task 3: HUD integration
- Added `<Minimap />` import and render in HUD.tsx after KillFeed
- Added `.hud-container .minimap { pointer-events: auto; }` to HUD.css
- Full HUD component lineup: Scoreboard, FogOfWarToggle, ArmySidebar, KillFeed, Minimap

## Data Flow

```
gameStore.units/buildings/mapWidth/mapHeight -> Minimap canvas rendering
viewerStore.playbackSpeed/isPaused/replayTick -> ReplayControls display + controls
useGameStore.matchEnded/winner/winReason -> ReplayControls outcome badge
keydown events -> useViewerStore.togglePause / replayPlayer.seekToTick
```

## Commits

| Task | Commit | Description |
|------|--------|-------------|
| 1 | fb18634 | Create Minimap component with 2D canvas |
| 2 | 609d806 | Polish ReplayControls with CSS, time formatting, keyboard shortcuts |
| 3 | b34fa80 | Mount Minimap in HUD container |

## Deviations from Plan

None - plan executed exactly as written.

## Verification Results

- `tsc --noEmit`: PASS (no type errors)
- `npm run build`: PASS (production build successful)
- Artifact line counts: Minimap.tsx 52 lines (min 40), ReplayControls.tsx 139 lines
- key_links verified: Minimap->gameStore, ReplayControls->viewerStore, HUD->Minimap imports confirmed
- viewerStore default playbackSpeed: 2 (confirmed)

## Requirements Coverage (Phase 33 Complete)

| Requirement | Plan | Status |
|------------|------|--------|
| VHUD-01: Army sidebar with unit counts | 33-01 | Done |
| VHUD-02: Kill feed with combat events | 33-01 | Done |
| VHUD-03: Minimap with unit/building positions | 33-02 | Done |
| VHUD-04: Replay controls polish | 33-02 | Done |
| BALN-02: Default 2x playback speed | 33-02 | Done |

## Next Phase Readiness

Phase 33 (HUD Overlays & Spectator Polish) is fully complete. All 5 requirements met across plans 01 and 02.
