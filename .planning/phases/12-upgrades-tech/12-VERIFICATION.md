---
phase: 12-upgrades-tech
verified: 2026-02-15T04:32:08Z
status: passed
score: 7/7 must-haves verified
re_verification:
  previous_status: gaps_found
  previous_score: 2/7 (2 verified, 2 partial, 3 failed)
  gaps_closed:
    - "Weapon upgrades (levels 1-3) researched at Armory add +1 attack damage to all combat units"
    - "Armor upgrades (levels 1-3) researched at Armory add +1 armor to all combat units"
    - "Marine can use Stim Pack (+50% attack speed for 10s, costs 10 HP, 30s cooldown, requires Tech Lab research)"
    - "Tank can toggle Siege Mode (immobile, double damage, +range, splash, requires Tech Lab research)"
    - "Scout can Cloak (invisible for 8s, breaks on attack, 25s cooldown, requires Tech Lab research)"
  gaps_remaining: []
  regressions: []
---

# Phase 12: Upgrades & Tech Verification Report

**Phase Goal:** Research unlocks weapons, armor, and advanced abilities
**Verified:** 2026-02-15T04:32:08Z
**Status:** passed
**Re-verification:** Yes — after gap closure (plans 12-05, 12-06)

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Weapon upgrades (levels 1-3) researched at Armory add +1 attack damage to all combat units | ✓ VERIFIED | Research handler deducts resources and attaches UpgradeState (orchestrator.rs:779-906), upgrade_research_system completes research (upgrades.rs:10-68), combat applies weapon_level bonus (combat.rs:187, 304), tests confirm +1 damage per level (combat.rs:1367-1405) |
| 2 | Armor upgrades (levels 1-3) researched at Armory add +1 armor to all combat units | ✓ VERIFIED | Research handler attaches UpgradeState (orchestrator.rs:849-859), combat applies armor_level reduction (combat.rs:207, 321), tests confirm +1 armor per level (combat.rs:1407-1445) |
| 3 | Weapon and armor levels must be researched in order (1 → 2 → 3) | ✓ VERIFIED | TeamUpgrades.can_research enforces sequential ordering (upgrades.rs:113-126), Research handler validates via can_research (orchestrator.rs:825), tests verify sequential enforcement (upgrades.rs:150-190) |
| 4 | Upgrades apply globally to all current and future units of that team | ✓ VERIFIED | TeamUpgrades resource queried in combat_system (combat.rs:121), weapon/armor bonuses applied to all units of team (combat.rs:187, 207, 304, 321), tests confirm global application (combat.rs:1447-1495) |
| 5 | Marine can use Stim Pack (+50% attack speed for 10s, costs 10 HP, 30s cooldown, requires Tech Lab research) | ✓ VERIFIED | UseAbility handler checks unlock (orchestrator.rs:930), deducts HP (962-963), activates (964-967), combat applies 50% cooldown reduction (combat.rs:232-237, 347-351), test confirms mechanic (combat.rs:1599-1625) |
| 6 | Tank can toggle Siege Mode (immobile, double damage, +range, splash, requires Tech Lab research) | ✓ VERIFIED | UseAbility handler checks unlock (orchestrator.rs:974), starts transformation (1001-1004), siege_mode_system completes toggle (abilities.rs:114-138), combat applies 2x damage and +3 range (combat.rs:252-300), **splash now gated on is_active && !is_transforming** (combat.rs:386-401), movement blocks when active (movement.rs:18-20), tests confirm (abilities.rs:399-432, combat.rs:796-845) |
| 7 | Scout can Cloak (invisible for 8s, breaks on attack, 25s cooldown, requires Tech Lab research) | ✓ VERIFIED | UseAbility handler checks unlock (orchestrator.rs:1011), activates and inserts Cloaked marker (1038-1042), cloak_system decrements duration (abilities.rs:140-160), combat breaks cloak on attack (combat.rs:240-246, 355-361), test confirms break-on-attack (combat.rs:1738-1771) |

