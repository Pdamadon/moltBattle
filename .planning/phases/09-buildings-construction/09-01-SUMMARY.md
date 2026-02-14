---
phase: 09-buildings-construction
plan: 01
subsystem: construction
tags: [bevy_ecs, balance, building-types, ron]

# Dependency graph
requires:
  - phase: 08-economy-foundation
    provides: TeamResources, TownHall/Refinery components, BuildingId type
provides:
  - BuildingType enum with 8 variants and tech prerequisite chain
  - Building, ConstructionState, ProductionQueue components
  - Complete balance.ron with all 8 building types including costs, stats, build_time, footprint
affects: [09-02-placement-validation, 09-03-construction-mechanics, 09-04-production-queue]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - BuildingType enum matches balance.ron PascalCase keys via serde rename_all
    - ConstructionState.current_hp_fraction() provides gradual HP scaling (10% base + 90% from progress)
    - Tech prerequisite chain: TownHall <- Barracks <- Armory <- TechLab

key-files:
  created: []
  modified:
    - src/components/building.rs
    - src/resources/balance.rs
    - data/balance.ron

key-decisions:
  - "BuildingType enum uses serde rename_all for PascalCase matching with balance.ron"
  - "ConstructionState tracks constructor Entity reference for multi-worker construction tracking"
  - "ProductionQueue max 5 items matching standard RTS production queue depth"
  - "Turret vision_radius is 5 (attack range handled separately in later plans)"
  - "TownHall/Refinery marker components kept alongside new Building component for economy system queries"

patterns-established:
  - "BuildingType.prerequisite() encodes tech tree: None for base buildings, Some(prerequisite) for advanced"
  - "BuildingType.balance_key() provides string key for balance config lookup"
  - "BuildingType.can_produce() identifies production buildings (TownHall, Barracks, Armory, TechLab)"

# Metrics
duration: 2min
completed: 2026-02-14
---

# Phase 09 Plan 01: Building Types & Balance Summary

**8 building types with tech prerequisites, construction mechanics, and production queues - foundation for entire construction system**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-14T21:52:38Z
- **Completed:** 2026-02-14T21:55:25Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- Defined all 8 BuildingType variants with complete balance data
- Established tech prerequisite chain (TownHall <- Barracks <- Armory <- TechLab)
- Created ConstructionState component with gradual HP scaling algorithm
- Created ProductionQueue component with 5-item queue capacity
- Added build_time and footprint fields to balance config for all buildings

## Task Commits

Each task was committed atomically:

1. **Task 1: Expand balance.ron and BuildingStatsConfig** - `f09af21` (feat)
2. **Task 2: Create BuildingType enum and building components** - `26c3962` (feat)

## Files Created/Modified
- `src/components/building.rs` - Added BuildingType enum (8 variants), Building component, ConstructionState component with HP fraction calculation, ProductionQueue component with queue management methods
- `src/resources/balance.rs` - Added build_time and footprint fields to BuildingStatsConfig
- `data/balance.ron` - Added 6 new building types (Barracks, Armory, TechLab, Turret, SupplyDepot, Watchtower), added build_time and footprint to existing TownHall and Refinery

## Decisions Made

**BuildingType enum serde rename_all:**
- Used `#[serde(rename_all = "PascalCase")]` so enum variants automatically match balance.ron keys
- Eliminates need for manual string matching logic
- balance_key() method returns matching key for runtime lookups

**ConstructionState.constructor Entity reference:**
- Stores reference to constructing worker Entity
- Enables multi-worker construction tracking in future (though not implemented in v2.0)
- Provides foundation for worker reassignment on construction cancel

**ProductionQueue 5-item max:**
- Standard RTS depth (StarCraft uses 5, allows strategic queue management)
- can_queue() method enforces limit before adding items
- is_producing() checks current_timer for active production state

**Turret vision_radius separation:**
- Turret vision_radius is 5 (for fog of war)
- Attack range will be handled separately in BLDG-08 (Turret combat mechanics)
- This separation allows vision and combat to be balanced independently

**TownHall/Refinery dual identity:**
- Kept existing TownHall and Refinery marker components
- Economy systems query these for efficient worker drop-off and gas geyser filtering
- New Building component added alongside for construction system queries
- Avoids breaking existing Phase 8 economy systems

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

**Ready for 09-02 (Placement Validation):**
- BuildingType.footprint() data available via balance config lookup
- Tech prerequisites defined via BuildingType.prerequisite()
- All 8 building types present with complete stats

**Ready for 09-03 (Construction Mechanics):**
- ConstructionState component defined with progress tracking
- current_hp_fraction() algorithm ready for HP scaling during construction
- build_rate calculation ready (100 / build_time from balance)

**Ready for 09-04 (Production Queue):**
- ProductionQueue component defined with queue and timer
- can_queue() and is_producing() methods ready for queue management
- BuildingType.can_produce() identifies production buildings

**No blockers.** All building type definitions complete and tested.

---
*Phase: 09-buildings-construction*
*Completed: 2026-02-14*
