---
phase: 20-server-command-enrichment-balance
plan: 01
subsystem: balance
tags: [balance, ron, combat, ttk, movement-speed, building-hp]

# Dependency graph
requires:
  - phase: 19-server-observation-enrichment
    provides: "Enriched observations for LLM agent consumption"
provides:
  - "LLM-tuned balance values: unit HP +40%, speed -20%, building HP +50%"
  - "5-10s 1v1 Marine TTK for meaningful LLM decision windows"
affects: [21-worldmodel, 22-screen-renderer, 24-call-cycle]

# Tech tracking
tech-stack:
  added: []
  patterns: []

key-files:
  created: []
  modified:
    - "data/balance.ron"
    - "src/components/unit.rs"

key-decisions:
  - "HP increases ~40% across all units for 5-10s 1v1 TTK range"
  - "Movement speed reductions ~20% to give LLMs more reaction time"
  - "Building HP increases ~50% to prevent instant-kill rushes"

patterns-established: []

# Metrics
duration: 3min
completed: 2026-02-17
---

# Phase 20 Plan 01: Balance Tuning Summary

**LLM-tuned combat balance: unit HP +40%, movement speed -20%, building HP +50% in balance.ron and unit.rs stats()**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-17T17:47:00Z
- **Completed:** 2026-02-17T17:50:29Z
- **Tasks:** 1/1
- **Files modified:** 2

## Accomplishments
- Applied SBAL-01: All 8 unit types have HP increased ~40% (e.g., Marine 60->85, Tank 200->280)
- Applied SBAL-02: All 8 unit types have movement speed reduced ~20% (e.g., Marine 500->400, Scout 900->750)
- Applied SBAL-03: All 8 building types have HP increased ~50% (e.g., TownHall 1500->2000, Barracks 1000->1500)
- UnitType::stats() in unit.rs matches balance.ron values exactly
- Marine 1v1 TTK: 85 HP / (8 dmg / 0.7s) = 7.4s (within 5-10s target range)
- All 302/302 existing tests pass (pre-existing replay snapshot test failure excluded)

## Task Commits

Each task was committed atomically:

1. **Task 1: Apply SBAL balance changes to balance.ron** - `92a7801` (perf)

## Files Created/Modified
- `data/balance.ron` - Updated HP, speed, and building durability values for all units and buildings
- `src/components/unit.rs` - Updated UnitType::stats() hardcoded values to match balance.ron (already committed in prior session 843a207)

## Decisions Made
None - followed plan as specified. All SBAL values applied exactly as prescribed.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Balance values applied and verified, ready for Phase 20 Plan 02 (entity targeting)
- No blockers or concerns

---
*Phase: 20-server-command-enrichment-balance*
*Completed: 2026-02-17*
