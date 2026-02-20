---
phase: 29-viewer-cleanup-win-condition
verified: 2026-02-20T20:43:01Z
status: passed
score: 11/11 must-haves verified
---

# Phase 29: Viewer Cleanup & Win Condition Verification Report

**Phase Goal:** Dead VP code removed; scoreboard shows building counts
**Verified:** 2026-02-20T20:43:01Z
**Status:** passed
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| #  | Truth                                                                              | Status     | Evidence                                                                               |
|----|------------------------------------------------------------------------------------|------------|----------------------------------------------------------------------------------------|
| 1  | ControlPoints component no longer exists in the viewer                             | VERIFIED   | `ls viewer/src/components/ControlPoints.tsx` → MISSING; no import in Battlefield.tsx  |
| 2  | No references to VP, control_points, or finalVp remain in protocol types or store  | VERIFIED   | grep for `finalVp\|final_vp\|"vp"` → NO_MATCHES; grep for `ControlPoint\|control_point` → NO_MATCHES; grep for `controlPoints\b` → NO_MATCHES |
| 3  | ObserveMessage has building_counts field instead of vp and control_points          | VERIFIED   | protocol.ts line 52: `building_counts: [number, number];` — no vp/control_points fields present |
| 4  | MatchEndMessage has building_counts, unit_counts, reason as string, winner as nullable | VERIFIED | protocol.ts lines 69-75: `winner: number \| null`, `reason: string`, `building_counts: [number, number]`, `unit_counts: [number, number]` |
| 5  | Old replays (missing building_counts) load without errors                          | VERIFIED   | ReplayPlayer.ts line 261: `const buildingsArray = snapshot.buildings \|\| [];` — graceful default; buildingCounts returns [0,0] when buildings absent |
| 6  | Replay player derives building_counts from snapshot.buildings array                | VERIFIED   | ReplayPlayer.ts lines 260-267: explicit loop counting non-constructing buildings per team |
| 7  | Scoreboard displays building count per team as the win condition indicator          | VERIFIED   | Scoreboard.tsx renders `{buildingCounts[0]}` and `{buildingCounts[1]}` with "Buildings" label |
| 8  | No VP display remains in the scoreboard                                            | VERIFIED   | Scoreboard.tsx has no `vp` references; Scoreboard.css has no `.vp` class              |
| 9  | HealthBars does not call useState inside useFrame (no 60fps React re-renders)      | VERIFIED   | grep `useState` in HealthBars.tsx → NO_MATCHES; useFrame only calls `groupRef.current.position.set()` |
| 10 | Health bars still track unit and building positions smoothly                       | VERIFIED   | UnitHealthBar uses `useRef<THREE.Group>` + `useFrame` for unit interpolation; buildings use static `position` prop |
| 11 | Match winner display still works on match end                                      | VERIFIED   | Scoreboard.tsx lines 19-23: conditional on `matchEnded`, handles `winner !== null` (team label) and `winner === null` (Draw) |

**Score:** 11/11 truths verified

### Required Artifacts

| Artifact                                        | Expected                                      | Status     | Details                                                               |
|-------------------------------------------------|-----------------------------------------------|------------|-----------------------------------------------------------------------|
| `viewer/src/types/protocol.ts`                  | Contains `building_counts`                    | VERIFIED   | 141 lines; `building_counts` at lines 52 and 73; no VP/CP fields     |
| `viewer/src/store/gameStore.ts`                 | Contains `buildingCounts`                     | VERIFIED   | 147 lines; `buildingCounts` in interface (line 26), initialState (line 60), updateFromObservation (line 124) |
| `viewer/src/components/Battlefield.tsx`         | No ControlPoints import/usage                 | VERIFIED   | 21 lines; imports only Terrain, MineralPatches, Buildings, Units, ResourceNodes, HealthBars, ProductionIndicators |
| `viewer/src/systems/ReplayPlayer.ts`            | Contains `building_counts`                    | VERIFIED   | Lines 260-281: derivation logic and ObserveMessage construction with `building_counts: buildingCounts` |
| `viewer/src/components/Scoreboard.tsx`          | Contains `buildingCounts`                     | VERIFIED   | 32 lines; `buildingCounts` selector at line 5, rendered at lines 14 and 26 |
| `viewer/src/components/Scoreboard.css`          | Contains `building-count`                     | VERIFIED   | 87 lines; `.building-count` class at lines 26, 30, 42 — no `.vp` class present |
| `viewer/src/components/HealthBars.tsx`          | Contains `useRef`, no `useState`              | VERIFIED   | 143 lines; `useRef` at line 17 (inside UnitHealthBar); no `useState` anywhere |
| `viewer/src/components/ControlPoints.tsx`       | Must NOT exist                                | VERIFIED   | File is absent (MISSING) — deletion confirmed                         |

