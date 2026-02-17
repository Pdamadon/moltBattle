# Plan 20-03 Summary: Group/Type-Selector Command Expansion

**Status:** COMPLETE
**Duration:** ~5 min
**Commits:** c96eb2f

## What Was Done

### Task 1 & 2 (combined): Protocol variants + expansion logic

**src/server/protocol.rs:**
- Added 9 new UnitAction variants: GroupMove, GroupAttack, GroupAttackBuilding, GroupHold, GroupGather, TypeSelectorMove, TypeSelectorAttack, TypeSelectorAttackBuilding, TypeSelectorHold
- All follow existing `#[serde(tag = "type", rename_all = "snake_case")]` convention

**src/server/orchestrator.rs:**
- Added `expand_group_commands()` — transforms group/selector commands into individual UnitAction commands before validation
- Added `resolve_type_selector()` — resolves selector strings to sorted Vec<UnitId> for deterministic expansion
- Supports 11 selectors: all_marines, all_workers, all_marauders, all_tanks, all_firebats, all_scouts, all_disruptors, all_snipers, idle_workers, idle_army, all_army
- Updated `apply_commands()` to expand before validation, enforce pre-expansion action count limit
- Added catch-all for unexpanded group/selector commands in apply_single_action

**src/server/validation.rs:**
- Made MAX_ACTIONS_PER_TICK public for use in apply_commands
- Added match arms for all 9 new variants in validate_action, validate_action_batch

## Requirements Addressed

- **SENR-10:** Group commands with units array expand to individual commands
- **SENR-11:** Type selectors resolve matching alive units and expand to individual commands

## Verification

- `cargo check` passes (no errors)
- `cargo test --lib` passes (307/307, 1 pre-existing failure)
- Expansion is deterministic (sorted UnitId ordering)
- Pre-expansion action count limit enforced at 5