**Score:** 7/7 truths fully verified (100%)

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/resources/upgrades.rs` | TeamUpgrades resource, UpgradeType enum | ✓ VERIFIED | 294 lines, TeamUpgrades with weapon_level[2], armor_level[2], unlock booleans; UpgradeType with 9 variants; 14 tests; can_research enforces ordering |
| `data/balance.ron` | Upgrade costs and research times | ✓ VERIFIED | Lines 211-227: weapon/armor arrays (3 levels each), abilities map (StimPack, SiegeMode, Cloak) with minerals, gas, research_time |
| `src/resources/balance.rs` | UpgradeBalanceConfig deserialization | ✓ VERIFIED | Lines 94-121: UpgradeLevelConfig, UpgradesConfig structs |
| `src/server/protocol.rs` | Research action, UseAbility action | ✓ VERIFIED | Line 117-121: Research action; Line 123-126: UseAbility action |
| `src/systems/upgrades.rs` | upgrade_research_system | ✓ VERIFIED | 262 lines, decrements timers, applies upgrades, emits events; 6 tests |
| `src/server/validation.rs` | validate_research_action | ✓ VERIFIED | Line 830+: Full validation with 4 tests (not called directly due to borrow checker, logic replicated inline) |
| `src/systems/combat.rs` | Weapon/armor bonuses in damage pipeline | ✓ VERIFIED | Line 187, 207, 304, 321: weapon/armor bonuses applied; StimPack cooldown reduction (232-237, 347-351); SiegeMode damage/range (252-300); **Splash gated on siege.is_active && !is_transforming** (386-401); Cloak break (240-246, 355-361) |
| `src/components/abilities.rs` | StimPack, SiegeMode, Cloak components | ✓ VERIFIED | Line 53-81: All three components with correct fields; Cloaked marker (81) |
| `src/components/unit.rs` | Ability components attached at spawn | ✓ VERIFIED | Line 232-259: spawn_unit attaches StimPack (Marine), SiegeMode (Tank), Cloak (Scout) |
| `src/systems/abilities.rs` | stim_pack_system, siege_mode_system, cloak_system | ✓ VERIFIED | Line 97-160: All three systems decrement duration/cooldown, deactivate on expiry, 6 tests |
| `src/server/orchestrator.rs` | Research action handler | ✓ VERIFIED | **GAP CLOSED:** Line 779-906: Full implementation validates building, parses UpgradeType, checks can_research, deducts resources (minerals/gas), attaches UpgradeState with research_time from balance.ron |
| `src/server/orchestrator.rs` | UseAbility action handler | ✓ VERIFIED | **GAP CLOSED:** Line 908-1049: Full implementation checks TeamUpgrades unlock status, validates cooldown/state, activates StimPack (HP deduct), SiegeMode (transformation), Cloak (marker insert) |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|----|--------|---------|
| src/server/orchestrator.rs | src/resources/upgrades.rs | Research handler uses UpgradeType, TeamUpgrades | ✓ WIRED | **GAP CLOSED:** Research handler parses UpgradeType (orchestrator.rs:808), checks TeamUpgrades.can_research (825), attaches UpgradeState (901-904) |
| src/server/orchestrator.rs | src/resources/balance.rs | Research handler reads upgrade costs/times | ✓ WIRED | **GAP CLOSED:** Research handler extracts balance config (orchestrator.rs:833), matches UpgradeType to weapon/armor/abilities config (836-873), uses research_time for UpgradeState |
| src/server/orchestrator.rs | src/resources/team_resources.rs | Research handler deducts minerals/gas | ✓ WIRED | **GAP CLOSED:** Research handler validates resources (876-883), deducts via spend_minerals/spend_gas (891-892) |
| src/server/orchestrator.rs | src/components/abilities.rs | UseAbility handler activates StimPack, SiegeMode, Cloak | ✓ WIRED | **GAP CLOSED:** UseAbility handler checks unlock (orchestrator.rs:930, 974, 1011), modifies component state (964-967, 1001-1004, 1038-1042), deducts HP for StimPack (962-963), inserts Cloaked marker (1042) |
| src/systems/upgrades.rs | src/resources/upgrades.rs | System mutates TeamUpgrades | ✓ WIRED | upgrade_research_system queries TeamUpgrades (upgrades.rs:10), calls upgrade_weapon/upgrade_armor (29, 32), sets unlock flags (35-43) |
| src/systems/combat.rs | src/resources/upgrades.rs | Combat reads weapon_level/armor_level | ✓ WIRED | combat_system queries TeamUpgrades (combat.rs:121), reads weapon_level (187, 304), armor_level (207, 321) |
| src/systems/combat.rs | src/components/abilities.rs | Combat reads StimPack/SiegeMode for modifiers | ✓ WIRED | combat_system queries StimPack (combat.rs:118), applies cooldown reduction (232-237, 347-351); queries SiegeMode (118), applies damage/range (252-300), **splash gated on is_active && !is_transforming** (386-401) |
| src/systems/movement.rs | src/components/abilities.rs | Movement blocks when SiegeMode active | ✓ WIRED | movement_system queries SiegeMode (movement.rs:11), blocks movement when is_active OR is_transforming (18-20) |
| src/systems/combat.rs | src/components/abilities.rs | Combat breaks Cloak on attack | ✓ WIRED | combat_system removes Cloaked marker on attack (combat.rs:240-246, 355-361), test confirms (1738-1771) |
| src/simulation/tick.rs | All ability/upgrade systems | Systems scheduled in tick loop | ✓ WIRED | Tick schedule imports and schedules stim_pack_system (tick.rs:146), siege_mode_system (147), cloak_system (148), upgrade_research_system (159) |

### Requirements Coverage

| Requirement | Status | Blocking Issue |
|-------------|--------|----------------|
| UPGR-01: Weapon upgrades add +1 damage | ✓ SATISFIED | **GAP CLOSED:** Research handler operational (orchestrator.rs:779-906), combat integration verified (combat.rs:187, 304) |
| UPGR-02: Armor upgrades add +1 armor | ✓ SATISFIED | **GAP CLOSED:** Research handler operational (orchestrator.rs:779-906), combat integration verified (combat.rs:207, 321) |
| UPGR-03: Sequential ordering enforced | ✓ SATISFIED | TeamUpgrades.can_research enforces ordering (upgrades.rs:113-126), Research handler validates (orchestrator.rs:825) |
| UPGR-04: One upgrade at a time | ✓ SATISFIED | Research handler checks for existing UpgradeState (orchestrator.rs:796-799), rejects if already researching |
| UPGR-05: Global application | ✓ SATISFIED | TeamUpgrades resource accessed in combat_system (combat.rs:121), applies to all units of team |
| UPGR-06: Building destruction cancels | ✓ SATISFIED | UpgradeState removed on despawn (test line 226-261 in upgrades.rs) |
| ABIL-01: Stim Pack | ✓ SATISFIED | **GAP CLOSED:** UseAbility handler checks unlock (orchestrator.rs:930), deducts HP (962-963), activates (964-967), combat applies bonus (combat.rs:232-237) |
| ABIL-02: Siege Mode | ✓ SATISFIED | **GAP CLOSED:** UseAbility handler checks unlock (orchestrator.rs:974), starts transformation (1001-1004), combat applies modifiers (combat.rs:252-300), **splash gated on is_active && !is_transforming** (386-401) |
| ABIL-03: Cloak | ✓ SATISFIED | **GAP CLOSED:** UseAbility handler checks unlock (orchestrator.rs:1011), activates and inserts marker (1038-1042), combat breaks on attack (combat.rs:240-246, 355-361) |

### Anti-Patterns Found

**All previous anti-patterns RESOLVED:**

| File | Line | Pattern | Severity | Status |
|------|------|---------|----------|--------|
| src/server/orchestrator.rs | 779-906 | Research handler stub | 🛑 Blocker | ✅ FIXED by plan 12-05 |
| src/server/orchestrator.rs | 908-1049 | UseAbility handler stub | 🛑 Blocker | ✅ FIXED by plan 12-06 |
| src/systems/combat.rs | 386-401 | Tank splash always on | ⚠️ Warning | ✅ FIXED by plan 12-06 (now gated on is_active && !is_transforming) |

**No new anti-patterns detected.**

### Human Verification Required

None - all gaps are programmatically verifiable and have been verified.

### Gaps Summary

**ALL GAPS CLOSED** ✓

**Previous gaps (5 total):**

1. **Research handler stub (orchestrator.rs)** — ✅ FIXED by plan 12-05
   - Now fully implemented with inline validation, resource deduction, UpgradeState attachment
   - Validates building ownership, completion, upgrade type, sequential prerequisites, resources
   - Deducts minerals/gas from TeamResources
   - Attaches UpgradeState component with correct research_time from balance.ron
   - Evidence: orchestrator.rs lines 779-906

2. **UseAbility handler stub for StimPack** — ✅ FIXED by plan 12-06
   - Now checks TeamUpgrades.unlocked_stim_pack[team]
   - Validates cooldown, active state, and HP sufficiency
   - Deducts 10 HP as specified in ABIL-01
   - Activates StimPack (is_active=true, duration_remaining=100)
   - Evidence: orchestrator.rs lines 926-968

3. **UseAbility handler stub for SiegeMode** — ✅ FIXED by plan 12-06
   - Now checks TeamUpgrades.unlocked_siege_mode[team]
   - Validates not already transforming
   - Starts transformation (is_transforming=true, transform_ticks_remaining=20)
   - siege_mode_system completes toggle after 20 ticks
   - Evidence: orchestrator.rs lines 970-1005

4. **UseAbility handler stub for Cloak** — ✅ FIXED by plan 12-06
   - Now checks TeamUpgrades.unlocked_cloak[team]
   - Validates cooldown and active state
   - Activates Cloak (is_active=true, duration_remaining=80)
   - Inserts Cloaked marker component for visibility system
   - Evidence: orchestrator.rs lines 1007-1043

5. **Tank splash always on, not siege-gated** — ✅ FIXED by plan 12-06
   - Tank splash damage now only applies when siege.is_active && !siege.is_transforming
   - Normal-mode Tank attacks are single-target only
   - Tests updated to activate siege mode before expecting splash
   - Evidence: combat.rs lines 386-401

**Phase 12 goal fully achieved.** All infrastructure was already substantive (resources, components, systems), and the critical action handlers are now fully implemented and wired. Agents can now research upgrades and activate abilities.

---

_Verified: 2026-02-15T04:32:08Z_
_Verifier: Claude (gsd-verifier)_
_Re-verification after gap closure plans 12-05, 12-06_
