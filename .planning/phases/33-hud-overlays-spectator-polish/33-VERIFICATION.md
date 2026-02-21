---
phase: 33-hud-overlays-spectator-polish
verified: 2026-02-21T02:24:08Z
status: passed
score: 10/10 must-haves verified
re_verification: false
---

# Phase 33: HUD Overlays & Spectator Polish — Verification Report

**Phase Goal:** HUD Overlays & Spectator Polish — Army sidebar, kill feed, minimap, replay controls
**Verified:** 2026-02-21T02:24:08Z
**Status:** passed
**Re-verification:** No — initial verification

---

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Army sidebar shows unit counts per type for both teams during replay | VERIFIED | ArmySidebar.tsx:24-37 derives per-type counts via useMemo over gameStore.units; renders team-A (blue) and team-B (red) columns for all 9 unit types, skipping zero rows |
| 2 | Kill feed displays combat events (deaths, building destruction) during replay | VERIFIED | gameStore.ts:188-206 pushes unit_died and building_destroyed events to eventFeedStore via pushEntry; KillFeed.tsx subscribes to entries and renders them with team dot + icon + text |
| 3 | Kill feed auto-prunes old entries and caps visible count | VERIFIED | eventFeedStore.ts:34-36 ring-buffer caps at MAX_ENTRIES=20 (drop oldest); KillFeed.tsx:4,22 caps visible render at MAX_VISIBLE=8 |
| 4 | HUD components appear as overlays without blocking 3D canvas interaction | VERIFIED | HUD.css: hud-container has pointer-events:none; ArmySidebar.css and KillFeed.css each have pointer-events:none; Minimap.css has pointer-events:none; HUD.css adds pointer-events:auto overrides for each named class |
| 5 | Minimap displays unit and building positions on a 2D canvas during replay | VERIFIED | Minimap.tsx:14-45 useEffect draws buildings as 4x4 rects and alive units as radius-1.5 circles on HTML5 canvas 180x180 |
| 6 | Minimap shows team colors (blue for team A, red for team B) | VERIFIED | Minimap.tsx:28-38: buildings use #3b82f6/#ef4444; alive units use #60a5fa/#f87171 |
| 7 | Replay controls show time in MM:SS format alongside tick count | VERIFIED | ReplayControls.tsx:10-15 formatTime() converts tick/10 to MM:SS; line 120 renders "formatTime(replayTick) / formatTime(replayMaxTick) (T{replayTick})" |
| 8 | Default playback speed is 2x with speed options [1, 2, 4, 8] | VERIFIED | viewerStore.ts:29 playbackSpeed:2; ReplayControls.tsx:7 SPEED_OPTIONS=[1,2,4,8] |
| 9 | Match outcome displayed prominently in replay controls at end of match | VERIFIED | ReplayControls.tsx:26-84: subscribes to matchEnded/winner/winReason; renders match-outcome.win badge with winner name or match-outcome.draw badge |
| 10 | Keyboard shortcuts work: spacebar toggles pause, left/right arrows seek | VERIFIED | ReplayControls.tsx:31-58: useEffect attaches keydown listener in replay mode; Space calls togglePause(), ArrowLeft/Right call replayPlayer.seekToTick with ±50 tick step; cleanup on unmount |

**Score:** 10/10 truths verified

---

### Required Artifacts

| Artifact | Min Lines | Actual Lines | Exists | Substantive | Wired | Status |
|----------|-----------|--------------|--------|-------------|-------|--------|
| `viewer/src/store/eventFeedStore.ts` | — | 40 | YES | YES — real ring-buffer store with pushEntry/clear | YES — imported by gameStore.ts and KillFeed.tsx | VERIFIED |
| `viewer/src/components/ArmySidebar.tsx` | 30 | 64 | YES | YES — full useMemo derivation + JSX render | YES — imported and rendered in HUD.tsx | VERIFIED |
| `viewer/src/components/ArmySidebar.css` | — | 84 | YES | YES — complete positioning and team-color rules | YES — imported in ArmySidebar.tsx | VERIFIED |
| `viewer/src/components/KillFeed.tsx` | 30 | 40 | YES | YES — subscribes to store, renders 8 entries with animation | YES — imported and rendered in HUD.tsx | VERIFIED |
| `viewer/src/components/KillFeed.css` | — | 67 | YES | YES — feed positioning, dot colors, feedSlideIn keyframe | YES — imported in KillFeed.tsx | VERIFIED |
| `viewer/src/components/Minimap.tsx` | 40 | 52 | YES | YES — canvas ref, useEffect redraw on state change | YES — imported and rendered in HUD.tsx | VERIFIED |
| `viewer/src/components/Minimap.css` | — | 15 | YES | YES — fixed positioning, overflow:hidden, border | YES — imported in Minimap.tsx | VERIFIED |
| `viewer/src/components/ReplayControls.tsx` | — | 139 | YES | YES — full CSS-based component, no inline styles object | YES — rendered from App/HUD (pre-existing wiring) | VERIFIED |
| `viewer/src/components/ReplayControls.css` | — | 143 | YES | YES — all expected classes present | YES — imported in ReplayControls.tsx | VERIFIED |

---

### Key Link Verification

#### Plan 33-01 Key Links

