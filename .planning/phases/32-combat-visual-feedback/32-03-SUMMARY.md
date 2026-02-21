---
phase: 32-combat-visual-feedback
plan: 03
subsystem: ui
tags: [three.js, vfx, camera-shake, attack-lines, drei, combat, buffer-geometry]

# Dependency graph
requires:
  - phase: 32-01
    provides: vfxStore with push/drain pattern, event forwarding for unit_under_attack/building_under_attack
  - phase: 32-02
    provides: CombatVFX container with drain loop, DeathEffects/DestructionEffects mounted
provides:
  - AttackLines flash-line component for attack event visualization (VFXC-03)
  - CameraShake screen shake on building destruction and mass casualties (VFXC-04)
  - OrbitControls makeDefault for CameraShake compatibility
affects: [any future VFX or camera effects work, any viewer camera control changes]

# Tech tracking
tech-stack:
  added: []
  patterns: [forwardRef + useImperativeHandle for imperative VFX child control, CameraShake ref + setIntensity for on-demand shake]

key-files:
  created: [viewer/src/components/AttackLines.tsx]
  modified: [viewer/src/components/CombatVFX.tsx, viewer/src/components/Viewer.tsx]

key-decisions:
  - "Event-triggered flash-lines (0.25s fade) rather than continuous attack lines (avoids target-matching problem)"
  - "forwardRef + useImperativeHandle pattern for AttackLines to receive events from CombatVFX drain loop"
  - "Pre-allocated Float32Array buffers (64 max lines) for zero-allocation frame updates"
  - "Building destruction shake intensity 0.8, mass casualties (5+ deaths/frame) intensity 0.3"
  - "OrbitControls makeDefault required for CameraShake to not fight orbit damping"

patterns-established:
  - "Imperative child VFX via ref: parent drains events, calls child.addX(events) through useImperativeHandle handle"
  - "CameraShake on-demand: intensity=0 default, spike via ref.setIntensity(), decay brings back to 0"
  - "Team-colored vertex colors with alpha fade: vertex color * (remaining/duration) for per-vertex fade"

# Metrics
duration: 3min
completed: 2026-02-20
---

# Phase 32 Plan 03: Attack Lines and Screen Shake Summary

**Event-driven flash-lines between attacker/target positions via LineSegments BufferGeometry, plus CameraShake on building destruction with natural decay**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-21T00:01:54Z
- **Completed:** 2026-02-21T00:04:55Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- Created AttackLines component: LineSegments with pre-allocated BufferGeometry, 64-line cap, 0.25s fade, team-colored additive blending
- Added CameraShake to CombatVFX: building destruction triggers intensity 0.8, mass casualties (5+ deaths) trigger intensity 0.3
- Wired AttackLines into CombatVFX via forwardRef + useImperativeHandle for event injection
- Added makeDefault to OrbitControls in Viewer.tsx for CameraShake compatibility
- All four VFXC requirements now complete: death particles (01), destruction debris (02), attack lines (03), screen shake (04)

## Task Commits

Each task was committed atomically:

1. **Task 1: Create AttackLines flash-line component** - `0a00cb6` (feat)
2. **Task 2: Add screen shake and wire AttackLines into CombatVFX + Viewer** - `6a2089b` (feat)

**Plan metadata:** (pending)

## Files Created/Modified
- `viewer/src/components/AttackLines.tsx` - LineSegments with BufferGeometry, forwardRef handle for addAttackEvents, team-colored vertex fade
- `viewer/src/components/CombatVFX.tsx` - Added CameraShake + AttackLines, shake triggers for building destruction and mass casualties
- `viewer/src/components/Viewer.tsx` - Added makeDefault prop to OrbitControls

## Decisions Made
- Used event-triggered flash-lines (0.25s) instead of continuous attack lines -- avoids the target-matching problem identified in research (Pitfall #5)
- Attacker positions resolved from interpolationBuffer at event time, not stored -- keeps lines visually correct at 60fps
- Pre-allocated Float32Array buffers (MAX_LINES * 2 * 3 floats) to avoid per-frame allocation
- CameraShake decay rate 0.65 with frequencies 10/10/6 Hz -- fast enough for impactful feel, decays before next potential trigger
- Building destruction gets stronger shake (0.8) than mass casualties (0.3) -- buildings are larger, rarer events

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed bufferAttribute missing args prop**
- **Found during:** Task 1 (AttackLines.tsx creation)
- **Issue:** R3F `<bufferAttribute>` requires `args={[array, itemSize]}` as constructor arguments; plan code used `array` and `itemSize` as separate props which caused TS2741
- **Fix:** Changed to `args={[positionsBuffer, 3]}` pattern matching Three.js BufferAttribute constructor signature
- **Files modified:** viewer/src/components/AttackLines.tsx
- **Verification:** `npx tsc --noEmit` passes
- **Committed in:** 0a00cb6 (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Minor R3F API adjustment. No scope change.

## Issues Encountered
None beyond the bufferAttribute args fix documented above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All four VFXC requirements are now complete (death particles, destruction debris, attack lines, screen shake)
- Phase 32 - Combat Visual Feedback is fully implemented
- CombatVFX is the single drain consumer for all VFX events, cleanly extensible for future effect types
- AttackLines ref pattern can be replicated for other imperative VFX children

---
*Phase: 32-combat-visual-feedback*
*Completed: 2026-02-20*
