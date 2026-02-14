---
phase: 10-production-unit-types
plan: 02
subsystem: economy
tags: [supply, resources, death-system, bevy-ecs]

# Dependency graph
requires:
  - phase: 08-economy-foundation
    provides: TeamResources with minerals, gas, and supply tracking
  - phase: 09-buildings-construction
    provides: construction_system and building_destruction_system
provides:
  - Supply helper methods (add_supply_used, free_supply, add_supply_cap, remove_supply_cap, has_supply)
  - Permanent unit death (despawn on death, no respawns)
  - Supply freed on unit death
  - Supply cap adjusted on building lifecycle (completion adds, destruction removes with clamping)
  - MAX_SUPPLY_CAP constant (100)
affects: [production, unit-creation, rts-balance]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Supply tracking with saturating arithmetic (prevents underflow)"
    - "Supply cap clamping on building destruction (prevents deadlock)"
    - "Permanent death system (despawn entities, no respawn)"

key-files:
  created: []
  modified:
    - src/resources/economy.rs
    - src/components/unit.rs
    - src/systems/combat.rs
    - src/systems/construction.rs
    - src/simulation/tick.rs

key-decisions:
  - "MAX_SUPPLY_CAP set to 100 (hard limit for strategic resource management)"
  - "supply_used clamped when supply_cap decreases (prevents deadlock scenario)"
  - "Units permanently despawned on death (v2.0: no free respawns)"
  - "respawn_system removed from codebase (v1.0 -> v2.0 transition)"

patterns-established:
  - "Supply methods use saturating_sub to prevent underflow"
  - "Supply cap uses .min(MAX_SUPPLY_CAP) to enforce ceiling"
  - "Building lifecycle hooks for supply cap adjustment"

# Metrics
duration: 6min
completed: 2026-02-14
---

# Phase 10 Plan 02: Supply System & Permanent Death Summary

**Supply tracking with helper methods, permanent unit death (despawn on death), and supply cap management on building lifecycle**

## Performance

- **Duration:** 6 min
- **Started:** 2026-02-14T23:08:11Z
- **Completed:** 2026-02-14T23:14:44Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Supply helper methods with saturating arithmetic and capping
- Permanent unit death system (despawn instead of respawn)
- Supply freed when units die
- Supply cap adjusts on building construction completion and destruction
- All 172 tests passing (3 new tests added)

## Task Commits

Each task was committed atomically:

1. **Task 1: Add supply helper methods and permanent death system** - Already committed by Plan 10-01 in `cccf223`
2. **Task 2: Building destruction adjusts supply cap** - `c359935` (feat)

_Note: Task 1 was completed in parallel by Plan 10-01, which made the same changes. My work confirmed and validated the implementation._

## Files Created/Modified
- `src/resources/economy.rs` - Added MAX_SUPPLY_CAP constant, supply helper methods (add_supply_used, free_supply, add_supply_cap, remove_supply_cap, has_supply) with tests
- `src/components/unit.rs` - Added balance_key() method to UnitType for config lookups
- `src/systems/combat.rs` - Modified death_system to despawn units permanently and free supply; removed respawn_system
- `src/systems/construction.rs` - Added supply cap adjustment on building completion and destruction
- `src/simulation/tick.rs` - Removed respawn_system from schedule

## Decisions Made

**1. MAX_SUPPLY_CAP set to 100**
- Hard limit prevents unbounded army growth
- Standard RTS pattern for strategic resource management
- Enforced via .min(MAX_SUPPLY_CAP) in add_supply_cap

**2. supply_used clamped when supply_cap decreases**
- Prevents deadlock scenario where supply_used > supply_cap blocks production forever
- Implemented via remove_supply_cap which clamps: `supply_used[team] = supply_used[team].min(supply_cap[team])`
- Allows gameplay to continue after losing supply buildings

**3. Permanent death (no respawns)**
- v2.0 design: units despawned on death, never respawn
- Replaced v1.0 Dead component + respawn_system with entity.despawn()
- Forces economy and production systems to matter
- Every combat engagement has permanent consequences

**4. Supply freed on death**
- death_system queries BalanceConfig to get unit supply cost
- Worker uses balance.worker.cost.supply, other units use balance.units[balance_key()].cost.supply
- Calls team_resources.free_supply(team, supply_cost) before despawn
- Ensures supply tracking stays accurate

## Deviations from Plan

None - plan executed exactly as written.

_Note: Plan 10-01 executed in parallel and completed Task 1 before Plan 10-02. The implementations aligned perfectly with no conflicts._

## Issues Encountered

None - straightforward implementation, all tests passed first try.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for unit production:**
- Supply system fully functional (tracking, caps, helpers)
- Unit death frees supply (prevents leaks)
- Building lifecycle adjusts supply cap correctly
- has_supply() method available for production validation

**Blocked items:** None

**Concerns:** None - supply system complete and tested

---
*Phase: 10-production-unit-types*
*Completed: 2026-02-14*
