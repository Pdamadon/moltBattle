---
phase: 38-fog-of-war-visuals
verified: 2026-02-23T19:48:02Z
status: human_needed
score: 4/4 must-haves verified
human_verification:
  - test: "Switch to Team A or Team B perspective in a live match and observe terrain darkening"
    expected: "Terrain tiles outside the team's visibility grid render at approximately 15% brightness relative to lit tiles; the transition is visible and covers a meaningful portion of the map"
    why_human: "The fog shader runs on GPU; static analysis confirms the pipeline is wired but cannot confirm the render output or brightness level is perceptually correct"
  - test: "Switch from team perspective to Full (observer) perspective in a live match"
    expected: "All terrain returns to full brightness immediately with no dark regions; enemy units previously hidden become visible"
    why_human: "Requires a live server connection to generate a visibility_grid payload; the empty-grid fallback path is code-verified but the reconnect + server response cannot be tested statically"
  - test: "Verify no WebGL console errors on load and during perspective switching"
    expected: "No THREE.js texture format warnings, no shader compilation errors, no 'needsUpdate' warnings in browser console"
    why_human: "Shader compatibility (THREE.RedFormat, UnsignedByteType) with the GPU/driver stack cannot be verified without running the app"
---

# Phase 38: Fog of War Visuals Verification Report

**Phase Goal:** The viewer renders team vision as a visual layer — darkening unexplored terrain and hiding enemy units outside team vision
**Verified:** 2026-02-23T19:48:02Z
**Status:** human_needed
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | When viewing from team_0 or team_1 perspective, terrain tiles outside the team visibility grid are visually darkened | VERIFIED | `Terrain.tsx` has module-scope `fogData` (Uint8Array) + `fogTexture` (DataTexture, RedFormat), `uFogTexture` uniform in CSM shader, GLSL `texture2D(uFogTexture, fogUV).r` sampling, `mix(0.15, 1.0, visibility)` fog factor applied to `csm_DiffuseColor.rgb`, all synced from `gameStore.visibilityGrid` each frame via `useFrame` |
| 2 | When viewing from full (observer) perspective, all terrain is fully visible with no fog darkening | VERIFIED | `useFrame` explicitly checks `visibilityGrid.length === 0` and calls `fogData.fill(255)` (full brightness). `WebSocketClient.changePerspective('full')` reconnects, server sends no `visibility_grid`, store receives `[]`, fog shows full brightness. Empty-grid fallback path is direct and unconditional |
| 3 | Fog overlay updates each tick as units move and visibility changes | VERIFIED | `useFrame` hook in `Terrain.tsx` (lines 148-159) runs every render frame, reads `useGameStore.getState().visibilityGrid` via direct store access (no React subscription, no re-renders), updates fogData bytes, sets `fogTexture.needsUpdate = true` to sync GPU texture |
| 4 | Enemy units not in team vision do not appear (server already handles this; viewer trusts the filtered entity list) | VERIFIED | `protocol.ts` line 87 documents "only fog-visible units included" in `UnitSnapshot`. `WebSocketClient` sends `perspective` field in `spectate` message on connect. `FogOfWar.tsx` calls `spectatorClient.changePerspective(p)` on perspective button click, triggering reconnect with new perspective so server sends the correctly filtered unit list. `Units.tsx` renders only what is in `gameStore.units` with no client-side filtering needed |

**Score:** 4/4 truths code-verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `viewer/src/store/gameStore.ts` | visibilityGrid field in interface, initialState, updateFromObservation | VERIFIED | Line 42: interface field `visibilityGrid: number[]`. Line 75: `initialState.visibilityGrid: []`. Line 276: `visibilityGrid: obs.visibility_grid \|\| []` in batch set call. 292 lines, no stubs, exported via `useGameStore` |
| `viewer/src/components/Terrain.tsx` | DataTexture fog overlay with CSM shader extension | VERIFIED | 304 lines. Module-scope `fogData` (Uint8Array, 96x96) at lines 25-26. `fogTexture` DataTexture with RedFormat/NearestFilter at lines 28-38. `uFogTexture` uniform in `terrainUniforms` useMemo at line 144. `uniform sampler2D uFogTexture` in GLSL at line 62. Fog sampling + darkening in fragment shader main() at lines 123-127. `useFrame` sync loop at lines 148-159 |
| `viewer/src/components/FogOfWar.tsx` | Perspective selector UI wired to spectatorClient | VERIFIED | 42 lines. Buttons for full/team_0/team_1 perspectives. `handleChange` calls `useViewerStore.getState().setPerspective(p)` and `spectatorClient.changePerspective(p)` for live mode. Imported and rendered in `HUD.tsx` |
| `viewer/src/types/protocol.ts` | visibility_grid optional field in ObserveMessage | VERIFIED | Line 55: `visibility_grid?: number[]` with comment "flat 96x96 array, 0=hidden 1=visible". `SpectatorClientMessage` includes `perspective: 'full' \| 'team_0' \| 'team_1'` |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `gameStore.ts` | `Terrain.tsx` | `useGameStore.getState().visibilityGrid` | WIRED | `Terrain.tsx` line 149: `const visibilityGrid = useGameStore.getState().visibilityGrid` inside `useFrame`. Reads store directly each frame (zero-subscription pattern). Value used in lines 150-155 to update fogData bytes |
| `Terrain.tsx` | CSM fragment shader | `uniform sampler2D uFogTexture` | WIRED | JS side: `uFogTexture: { value: fogTexture }` in `terrainUniforms` useMemo (line 144), passed to `CustomShaderMaterial uniforms={terrainUniforms}`. GLSL side: `uniform sampler2D uFogTexture` declaration (line 62), `texture2D(uFogTexture, fogUV).r` sampling (line 124), result applied to `csm_DiffuseColor.rgb` (line 127) |
| `FogOfWar.tsx` | `WebSocketClient` | `spectatorClient.changePerspective(p)` | WIRED | `FogOfWar.tsx` line 14: `spectatorClient.changePerspective(p)` called in `handleChange` when mode is `'live'`. `changePerspective` in `WebSocketClient.ts` (line 147-153) disconnects and reconnects with new perspective, sending `spectate` message to server with updated perspective field |
| `HUD.tsx` | `FogOfWarToggle` | import + JSX render | WIRED | `HUD.tsx` line 4: `import FogOfWarToggle from './FogOfWar'`. Line 22: `<FogOfWarToggle />` rendered in HUD container. HUD is shown when connected or in replay mode |
| `updateFromObservation` | `visibilityGrid` store field | `obs.visibility_grid \|\| []` | WIRED | `gameStore.ts` line 276: `visibilityGrid: obs.visibility_grid \|\| []` included in the single `set({...})` batch call. Fallback `[]` correctly triggers full-visibility mode in Terrain's useFrame |

