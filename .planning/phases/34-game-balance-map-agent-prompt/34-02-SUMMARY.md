---
phase: 34-game-balance-map-agent-prompt
plan: 02
subsystem: simulation
tags: [rng, resource-placement, map-generation, mirror-symmetry, chacha8]

# Dependency graph
requires:
  - phase: 34-01
    provides: "SimRng seeded RNG, GameMap with walkability/elevation, balance.ron total_minerals"
provides:
  - "Seeded random resource placement with mirror symmetry"
  - "Mid-map contested resource zones (north and south)"
  - "random_positions_in_zone helper for zone-based RNG placement"
affects: [agent-prompt, viewer-minimap, replay-determinism]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "remove_resource/insert pattern to avoid borrow conflicts with World"
    - "Zone-based random placement with min-distance constraint and walkability check"
    - "Mirror symmetry via (95-x, y) for Team 1 positions derived from Team 0"

key-files:
  created: []
  modified:
    - "src/simulation/setup.rs"
    - "src/simulation/tick.rs"

key-decisions:
  - "Gas geysers maintain min Manhattan distance 3 from mineral patches in same zone"
  - "Mid-map zones are shared/contested (NOT mirrored per team)"
  - "Fallback to zone center if 100 placement retries exhausted"
  - "RNG call order is fixed: minerals first (5 zones), then gas (5 zones) for determinism"

patterns-established:
  - "random_positions_in_zone: reusable zone-based placement with existing-position exclusion"
  - "remove_resource/insert SimRng pattern for concurrent World access"

# Metrics
duration: 4min
completed: 2026-02-20
---

# Phase 34 Plan 02: Resource Randomization Summary

**Seeded ChaCha8 random placement of mineral patches and gas geysers within defined zones, with mirror symmetry and mid-map contested resources**

## Performance

- **Duration:** 4 min
- **Started:** 2026-02-21T03:04:14Z
- **Completed:** 2026-02-21T03:08:30Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Replaced all hardcoded mineral/gas positions with seeded RNG placement using SimRng (ChaCha8)
- Added mid-map north (x=40..56, y=24..34) and south (x=40..56, y=62..72) contested resource zones
- Maintained mirror symmetry: Team 1 = (95-x, y) of Team 0 for all team-specific resources
- Resource positions verified against walkability and minimum distance constraints

## Task Commits

Each task was committed atomically:

1. **Task 1+2: Randomized resource placement with mid-map zones** - `001acef` (feat)

**Plan metadata:** (pending)

_Note: Tasks 1 and 2 were committed together as a single atomic change since position generation and entity spawning are inherently coupled._

## Files Created/Modified
- `src/simulation/setup.rs` - random_positions_in_zone helper, zone-based resource generation, mirror spawning
- `src/simulation/tick.rs` - Updated test_mineral_depletion_integration for 42 patches (was 36)

## Decisions Made
- Used `existing` parameter in random_positions_in_zone to enforce gas-mineral minimum distance of 3
- Mid-map zones are shared/contested (not per-team mirrored) to encourage scouting and map control
- Zone definitions: main base (3..10, 42..52), natural (17..24, 30..40), third (19..26, 66..76)
- Fallback position (zone center) if 100 retries fail, ensuring count is always met

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Updated mineral depletion test for new patch count**
- **Found during:** Task 2 verification (cargo test)
- **Issue:** test_mineral_depletion_integration expected 36 patches (54000 minerals) but now 42 patches exist (63000 minerals) due to 6 mid-map contested patches
- **Fix:** Updated assertion from 36*1500 to 42*1500 and remaining check from 54000 to 63000
- **Files modified:** src/simulation/tick.rs
- **Verification:** cargo test test_mineral_depletion_integration passes
- **Committed in:** 001acef (part of task commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Test fix necessary for correctness. No scope creep.

## Issues Encountered
- The 34-01 plan commit (001acef) already included both setup.rs and tick.rs changes, meaning the resource randomization was committed alongside the balance changes. No additional commit was needed for the code itself.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Resource randomization complete, ready for agent prompt updates (34-03)
- Same seed always produces identical layouts (determinism preserved)
- Mid-map contested zones provide scouting incentive for LLM agents

---
*Phase: 34-game-balance-map-agent-prompt*
*Completed: 2026-02-20*
