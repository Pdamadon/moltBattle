---
phase: 32-combat-visual-feedback
verified: 2026-02-21T00:08:05Z
status: passed
score: 12/12 must-haves verified
gaps: []
human_verification:
  - test: "Unit death particle burst appears in-game"
    expected: "When a unit dies, a team-colored (blue for team 0, red for team 1) particle burst appears at the unit's position and fades over 0.3-0.7s"
    why_human: "Cannot verify GPU particle emission visually via static analysis"
  - test: "Building destruction debris particles appear in-game"
    expected: "When a building is destroyed, an amber-to-brown debris burst appears at the building position and falls with gravity over 0.4-1.0s"
    why_human: "Cannot verify GPU particle emission visually via static analysis"
  - test: "Attack flash-lines render between attacker and target"
    expected: "When unit_under_attack or building_under_attack events fire, a brief team-colored line appears from the attacker to the target position and fades over ~0.25s"
    why_human: "Line visibility depends on interpolationBuffer having attacker positions at event time"
  - test: "Screen shake triggers on building destruction"
    expected: "The camera briefly shakes (yaw/pitch/roll) when a building is destroyed, then decays naturally without fighting the OrbitControls orbit behavior"
    why_human: "CameraShake + makeDefault interaction with OrbitControls can only be verified with runtime camera behavior"
  - test: "Bloom glow on particles"
    expected: "Death burst and debris particles glow with a halo effect due to intensity 2.5 / 2.0 (above Bloom luminanceThreshold=1)"
    why_human: "Post-processing Bloom glow is a visual effect only verifiable at runtime"
---

# Phase 32: Combat Visual Feedback — Verification Report

**Phase Goal:** Death effects, destruction animations, attack trails, screen shake
**Verified:** 2026-02-21T00:08:05Z
**Status:** PASSED
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|---------|
| 1 | VFX store exists and can receive/drain combat events | VERIFIED | `viewer/src/store/vfxStore.ts` exports `useVFXStore` and `CombatVFXEvent`; `pushEvents` accumulates and `drainEvents` atomically clears; 27 lines, no stubs |
| 2 | gameStore.updateFromObservation detects unit deaths via alive-state diff and pushes VFX events | VERIFIED | Lines 121-137 of `gameStore.ts`: compares `prevUnits[key]` vs incoming `unit.alive`, pushes `unit_died` events; uses `get()` (Zustand second argument) before `set()` |
| 3 | gameStore.updateFromObservation processes building_destroyed events from obs.events and pushes VFX events | VERIFIED | Lines 140-179 of `gameStore.ts`: iterates `obs.events`, handles `building_destroyed`, `unit_under_attack`, `building_under_attack`, pushes all to `useVFXStore.getState().pushEvents()` |
| 4 | ReplayPlayer.feedSnapshot passes snapshot events through instead of hardcoding empty array | VERIFIED | Line 275 of `ReplayPlayer.ts`: `events: (snapshot.events \|\| []).map((raw) => { ... })` — normalization via cast, not hardcoded `[]` |
| 5 | wawa-vfx is installed as a dependency | VERIFIED | `viewer/package.json` lists `"wawa-vfx": "^1.2.10"`; `viewer/node_modules/wawa-vfx/dist/` exists |
| 6 | Unit death triggers a team-colored particle burst at the death position (VFXC-01) | VERIFIED | `CombatVFX.tsx` line 40: `emitter.emit('deathBurst', 8, () => ({ ... colorStart: teamColor, colorEnd: '#333333' }))` where `teamColor` is `TEAM_COLORS[evt.team]`; `DeathEffects.tsx` mounts `VFXParticles name="deathBurst"` |
| 7 | Building destruction triggers a debris-style particle burst at the building position (VFXC-02) | VERIFIED | `CombatVFX.tsx` line 58: `emitter.emit('destructionDebris', 15, ...)` with amber (`#f59e0b`) to brown (`#3d2b1a`) colors; `DestructionEffects.tsx` mounts `VFXParticles name="destructionDebris"` with heavier gravity |
| 8 | Particle effects visibly glow via Bloom pipeline | VERIFIED | `DeathEffects.tsx` line 17: `intensity: 2.5`; `DestructionEffects.tsx` line 17: `intensity: 2.0`; both exceed Bloom `luminanceThreshold=1` in `Viewer.tsx` line 58; both use `AdditiveBlending` |
| 9 | CombatVFX component is mounted in the Battlefield scene tree | VERIFIED | `Battlefield.tsx` line 8: `import CombatVFX from './CombatVFX'`; line 20: `<CombatVFX />` inside `<group>` after `<ProductionIndicators />` |
| 10 | Attack events trigger brief visible flash-lines between attacker and target positions (VFXC-03) | VERIFIED | `AttackLines.tsx`: `forwardRef` + `useImperativeHandle` exposes `addAttackEvents`; resolves attacker from `interpolationBuffer`; `LINE_DURATION = 0.25`; `CombatVFX.tsx` line 84: filters attack events, calls `attackLinesRef.current.addAttackEvents(attackEvents)` |
| 11 | Building destruction triggers screen shake (VFXC-04) | VERIFIED | `CombatVFX.tsx` lines 89-91: `if (buildingDestroyedCount > 0 && shakeRef.current) { shakeRef.current.setIntensity(0.8); }`; `CameraShake` component mounted with `ref={shakeRef}` |
| 12 | Screen shake decays naturally and does not fight OrbitControls | VERIFIED | `CombatVFX.tsx` lines 104-115: `<CameraShake decay decayRate={0.65} intensity={0} ...>`; `Viewer.tsx` line 47: `<OrbitControls makeDefault ...>` — `makeDefault` is required for CameraShake/OrbitControls compatibility |