### Key Link Verification

| From                                      | To                                      | Via                                                  | Status  | Details                                                                          |
|-------------------------------------------|-----------------------------------------|------------------------------------------------------|---------|----------------------------------------------------------------------------------|
| `viewer/src/systems/ReplayPlayer.ts`      | `viewer/src/types/protocol.ts`          | ObserveMessage construction with building_counts     | WIRED   | Lines 269-284: full ObserveMessage object constructed and passed to `updateFromObservation` |
| `viewer/src/store/gameStore.ts`           | `viewer/src/types/protocol.ts`          | Updated ObserveMessage/MatchEndMessage types         | WIRED   | gameStore imports `ObserveMessage`, `MatchEndMessage`; reads `obs.building_counts` and `msg.winner` (nullable) |
| `viewer/src/components/Scoreboard.tsx`    | `viewer/src/store/gameStore.ts`         | useGameStore selector for buildingCounts             | WIRED   | Line 5: `const buildingCounts = useGameStore((s) => s.buildingCounts);` — selector + render at lines 14/26 |
| `viewer/src/components/HealthBars.tsx`    | `viewer/src/systems/Interpolator.ts`    | useRef + useFrame position updates without useState  | WIRED   | UnitHealthBar: `groupRef = useRef<THREE.Group>`, `useFrame` calls `groupRef.current.position.set(pos.x, heightOffset, pos.y)` — no setState anywhere |

### Requirements Coverage

| Requirement                              | Status    | Blocking Issue |
|------------------------------------------|-----------|----------------|
| VP/control-point code removed from viewer | SATISFIED | None           |
| Scoreboard shows building counts          | SATISFIED | None           |
| HealthBars 60fps re-render anti-pattern fixed | SATISFIED | None        |
| TypeScript compilation succeeds          | SATISFIED | `npx tsc --noEmit` → zero errors |

### Anti-Patterns Found

None. No TODO/FIXME/placeholder comments in any of the modified files. No stub return patterns. No useState calls inside useFrame.

### Human Verification Required

Two items benefit from human testing but do not block goal assessment:

**1. Scoreboard visual rendering in browser**

Test: Open the viewer with an active match or replay and observe the scoreboard.
Expected: Two columns showing building counts (integers) labeled "Buildings" in blue (Team A) and red (Team B), with tick counter in the center.
Why human: Visual layout and color correctness cannot be verified programmatically.

**2. Health bar smooth tracking during replay playback**

Test: Load a replay and scrub through it; observe unit health bars.
Expected: Unit health bars smoothly follow unit positions at 60fps without jank. Building health bars remain stationary above buildings.
Why human: 60fps smoothness and absence of jitter require visual observation; no programmatic framerate check exists.

### Gaps Summary

No gaps. All 11 observable truths are satisfied by substantive, wired artifacts. TypeScript compilation produces zero errors. The ControlPoints component is deleted and has no remaining references. VP/control_points/finalVp fields are absent from all viewer TypeScript sources. The building_counts data flows correctly from ReplayPlayer through protocol types into gameStore and is rendered by Scoreboard. HealthBars uses useRef + direct Three.js mutation in useFrame — no useState calls exist anywhere in the file.

---

_Verified: 2026-02-20T20:43:01Z_
_Verifier: Claude (gsd-verifier)_
