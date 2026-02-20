---
phase: 32-combat-visual-feedback
plan: 02
subsystem: ui
tags: [wawa-vfx, particles, vfx, three.js, combat, bloom, gpu-instanced]

# Dependency graph
requires:
  - phase: 32-01
    provides: vfxStore with push/drain pattern, death detection, event forwarding, wawa-vfx installed
  - phase: 30-02
    provides: Bloom pipeline with luminanceThreshold=1 in EffectComposer
provides:
  - DeathEffects VFXParticles system for unit death bursts (VFXC-01)
  - DestructionEffects VFXParticles system for building debris (VFXC-02)
  - CombatVFX container with single-frame drain/emit loop
  - CombatVFX mounted in Battlefield scene tree
affects: [32-03-PLAN, any future VFX or combat feedback work]

# Tech tracking
tech-stack:
  added: []
  patterns: [declarative VFXParticles + imperative emit via vfxStore, single drain consumer pattern]

key-files:
  created: [viewer/src/components/DeathEffects.tsx, viewer/src/components/DestructionEffects.tsx, viewer/src/components/CombatVFX.tsx]
  modified: [viewer/src/components/Battlefield.tsx]

key-decisions:
  - "CombatVFX owns all drain/emit logic; DeathEffects and DestructionEffects are declarative VFXParticles definitions only"
  - "Unit death emits 8 team-colored particles; building destruction emits 15 debris particles"
  - "Both particle systems use AdditiveBlending + intensity >1 for Bloom glow"
  - "wawa-vfx vfxStore.getState().emit() used for imperative particle emission (not useVFX hook)"

patterns-established:
  - "Declarative + imperative split: VFXParticles defines GPU particle system, vfxStore.emit() triggers bursts"
  - "Single drain consumer: only CombatVFX calls drainEvents(), preventing multi-consumer race"

# Metrics
duration: 3min
completed: 2026-02-20
---

# Phase 32 Plan 02: Death and Destruction VFX Particles Summary

**GPU-instanced death burst and building debris particles via wawa-vfx with team-colored emission and Bloom glow**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-20T23:56:22Z
- **Completed:** 2026-02-20T23:58:58Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Created DeathEffects with 200-particle budget "deathBurst" system (gravity, billboard, additive blending, intensity 2.5)
- Created DestructionEffects with 150-particle budget "destructionDebris" system (heavier gravity, intensity 2.0)
- Built CombatVFX container with single useFrame that drains vfxStore events and emits to both particle systems
- Wired CombatVFX into Battlefield scene tree

## Task Commits

Each task was committed atomically:

1. **Task 1: Create DeathEffects and DestructionEffects particle components** - `ee841e4` (feat)
2. **Task 2: Create CombatVFX container and wire into Battlefield** - `997f00d` (feat)

**Plan metadata:** (pending)

## Files Created/Modified
- `viewer/src/components/DeathEffects.tsx` - VFXParticles "deathBurst" definition with 200 particle budget, intensity 2.5
- `viewer/src/components/DestructionEffects.tsx` - VFXParticles "destructionDebris" definition with 150 particle budget, intensity 2.0
- `viewer/src/components/CombatVFX.tsx` - Top-level VFX container: drains events, emits team-colored death and debris particles
- `viewer/src/components/Battlefield.tsx` - Added CombatVFX import and JSX child

## Decisions Made
- CombatVFX is the single drain consumer (avoids multi-consumer race condition on drainEvents)
- Used wawa-vfx vanilla `vfxStore.getState().emit()` for imperative emission rather than a React hook (cleaner in useFrame callback)
- DeathEffects and DestructionEffects are purely declarative (no logic) -- all emit logic centralized in CombatVFX
- Particle counts: 8 per death, 15 per building destruction (conservative to stay within GPU budget)
- RenderMode.Billboard enum used instead of string literal (type-safe)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed RenderMode enum usage instead of string literal**
- **Found during:** Task 1 (DeathEffects/DestructionEffects creation)
- **Issue:** Plan suggested `'billboard' as const` string but wawa-vfx types require `RenderMode.Billboard` enum
- **Fix:** Imported `RenderMode` from `wawa-vfx` and used `RenderMode.Billboard`
- **Files modified:** viewer/src/components/DeathEffects.tsx, viewer/src/components/DestructionEffects.tsx
- **Verification:** `npx tsc --noEmit` passes
- **Committed in:** ee841e4 (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Minor type correction. No scope change.

## Issues Encountered
None beyond the RenderMode enum fix documented above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Death burst and destruction debris particle systems are active in the scene
- Both glow via Bloom pipeline (intensity > luminanceThreshold of 1)
- Plan 03 can add attack lines and camera shake using the same CombatVFX container
- CombatVFX's useFrame already processes all event types; extending for attack visualization is straightforward

---
*Phase: 32-combat-visual-feedback*
*Completed: 2026-02-20*