### Requirements Coverage

| Requirement | Status | Blocking Issue |
|-------------|--------|----------------|
| VIS-06: Terrain outside team vision is visually darkened | SATISFIED (code-verified; human visual check needed) | None — pipeline is complete end-to-end |
| VIS-07: Enemy units not in team vision are hidden from 3D scene | SATISFIED (server-side; viewer trusts filtered list) | None — server filters per `perspective`, viewer renders received units |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| No anti-patterns found | — | — | — | — |

No TODOs, FIXMEs, placeholder content, empty handlers, or stub patterns were found in any of the key files (`gameStore.ts`, `Terrain.tsx`, `FogOfWar.tsx`, `WebSocketClient.ts`).

### Human Verification Required

#### 1. Team Perspective Terrain Darkening

**Test:** Start a live match, connect the viewer in Team A perspective. Observe the terrain.
**Expected:** Terrain tiles outside Team A's unit visibility are rendered at approximately 15% brightness (distinctly dark but not fully black). The terrain near Team A's units is full brightness. The contrast between visible and fogged terrain is unambiguous.
**Why human:** The fog shader runs on GPU. Static analysis confirms the `mix(0.15, 1.0, visibility)` math is wired correctly, but perceptual correctness (correct UV mapping, correct grid orientation, absence of texture artifacts) requires a live render.

#### 2. Observer Mode Full Terrain

**Test:** With a live match running in team view, click the "Full" button in the HUD perspective toggle.
**Expected:** All terrain returns to full brightness immediately. No dark regions persist. Enemy units that were hidden in team view become visible.
**Why human:** The reconnect flow (`changePerspective → disconnect → connect`) requires a live server. The `fogData.fill(255)` fallback path is code-verified, but the round-trip (server acks the full-view spectate, sends observe without visibility_grid, store sets `[]`, useFrame fills 255) must be confirmed live.

#### 3. No WebGL Console Errors

**Test:** Open browser DevTools console during the full verification session above.
**Expected:** No THREE.js warnings about deprecated texture formats, no shader compilation errors, no "texture needs update" warnings, no missing uniform warnings.
**Why human:** `THREE.RedFormat` + `UnsignedByteType` compatibility depends on the GPU and driver stack. Cannot verify statically.

### Gaps Summary

No gaps found. All four observable truths are fully wired at the code level:

- The `visibilityGrid` field travels from server (via `ObserveMessage.visibility_grid`) through `gameStore.updateFromObservation` into the store's state.
- `Terrain.tsx` reads it per-frame via `useGameStore.getState()` inside `useFrame` (zero React re-renders), writes to a module-scope `Uint8Array`, and sets `fogTexture.needsUpdate = true`.
- The CSM fragment shader declares `uniform sampler2D uFogTexture`, samples it at the world-space UV `vWorldPos / 96.0`, and applies `mix(0.15, 1.0, visibility)` to `csm_DiffuseColor.rgb`.
- The perspective toggle UI (`FogOfWar.tsx`) is rendered in the HUD and calls `spectatorClient.changePerspective(p)` on click, triggering server reconnect with the new perspective which controls what visibility_grid (and entity list) the server sends.
- The empty-grid fallback (`visibilityGrid.length === 0 → fogData.fill(255)`) correctly handles observer mode and replay mode.

Human verification is required only to confirm GPU render output and live network round-trip behavior.

---

_Verified: 2026-02-23T19:48:02Z_
_Verifier: Claude (gsd-verifier)_