| From | To | Via | Pattern | Status |
|------|----|-----|---------|--------|
| `gameStore.ts` | `eventFeedStore.ts` | pushEntry calls in updateFromObservation | `useEventFeedStore.getState().pushEntry` | WIRED — lines 190 and 198, for unit_died and building_destroyed |
| `ArmySidebar.tsx` | `gameStore.ts` | useGameStore selector for units | `useGameStore.*units` | WIRED — line 18 `useGameStore((s) => s.units)` |
| `KillFeed.tsx` | `eventFeedStore.ts` | useEventFeedStore selector for entries | `useEventFeedStore.*entries` | WIRED — line 19 `useEventFeedStore((s) => s.entries)` |
| `HUD.tsx` | `ArmySidebar.tsx` | import and render | `import.*ArmySidebar` | WIRED — line 5 import, line 23 `<ArmySidebar />` |

#### Plan 33-02 Key Links

| From | To | Via | Pattern | Status |
|------|----|-----|---------|--------|
| `Minimap.tsx` | `gameStore.ts` | useGameStore selectors for units, buildings, mapWidth, mapHeight | `useGameStore.*(units\|buildings\|mapWidth\|mapHeight)` | WIRED — lines 9-12, all four selectors present |
| `ReplayControls.tsx` | `viewerStore.ts` | useViewerStore selectors and actions | `useViewerStore` | WIRED — 9 separate selector/action subscriptions |
| `HUD.tsx` | `Minimap.tsx` | import and render | `import.*Minimap` | WIRED — line 7 import, line 25 `<Minimap />` |

---

### Additional Wiring Verified

| Connection | Location | Status |
|------------|----------|--------|
| `gameStore.ts` reset clears eventFeedStore | gameStore.ts:234 `useEventFeedStore.getState().clear()` | WIRED |
| `gameStore.ts` imports eventFeedStore | gameStore.ts:12 `import { useEventFeedStore } from './eventFeedStore'` | WIRED |
| `ReplayControls.tsx` subscribes to matchEnded/winner/winReason | lines 26-28, gameStore selectors | WIRED |
| `ReplayControls.tsx` keyboard shortcuts cleanup | lines 56-57 `return () => window.removeEventListener(...)` | WIRED |

---

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `ArmySidebar.tsx` | 53 | `return null` | Info | Intentional — hides rows where both teams have zero units |
| `KillFeed.tsx` | 24 | `return null` | Info | Intentional — hides component when no entries exist |
| `ReplayControls.tsx` | 62 | `return null` | Info | Intentional — component is hidden in live (non-replay) mode |

No blockers. All `return null` instances are legitimate conditional rendering guards, not stubs.

---

### Human Verification Required

The following behaviors require a human to confirm during actual replay playback:

#### 1. Army Sidebar Unit Count Accuracy

**Test:** Load a replay JSON, advance a few ticks, observe the army sidebar.
**Expected:** Per-type unit rows appear with accurate blue (team A) and red (team B) counts. Rows with zero units for both teams are hidden. Resources (M/G/S) update each tick.
**Why human:** The unit_type field key used in ArmySidebar (`unit.unit_type`) must match what the game protocol actually sends. Cannot verify the field name contract without running data through the pipeline.

#### 2. Kill Feed Entries Appear During Combat

**Test:** Load a replay JSON that includes combat, play through a section where units die or buildings are destroyed.
**Expected:** Kill feed entries appear on the right side with team-colored dots, event icons (skull/house), text like "Marine destroyed" or "Barracks razed", and a tick number. Entries slide in from the right.
**Why human:** The event detection diff logic depends on the actual replay data shape. Structural code is correct but live feed population requires real data flow.

#### 3. Minimap Renders Correct Positions

**Test:** Load a replay with known unit positions, compare minimap dots to 3D viewport.
**Expected:** Blue dots (team 0) and red dots (team 1) appear at positions that correspond to unit positions on the 3D map.
**Why human:** Scale calculation `MINIMAP_SIZE / Math.max(mapWidth, mapHeight)` correctness and coordinate orientation can only be confirmed visually.

#### 4. Keyboard Shortcuts Respond Correctly

**Test:** During replay playback, press Spacebar, ArrowLeft, ArrowRight.
**Expected:** Spacebar toggles play/pause. ArrowLeft seeks back 5 seconds (50 ticks at 10 ticks/sec). ArrowRight seeks forward 5 seconds.
**Why human:** Keyboard event interaction with the document focus state cannot be verified statically.

#### 5. No Z-Index or Overlap Issues

**Test:** Load a replay and observe all five HUD components simultaneously.
**Expected:** Scoreboard (top-center), ArmySidebar (left-center), KillFeed (right-center), Minimap (bottom-left), ReplayControls (bottom bar) all coexist without overlap.
**Why human:** Visual layout with actual window dimensions cannot be verified statically.

---

## Summary

All 10 observable truths from Plans 33-01 and 33-02 are verified against the actual codebase. All 9 required artifacts exist, are substantive (above minimum line counts, no stub patterns), and are correctly wired into the system. All 7 key links specified in both plan frontmatters are confirmed present in the source files. The eventFeedStore ring buffer, gameStore event push pipeline, HUD component assembly, viewerStore default-2x change, and ReplayControls CSS extraction are all implemented as designed.

Five items require human verification during live replay playback, primarily around visual correctness and data flow with actual replay JSON files.

---

_Verified: 2026-02-21T02:24:08Z_
_Verifier: Claude (gsd-verifier)_
