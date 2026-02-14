---
phase: 08-economy-foundation
plan: 02
subsystem: economy
tags: [bevy_ecs, components, resources, events, fixed-point, I16F16]

# Dependency graph
requires:
  - phase: 08-01
    provides: Balance config data structures
provides:
  - Worker unit type with HarvestState state machine
  - MineralPatch and GasGeyser resource node components
  - TownHall and Refinery building components
  - TeamResources tracking minerals, gas, and supply
  - Economy GameEvent variants for replay/viewer integration
affects: [08-03, 08-04, 09-worker-ai, 09-building-system]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "State machine pattern for worker AI (HarvestState enum with embedded data)"
    - "Entity references for targets (Bevy Entity IDs validated in systems)"
    - "Finite vs infinite resources (MineralPatch depletes, GasGeyser infinite)"

key-files:
  created:
    - src/components/economy.rs
    - src/components/building.rs
    - src/resources/economy.rs
  modified:
    - src/components/unit.rs
    - src/types/ids.rs
    - src/types/event.rs

key-decisions:
  - "Worker is both UnitType enum variant AND marker Component (enables efficient ECS queries)"
  - "HarvestState state machine uses Bevy Entity for targets (validated at system runtime)"
  - "TeamResources uses I16F16 fixed-point for minerals/gas (deterministic arithmetic)"
  - "MineralPatch.harvest() returns actual amount (handles partial depletion gracefully)"
  - "Default starting resources: 100 minerals, 0 gas, 6/10 supply (matches ECON-06)"

patterns-established:
  - "State machines as component enums with embedded transition data"
  - "Resource saturation tracking (assigned_workers field on nodes)"
  - "LOD0 events for economy state changes, LOD1 for strategic events"

# Metrics
duration: 3min
completed: 2026-02-14
---

# Phase 08 Plan 02: Economy Resources Summary

**Worker unit type, HarvestState state machine, resource nodes (MineralPatch/GasGeyser), building components (TownHall/Refinery), and TeamResources tracking minerals/gas/supply using I16F16 deterministic math**

## Performance

- **Duration:** 3 min
- **Started:** 2026-02-14T21:34:42Z
- **Completed:** 2026-02-14T21:37:36Z
- **Tasks:** 2
- **Files modified:** 11

## Accomplishments
- Worker unit type added to UnitType enum with placeholder stats (non-combat unit)
- HarvestState state machine defines 5-state worker AI (Idle → MoveToResource → Harvesting → MoveToTownHall → Depositing)
- Resource nodes: MineralPatch (finite, tracks depletion) and GasGeyser (infinite, requires Refinery)
- Building components: TownHall (drop-off point) and Refinery (enables gas harvesting)
- TeamResources resource tracks minerals, gas, supply_used, supply_cap per team using I16F16 deterministic fixed-point
- Economy GameEvent variants for replay/viewer (5 new events: 3 LOD0, 2 LOD1)

## Task Commits

Each task was committed atomically:

1. **Task 1: Create economy components and building components** - `315a2b3` (feat)
2. **Task 2: Create TeamResources and economy GameEvents** - `6d2344c` (feat)

## Files Created/Modified
- `src/components/economy.rs` - Worker, HarvestState, CarriedCargo, MineralPatch, GasGeyser components
- `src/components/building.rs` - TownHall, Refinery building components
- `src/components/unit.rs` - Added Worker to UnitType enum with stats
- `src/components/mod.rs` - Registered economy and building modules
- `src/types/ids.rs` - Added BuildingId identifier type
- `src/types/event.rs` - Added 5 economy GameEvent variants (LOD0: MineralsDeposited, GasDeposited, HarvestStarted; LOD1: MineralPatchDepleted, WorkerReassigned)
- `src/resources/economy.rs` - TeamResources resource with deterministic I16F16 minerals/gas tracking
- `src/resources/mod.rs` - Registered economy module
- `src/server/observation.rs` - Added Worker to unit type string mapping
- `src/server/orchestrator.rs` - Added Worker to unit type string mapping
- `src/replay/snapshot.rs` - Added Worker to unit type ID mapping (type_id=4)

## Decisions Made

**Worker dual identity:**
Worker is both a UnitType enum variant (identifies the type) AND a marker Component (enables efficient ECS queries with `With<Worker>`). This pattern follows Bevy best practices.

**Entity references for targets:**
HarvestState uses Bevy `Entity` IDs for targets rather than custom IDs. Entity validity is checked at system runtime (standard Bevy pattern). This is more flexible than position-based targeting.

**Fixed-point for resources:**
TeamResources reuses I16F16 (Energy type) for minerals and gas, ensuring deterministic arithmetic across all platforms.

**Partial depletion handling:**
MineralPatch.harvest() returns the actual amount harvested (may be less than requested if patch nearly depleted), avoiding negative remaining values.

**Starting resources:**
Default TeamResources constructor matches ECON-06 design: 100 minerals, 0 gas, 6 supply used, 10 supply cap.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added Worker match arms to existing unit type mappings**
- **Found during:** Task 1 (cargo check after adding Worker variant)
- **Issue:** Three files (observation.rs, orchestrator.rs, snapshot.rs) had exhaustive match statements on UnitType that didn't include Worker variant
- **Fix:** Added Worker match arms to all three locations (string mapping "worker", type_id 4)
- **Files modified:** src/server/observation.rs, src/server/orchestrator.rs, src/replay/snapshot.rs
- **Verification:** cargo check compiles without errors
- **Committed in:** 315a2b3 (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (blocking)
**Impact on plan:** Fix was necessary for compilation. No scope creep - just required match arms for new enum variant.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness

**Ready for 08-03:**
- All economy-related ECS components exist and compile
- Worker unit type ready for AI systems
- HarvestState state machine defined (systems will implement transitions)
- Resource nodes (MineralPatch, GasGeyser) track saturation and depletion
- TeamResources tracks all economy resources deterministically
- Economy events ready for replay/viewer integration

**No blockers:**
- All components use deterministic types (I16F16, no floats, no HashMap)
- Tests pass (TeamResources defaults verified, LOD classification correct)
- Worker stats are placeholders (will be replaced by BalanceConfig in Plan 03)

**Future phases can:**
- Implement worker AI systems using HarvestState transitions (Phase 09)
- Spawn resource nodes and buildings on map (Phase 08-03/08-04)
- Use TeamResources for production costs and supply blocking (Phase 09)
- Emit economy events for replay files (integration in Phase 10+)

---
*Phase: 08-economy-foundation*
*Completed: 2026-02-14*
