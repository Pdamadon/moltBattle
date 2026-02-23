---
phase: 37-unit-visuals
plan: 01
subsystem: viewer
tags: [three.js, r3f, Matrix4, InstancedMesh, velocity, rotation, interpolation, replay]

# Dependency graph
requires:
  - phase: 36-protocol-extensions
    provides: "vx/vy f32 fields on UnitSnapshot, serde(default) backward compat"
provides:
  - "UnitSnapshot with vx, vy, activity, activity_target fields in TypeScript"
  - "Interpolator returns velocity data alongside positions"
  - "ReplayPlayer computes velocity from position deltas for old replays"
  - "Unit facing rotation via Matrix4.compose() with size-based speeds"
  - "visibility_grid optional field on ObserveMessage (Phase 38 readiness)"
affects:
  - 37-02 (death animations build on rotation/animation state pattern)
  - 37-03 (selection circles need per-unit state pattern established here)
  - 38-fog-of-war (visibility_grid field ready in ObserveMessage)

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Per-unit mutable animation state via useRef<Map> (no React re-renders)"
    - "Matrix4.compose(position, quaternion, scale) for InstancedMesh transforms"
    - "Velocity-from-position-deltas in ReplayPlayer for backward compat with old replays"
    - "Size-based rotation speed lookup table per unit type"

key-files:
  created: []
  modified:
    - viewer/src/types/protocol.ts
    - viewer/src/systems/Interpolator.ts
    - viewer/src/systems/ReplayPlayer.ts
    - viewer/src/components/Units.tsx
    - viewer/src/components/Terrain.tsx

key-decisions:
  - "Velocity passed through from 'to' snapshot (discrete), not interpolated between snapshots"
  - "Replay velocity computed as (pos_delta / time_delta) where time_delta = tick_delta / 10Hz"
  - "Snap threshold >90 degrees for instant direction change (PI/2 radians)"
  - "Rotation speeds: scouts 12 rad/s, tanks 3.5 rad/s (visible difference in rotation agility)"
  - "Attack-target facing only when activity='attacking' with valid {x,y} target position"
  - "Hold last facing direction when velocity near-zero and not attacking"

patterns-established:
  - "UnitAnimState ref pattern: per-unit mutable state in useRef<Map<string, State>> for frame-level animation"
  - "Helper function pattern: velocityToAngle, angleDelta, updateFacing as module-level pure functions"
  - "Stale state cleanup: iterate ref map keys, delete those not in current unit set"

# Metrics
duration: 8min
completed: 2026-02-23
---

# Phase 37 Plan 01: Movement Facing Summary

**Unit rotation via Matrix4.compose with velocity-driven facing, size-based rotation speeds (scouts 12 rad/s, tanks 3.5 rad/s), and replay velocity-from-deltas**

## Performance

- **Duration:** 8 min
- **Started:** 2026-02-23T17:29:40Z
- **Completed:** 2026-02-23T17:37:15Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Units visually rotate to face their movement direction using velocity data from protocol
- Size-based rotation speeds create visible distinction between agile scouts and lumbering tanks
- Large direction changes (>90 degrees) snap instantly instead of slow-lerping
- Stationary units hold last facing direction; attacking units face their target
- Replay mode computes velocity from position deltas (backward compat with old replays)
- Interpolator extended to return vx/vy alongside interpolated positions
- TypeScript types synced with Rust Phase 36 protocol additions (vx, vy, activity, activity_target)
- ObserveMessage includes optional visibility_grid field for Phase 38 readiness

## Task Commits

Each task was committed atomically:

1. **Task 1: Add velocity fields to TypeScript types and extend Interpolator** - `6abf49d` (feat)
2. **Task 2: Implement unit rotation in Units.tsx with Matrix4.compose** - `8ef3cee` (feat)

## Files Created/Modified
- `viewer/src/types/protocol.ts` - Added vx, vy, activity, activity_target to UnitSnapshot; visibility_grid to ObserveMessage
- `viewer/src/systems/Interpolator.ts` - Extended snapshot storage and getInterpolatedPositions to include velocity
- `viewer/src/systems/ReplayPlayer.ts` - Added previousPositions tracking and velocity-from-delta computation
- `viewer/src/components/Units.tsx` - Rewrote UnitTypeGroup with Matrix4.compose, rotation helpers, per-unit animation state
- `viewer/src/components/Terrain.tsx` - Commented out unused Phase 38 shader code to fix pre-existing TS build errors

## Decisions Made
- Velocity is discrete (from 'to' snapshot), not interpolated between snapshots -- velocity changes per tick, not per frame
- Replay velocity computed as position delta / time delta (10Hz conversion), skipped when replay already provides non-zero vx/vy
- Snap threshold at PI/2 (90 degrees) per CONTEXT.md decisions
- Rotation speed table from RESEARCH.md recommendations (scouts 12, tanks 3.5 rad/s)
- Attack-target facing requires explicit activity='attacking' + valid {x,y} activity_target object

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed pre-existing Terrain.tsx unused variable TS errors**
- **Found during:** Task 2 (build verification)
- **Issue:** `npm run build` (which runs `tsc` first) failed on 4 pre-existing unused variable errors in Terrain.tsx: CustomShaderMaterial import, terrainVertexShader, terrainFragmentShader, terrainUniforms
- **Fix:** Commented out the unused shader code and imports (reserved for Phase 38 CSM fog integration), removed unused useMemo import
- **Files modified:** viewer/src/components/Terrain.tsx
- **Verification:** `tsc --noEmit` passes cleanly, `npm run build` succeeds
- **Committed in:** `8ef3cee` (part of Task 2 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Pre-existing build blocker fixed to enable verification. No scope creep. Shader code preserved in comments for Phase 38.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Unit rotation foundation established -- Plan 02 (death animations) can build on the UnitAnimState pattern
- Plan 03 (selection circles) can use the same per-unit ref map approach
- Interpolator now returns velocity data for any future consumer
- Phase 38 visibility_grid field is ready in ObserveMessage types
- All pre-existing test failures remain unchanged

---
*Phase: 37-unit-visuals*
*Completed: 2026-02-23*
