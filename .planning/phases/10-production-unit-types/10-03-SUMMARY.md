---
phase: 10-production-unit-types
plan: 03
subsystem: production
tags: [supply, balance-config, unit-production, cancellation, validation]

# Dependency graph
requires:
  - phase: 10-01
    provides: 8 UnitType variants, balance_key() method, balance.ron structure
  - phase: 10-02
    provides: Supply tracking (has_supply, add_supply_used, free_supply)
  - phase: 09-04
    provides: ProductionQueue, production_system, NextUnitId
provides:
  - Supply-gated production (blocks at cap, retries next tick)
  - Unit-specific build times from balance.ron (80-300 ticks)
  - Data-driven building-to-unit mappings via produces field
  - CancelProduction action with 75% resource refund
  - Workers produced from buildings get economy components
affects: [10-04, combat-systems, unit-ai]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Production supply gating: has_supply() check before spawn, add_supply_used() after"
    - "Balance-driven validation: building.produces field maps buildings to valid unit types"
    - "Worker dual-spawning: spawn_unit() + insert economy components separately"

key-files:
  created: []
  modified:
    - src/systems/production.rs
    - src/server/validation.rs
    - src/server/protocol.rs
    - src/server/orchestrator.rs
    - src/components/unit.rs

key-decisions:
  - "spawn_unit() now returns Entity ID to enable adding components post-spawn"
  - "Supply blocking retries next tick (timer stays at 0) instead of failing"
  - "CancelProduction uses queue_index (0=currently producing, 1-4=queued)"
  - "Supply NOT refunded on production cancellation (not yet consumed)"

patterns-established:
  - "Production validation: check produces field from building config, not hardcoded mapping"
  - "Worker spawning from production: spawn_unit() then insert Worker/HarvestState/CarriedCargo"

# Metrics
duration: 8min
completed: 2026-02-14
---

# Phase 10 Plan 03: Supply-Gated Production Summary

**Production system checks supply availability before spawning, uses balance.ron build times (80-300 ticks) and data-driven building-to-unit mappings, with CancelProduction action for 75% refunds**

## Performance

- **Duration:** 8 min
- **Started:** 2026-02-14T23:19:19Z
- **Completed:** 2026-02-14T23:27:30Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Production gated by supply: blocks when supply_cap reached, retries next tick
- Unit-specific build times from balance.ron (Tank=250, Marine=120, Worker=100, etc.)
- Building-to-unit production mappings driven by balance.ron produces field
- CancelProduction action implemented with 75% resource refund
- Workers produced from buildings receive Worker/HarvestState/CarriedCargo components
- 176 tests passing (up from 172)

## Task Commits

Each task was committed atomically:

1. **Task 1: Supply-gated production with unit-specific build times** - `dd62c19` (feat)
2. **Task 2: Update validation with building-to-unit mapping and CancelProduction** - `fcdf76d` (feat)

## Files Created/Modified
- `src/components/unit.rs` - spawn_unit() now returns Entity ID
- `src/systems/production.rs` - Supply check before spawn, unit-specific build times, Worker component insertion, supply_used increment
- `src/server/validation.rs` - validate_produce_action uses produces field, supply check, validate_cancel_production, InsufficientSupply error
- `src/server/protocol.rs` - CancelProduction action added
- `src/server/orchestrator.rs` - CancelProduction handler with 75% refund
- `src/simulation/setup.rs` - Updated spawn_unit() call sites to handle return value

## Decisions Made

**spawn_unit() return value change:**
- Modified to return Entity ID instead of ()
- Enables adding components post-spawn (needed for Worker economy components)
- Updated all 9 call sites across codebase

**Supply blocking behavior:**
- Production keeps timer at 0 and retries next tick when supply blocked
- Does NOT fail or remove from queue - allows automatic unblocking when supply freed

**CancelProduction queue_index semantics:**
- queue_index 0 = currently producing item
- queue_index 1-4 = queued items
- Accounts for whether current_timer is Some (item in production) when indexing queue

**Supply refund policy:**
- CancelProduction refunds 75% of minerals/gas
- Does NOT refund supply (not consumed until unit spawns)
- Consistent with "supply is consumed on spawn, freed on death" model

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - implementation proceeded smoothly.

## Next Phase Readiness

**Ready for Phase 10 Plan 04:**
- Production system fully functional with supply gating
- All 8 unit types recognized and spawning correctly
- Building-to-unit mappings validated by balance.ron
- Workers produced from buildings get full economy component set

**Testing coverage:**
- test_supply_blocks_production: Verifies timer stays at 0 when blocked
- test_supply_unblocks_when_freed: Verifies automatic retry when supply freed
- test_validate_produce_action_correct_building_mapping: Validates produces field usage
- test_validate_produce_action_supply_check: Validates InsufficientSupply error

**No blockers or concerns.**

---
*Phase: 10-production-unit-types*
*Completed: 2026-02-14*