**Score:** 12/12 truths verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `viewer/src/store/vfxStore.ts` | VFX event store with push/drain pattern | VERIFIED | 27 lines; exports `useVFXStore`, `CombatVFXEvent`; `pushEvents`/`drainEvents` implemented; no stubs |
| `viewer/src/store/gameStore.ts` | Death detection + event forwarding to vfxStore | VERIFIED | 214 lines; imports `useVFXStore`, `CombatVFXEvent`; diff logic at lines 121-137; event processing at 140-179; push at 182-184 |
| `viewer/src/systems/ReplayPlayer.ts` | Events from replay snapshots passed to gameStore | VERIFIED | 309 lines; line 275 maps `snapshot.events` through normalization (not `[]`) |
| `viewer/src/components/CombatVFX.tsx` | Top-level VFX container with single drain consumer | VERIFIED | 118 lines; single `drainEvents()` call in `useFrame`; emits to both particle systems; wires AttackLines and CameraShake |
| `viewer/src/components/DeathEffects.tsx` | Unit death particle emitter using wawa-vfx | VERIFIED | 23 lines; `VFXParticles name="deathBurst"` with 200 budget, intensity 2.5, AdditiveBlending; declarative-only |
| `viewer/src/components/DestructionEffects.tsx` | Building destruction particle emitter using wawa-vfx | VERIFIED | 23 lines; `VFXParticles name="destructionDebris"` with 150 budget, intensity 2.0, heavier gravity; declarative-only |
| `viewer/src/components/AttackLines.tsx` | Flash-line rendering via Three.js LineSegments | VERIFIED | 152 lines; `forwardRef` + `useImperativeHandle` for `addAttackEvents`; pre-allocated `Float32Array` buffers; `LINE_DURATION = 0.25`; team-colored vertex fade; `AdditiveBlending` |
| `viewer/src/components/Battlefield.tsx` | Scene tree with CombatVFX included | VERIFIED | Imports `CombatVFX` at line 8; mounts `<CombatVFX />` at line 20 |
| `viewer/src/components/Viewer.tsx` | OrbitControls with makeDefault for CameraShake | VERIFIED | Line 47: `makeDefault` prop present on `<OrbitControls>`; Bloom pipeline at line 58 with `luminanceThreshold={1}` |
| `viewer/package.json` | wawa-vfx dependency installed | VERIFIED | `"wawa-vfx": "^1.2.10"` in dependencies; `node_modules/wawa-vfx/dist/` exists |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `gameStore.ts` | `vfxStore.ts` | `useVFXStore.getState().pushEvents(vfxEvents)` | WIRED | Line 183; called after death diff and event processing; only triggered when `vfxEvents.length > 0` |
| `ReplayPlayer.ts` | `gameStore.ts` | `feedSnapshot` passes `snapshot.events` through map | WIRED | Line 275; normalizes `unknown[]` to typed event objects for `updateFromObservation` |
| `DeathEffects.tsx` | `vfxStore.ts` (via CombatVFX) | Declarative particle def; emit called from `CombatVFX.useFrame` | WIRED | `CombatVFX.tsx` line 40 calls `emitter.emit('deathBurst', ...)` on `unit_died` events |
| `DestructionEffects.tsx` | `vfxStore.ts` (via CombatVFX) | Declarative particle def; emit called from `CombatVFX.useFrame` | WIRED | `CombatVFX.tsx` line 58 calls `emitter.emit('destructionDebris', ...)` on `building_destroyed` events |
| `Battlefield.tsx` | `CombatVFX.tsx` | JSX `<CombatVFX />` child | WIRED | Line 20 of Battlefield; imported at line 8 |
| `AttackLines.tsx` | `vfxStore.ts` (via CombatVFX ref) | `addAttackEvents` called from parent `useFrame` | WIRED | `CombatVFX.tsx` lines 81-86 filter attack events, call `attackLinesRef.current.addAttackEvents(attackEvents)` |
| `CombatVFX.tsx` | `@react-three/drei CameraShake` | `shakeRef.current.setIntensity(0.8)` on `building_destroyed` | WIRED | Lines 89-91; `<CameraShake ref={shakeRef} decay decayRate={0.65} />` at lines 104-115 |
| `Viewer.tsx` | `OrbitControls` | `makeDefault` prop for CameraShake compatibility | WIRED | Line 47; required for `CameraShake` to not fight OrbitControls damping |

