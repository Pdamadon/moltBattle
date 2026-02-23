---
phase: 37-unit-visuals
plan: 02
subsystem: viewer
tags: [three.js, r3f, InstancedMesh, death-animation, spawn-animation, particle-vfx, Matrix4]

# Dependency graph
requires:
  - phase: 37-unit-visuals/01
    provides: "UnitAnimState ref pattern, Matrix4.compose transforms, facing rotation, velocity data"
provides:
  - "Death topple animation (0.75s shrink + tilt away from attacker)"
  - "Spawn scale-up animation (0.3s from zero to full)"
  - "deathDirectionCache module for killer angle propagation between gameStore and Units.tsx"
  - "Death particles spanning full topple duration (0.75s max lifetime)"
affects:
  - 37-03 (selection circles should disappear instantly on death, not animate with topple)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Module-level Map cache for cross-component data passing (deathDirectionCache)"
    - "Serde externally-tagged enum parsing: evt.data['UnitDied'].killer_id pattern"
    - "Quaternion composition for topple: yaw * tilt for directional fall"

key-files:
  created:
    - viewer/src/systems/deathDirectionCache.ts
  modified:
    - viewer/src/store/gameStore.ts
    - viewer/src/components/Units.tsx
    - viewer/src/components/CombatVFX.tsx

key-decisions:
  - "deathDirectionCache as module-level Map, not vfxStore, to avoid interfering with CombatVFX event drain"
  - "Topple direction priority: killer position > opposite velocity > deterministic hash from unit id"
  - "Quadratic ease-in for death (accelerating fall), quadratic ease-out for spawn (decelerating growth)"
  - "Dead units shrink to 20% (not zero) and tilt 90 degrees with Y-sinking"
  - "Spawn animation starts for every new unit key, including initial game start"

patterns-established:
  - "deathDirectionCache: gameStore writes, Units.tsx reads+deletes (one-shot consumption pattern)"
  - "Externally-tagged serde enum access: data['VariantName'].field for Rust enum events in TypeScript"
  - "Death/spawn states in UnitAnimState: isDying/isSpawning booleans with progress 0..1 and startTime"

# Metrics
duration: 4min
completed: 2026-02-23
---

# Phase 37 Plan 02: Death Topple & Spawn Animation Summary

**Death topple animation (0.75s shrink + directional tilt) with killer direction propagation via deathDirectionCache, spawn scale-up (0.3s), and death particles spanning the full topple**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-23T17:40:41Z
- **Completed:** 2026-02-23T17:45:01Z
- **Tasks:** 2
- **Files modified:** 4 (1 created)

## Accomplishments
- Dying units play a 0.75-second shrink + topple animation instead of vanishing instantly
- Topple direction is away from the attacker (computed from killer_id in unit_died events)
- Fallback direction chain: opposite velocity, then deterministic hash from unit id
- Dead units render in gray during the topple animation
- Newly spawned units scale up from zero over 0.3 seconds with ease-out
- Death burst particles now span the full topple duration (max lifetime 0.75s)
- gameStore propagates killer direction data via a dedicated module-level cache

## Task Commits

Each task was committed atomically:

1. **Task 1: Wire killer direction in gameStore and add death/spawn animation to Units.tsx** - `80c74d9` (feat)
2. **Task 2: Ensure death particle max lifetime spans the topple duration** - `5b491ab` (feat)

## Files Created/Modified
- `viewer/src/systems/deathDirectionCache.ts` - Module-level Map for passing killer angle from gameStore to Units.tsx
- `viewer/src/store/gameStore.ts` - Computes topple angle from killer position on unit death, writes to deathDirectionCache
- `viewer/src/components/Units.tsx` - Death topple (shrink + tilt + gray) and spawn scale-up animations in useFrame
- `viewer/src/components/CombatVFX.tsx` - Death burst particle max lifetime updated to 0.75s

## Decisions Made
- Used module-level Map (deathDirectionCache) instead of vfxStore for killer direction, keeping CombatVFX's event drain independent
- Topple direction fallback chain: killer position (from unit_died event) > opposite of last velocity > deterministic hash -- ensures every death has a direction
- Externally-tagged serde enum parsing: Rust GameEvent serializes as `{"UnitDied": {...}}`, accessed via `evt.data['UnitDied']`
- Spawn animation triggers for every new UnitAnimState entry (including game start units)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Death and spawn animations established -- Plan 03 (selection circles) can check isDying to hide circles instantly on death
- The UnitAnimState pattern now has 6 additional fields for death/spawn state
- deathDirectionCache pattern available if future features need cross-component one-shot data passing
- All pre-existing test failures remain unchanged

---
*Phase: 37-unit-visuals*
*Completed: 2026-02-23*