### Requirements Coverage

| Requirement | Status | Supporting Evidence |
|-------------|--------|---------------------|
| VFXC-01: Unit death has visual effect (explosion, fade, particle burst) | SATISFIED | Death diff in `gameStore.ts` → `unit_died` event → `CombatVFX.tsx` emits team-colored `deathBurst` particles with fade |
| VFXC-02: Building destruction has visual effect (collapse, debris) | SATISFIED | `building_destroyed` event → `CombatVFX.tsx` emits `destructionDebris` particles with amber-to-brown fade and stronger gravity |
| VFXC-03: Attack visualization (projectile trails or attack lines between attacker and target) | SATISFIED | `unit_under_attack`/`building_under_attack` events → `AttackLines.tsx` renders fading `LineSegments` from attacker to target over 0.25s |
| VFXC-04: Screen shake on large combat events | SATISFIED | `building_destroyed` → `CameraShake.setIntensity(0.8)` with `decay` + `decayRate=0.65`; mass casualties (5+ deaths/frame) → `setIntensity(0.3)` |

### Anti-Patterns Found

None found. All files scan clean:

| Pattern | Files Scanned | Result |
|---------|---------------|--------|
| TODO/FIXME/placeholder | All 10 key files | None found |
| `return null` / empty returns | All VFX components | None found |
| Hardcoded empty arrays where real data expected | `ReplayPlayer.ts` | Fixed — `snapshot.events` passed through |
| Console.log-only implementations | All key files | None found |

### TypeScript and Build Status

- `npx tsc --noEmit`: PASSED (zero errors)
- `npm run build`: PASSED (vite build succeeded, 1412 modules, 9.83s)

### Human Verification Required

The following items require visual runtime verification:

#### 1. Unit Death Particle Burst (VFXC-01)

**Test:** Load a replay or live game; watch for unit deaths
**Expected:** A team-colored (blue for team 0, red for team 1) particle burst appears at each dying unit's position, then fades over ~0.5s
**Why human:** GPU particle emission via `wawa-vfx` `VFXParticles` cannot be verified structurally; requires rendered output

#### 2. Building Destruction Debris (VFXC-02)

**Test:** Load a replay or live game; watch for building destructions
**Expected:** An amber/orange debris burst with stronger gravity appears at the destroyed building's position, falling and fading over ~0.7s
**Why human:** Same as above — GPU particle rendering only verifiable at runtime

#### 3. Attack Flash-Lines (VFXC-03)

**Test:** Load a replay or live game with active combat; observe attack events
**Expected:** Brief (~0.25s) colored lines appear from attacker positions to target positions, fading out with additive blending
**Why human:** Lines depend on `interpolationBuffer.getInterpolatedPositions()` having attacker data at event time; visibility depends on event delivery rate

#### 4. Screen Shake on Building Destruction (VFXC-04)

**Test:** Observe a building destruction event during replay or live game
**Expected:** The camera briefly shakes (small yaw/pitch/roll), then smoothly decays within ~1s without fighting the orbit camera behavior
**Why human:** CameraShake + OrbitControls `makeDefault` interaction requires runtime camera observation

#### 5. Bloom Glow on Particles

**Test:** Observe death/destruction particles in the rendered scene
**Expected:** Particles appear to glow with a bloom halo (intensity 2.5/2.0 exceeds the `luminanceThreshold=1` Bloom pass)
**Why human:** Post-processing Bloom output is a visual effect not verifiable statically

### Summary

All 12 automated must-haves are verified. The full combat VFX pipeline is structurally sound:

- **Event pipeline (Plan 01):** `vfxStore` push/drain pattern works; `gameStore` correctly diffs alive states for death detection and processes all four event types (`building_destroyed`, `unit_under_attack`, `building_under_attack`); `ReplayPlayer` passes `snapshot.events` through instead of discarding them.

- **Particle effects (Plan 02):** `DeathEffects` and `DestructionEffects` declare GPU particle systems with intensity > 1 for Bloom glow; `CombatVFX` is the single drain consumer that emits to both, wired into `Battlefield`.

- **Attack lines and shake (Plan 03):** `AttackLines` uses `forwardRef`/`useImperativeHandle` for imperative event injection; pre-allocated buffers prevent per-frame allocation; `CameraShake` is properly configured with `decay` and `makeDefault` on `OrbitControls` prevents fight with damping.

The five human verification items are visual/runtime concerns (particle rendering, Bloom glow, camera shake feel) that cannot be confirmed structurally but have correct implementation in the codebase.

---

_Verified: 2026-02-21T00:08:05Z_
_Verifier: Claude (gsd-verifier)_
