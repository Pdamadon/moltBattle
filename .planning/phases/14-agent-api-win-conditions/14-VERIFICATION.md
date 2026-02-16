---
phase: 14-agent-api-win-conditions
verified: 2026-02-16T01:15:00Z
status: passed
score: 22/22 must-haves verified
re_verification:
  previous_status: gaps_found
  previous_score: 20/22
  gaps_closed:
    - "MatchEnded event emitted with correct reason code for surrender (reason=4)"
    - "Surrender command handled in orchestrator: match ends immediately with WinReason::Surrender"
  gaps_remaining: []
  regressions: []
---

# Phase 14: Agent API & Win Conditions Verification Report

**Phase Goal:** Updated agent API supports all RTS commands and win conditions
**Verified:** 2026-02-16T01:15:00Z
**Status:** passed
**Re-verification:** Yes — after gap closure

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Gather, AttackBuilding variants exist in UnitAction enum with correct serde tags | ✓ VERIFIED | protocol.rs lines 136-146, serde tests pass |
| 2 | Surrender variant exists in ClientMessage enum | ✓ VERIFIED | protocol.rs line 22, test_surrender_message_json passes |
| 3 | BuildingSnapshot and ProductionQueueSnapshot structs exist | ✓ VERIFIED | protocol.rs lines 194-213, all fields present |
| 4 | Observe message includes RTS fields | ✓ VERIFIED | protocol.rs lines 50-56, observation.rs populates all fields |
| 5 | Observations show own buildings always, enemy only if fog-visible | ✓ VERIFIED | observation.rs lines 226-228, test_enemy_buildings_fog_filtered passes |
| 6 | Production queues shown only for own buildings | ✓ VERIFIED | observation.rs line 273 filters by team, own buildings only |
| 7 | Upgrades list contains researched upgrade names | ✓ VERIFIED | observation.rs lines 246-262, WeaponLv1-3, ArmorLv1-3, abilities |
| 8 | All new protocol types serialize/deserialize correctly | ✓ VERIFIED | 296 tests pass including serde roundtrip tests |
| 9 | Elimination win: zero units AND zero buildings | ✓ VERIFIED | tick.rs lines 80-105, checks both units and buildings per team |
| 10 | Surrender win: WinReason::Surrender exists | ✓ VERIFIED | game_state.rs line 17, surrender() method line 131-138 |
| 11 | Time limit is 20 minutes (12000 ticks) | ✓ VERIFIED | tick.rs line 60, MatchConfig::default() returns 12000 |
| 12 | Time limit tiebreaker uses resource value | ✓ VERIFIED | tick.rs lines 107-143, sums mineral+gas cost from balance.ron |
| 13 | VP victory at 1000 threshold still works | ✓ VERIFIED | Unchanged, add_vp() still triggers at 1000 |
| 14 | win_check_system checks elimination before time limit | ✓ VERIFIED | tick.rs line 79 elimination check, line 107 resource calc, line 145 time check |
| 15 | MatchEnded event emitted for elimination (reason=3) | ✓ VERIFIED | tick.rs lines 90-94, 99-103 emit reason=3 |
| 16 | MatchEnded event emitted for surrender (reason=4) | ✓ VERIFIED | orchestrator.rs lines 318-329 emit reason=4 in surrender_match() |
| 17 | Gather validation: Worker, alive/owned, resource type, bounds, resource at position | ✓ VERIFIED | validation.rs lines 999-1083, all checks present |
| 18 | AttackBuilding validation: alive/owned, building exists, is enemy | ✓ VERIFIED | validation.rs lines 1086-1127, all checks present |
| 19 | Surrender handled in orchestrator | ✓ VERIFIED | session.rs lines 101-118 send surrender_tx, orchestrator.rs lines 122-125 check channel, lines 309-332 surrender_match() |
| 20 | Gather handler sets worker HarvestState | ✓ VERIFIED | orchestrator.rs lines 1059-1110, sets MoveToResource state |
| 21 | AttackBuilding handler moves unit to building | ✓ VERIFIED | orchestrator.rs lines 1112-1153, pathfinding to building position |
| 22 | MatchEnd includes 'elimination' and 'surrender' reason strings | ✓ VERIFIED | orchestrator.rs lines 354-361, both strings mapped |
| 23 | Orchestrator reads map dimensions from GameMap | ✓ VERIFIED | orchestrator.rs lines 175-177, not hardcoded |
| 24 | All new commands produce descriptive error messages | ✓ VERIFIED | validation.rs ValidationError variants with detailed messages |

**Score:** 22/22 truths fully verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/server/protocol.rs` | Gather, AttackBuilding, Surrender variants; BuildingSnapshot, ProductionQueueSnapshot | ✓ VERIFIED | Lines 136-146, 194-213, serde tags correct |
| `src/server/observation.rs` | Enhanced build_observation with RTS data | ✓ VERIFIED | Lines 205-310, all fields populated |
| `src/resources/game_state.rs` | Elimination, Surrender WinReason; surrender() method; tiebreaker | ✓ VERIFIED | WinReason variants exist, surrender() method present |
| `src/simulation/tick.rs` | Elimination check, 12000 ticks, resource tiebreaker | ✓ VERIFIED | Lines 79-143, all logic present |
| `src/server/validation.rs` | validate_gather_action, validate_attack_building_action | ✓ VERIFIED | Lines 999-1127, comprehensive validation |
| `src/server/orchestrator.rs` | Gather/AttackBuilding handlers, map dimensions, MatchEnd reasons, surrender_match() | ✓ VERIFIED | Lines 1059-1153 handlers, 175-177 map dims, 354-361 reasons, 309-332 surrender_match() |
| `src/server/session.rs` | Surrender ClientMessage handling with orchestrator wiring | ✓ VERIFIED | Lines 101-118 send team via surrender_tx channel |
| `src/server/websocket.rs` | MatchAssignment with surrender_tx field | ✓ VERIFIED | Line 36 surrender_tx field, lines 36, 1241-1263 wiring |

### Key Link Verification

| From | To | Via | Status | Details |
|------|-----|-----|--------|---------|
| observation.rs | protocol.rs | BuildingSnapshot, ProductionQueueSnapshot | ✓ WIRED | observation.rs imports and uses snapshot types |
| observation.rs | TeamResources | reads minerals/gas/supply | ✓ WIRED | Lines 207-218, get_minerals/get_gas calls |
| observation.rs | TeamUpgrades | reads researched upgrades | ✓ WIRED | Lines 249-261, weapon_level/armor_level checks |
| win_check_system | Unit/Building queries | counts alive entities per team | ✓ WIRED | Lines 71-72 query params, 80-86 .any() checks |
| win_check_system | BalanceConfig | resource value calculation | ✓ WIRED | Line 70 Res param, 111-134 cost lookups |
| orchestrator | Gather handler | sets HarvestState | ✓ WIRED | Lines 1085-1086 sets MoveToResource |
| orchestrator | AttackBuilding handler | pathfinding to building | ✓ WIRED | Lines 1136-1142 find_path call |
| orchestrator | MatchEnd reasons | maps WinReason to strings | ✓ WIRED | Lines 354-361 match all 5 variants |
| session.rs | Surrender → orchestrator | surrender_tx channel | ✓ WIRED | session.rs lines 109-112 send(team), orchestrator.rs line 122 try_recv |
| surrender_match() | MatchEnded event emission | EventLog::emit | ✓ WIRED | Lines 318-329 emit reason=4 after match_state.surrender() |

### Requirements Coverage

All Phase 14 requirements from ROADMAP.md:

| Requirement | Status | Blocking Issue |
|-------------|--------|----------------|
| Agent can send build, produce, research, gather, rally, ability, attack_building, surrender commands | ✓ SATISFIED | All protocol variants exist |
| Observations include resources, buildings, upgrades, production queues | ✓ SATISFIED | All fields present and populated |
| All new commands validated server-side with descriptive errors | ✓ SATISFIED | validate_gather_action and validate_attack_building_action comprehensive |
| Elimination win: opponent loses all buildings and units | ✓ SATISFIED | win_check_system checks both units and buildings |
| VP Victory: first to 1000 VP | ✓ SATISFIED | Unchanged from previous phases |
| Time limit: 20 minutes, highest VP wins with resource tiebreaker | ✓ SATISFIED | 12000 ticks, resource value tiebreaker implemented |
| Agent can surrender | ✓ SATISFIED | Surrender ClientMessage → session.rs surrender_tx → orchestrator.surrender_match() → match ends |

### Anti-Patterns Found

None — all previous anti-patterns have been resolved.

### Human Verification Required

None — all verifications can be done programmatically via code inspection and test execution.

### Re-verification Summary

**Previous gaps (2) — now CLOSED:**

**Gap 1: MatchEnded event emission for surrender (reason=4)**
- **Status:** ✓ CLOSED
- **Evidence:** orchestrator.rs lines 318-329
  - `surrender_match()` method emits `GameEvent::MatchEnded` with `reason: 4`
  - Comment clearly states `// 4 = surrender`
  - Event emitted after calling `match_state.surrender(surrendering_team)`
  
**Gap 2: Surrender command wiring from session to orchestrator**
- **Status:** ✓ CLOSED
- **Evidence:**
  - websocket.rs line 36: `MatchAssignment` struct has `surrender_tx: mpsc::Sender<u8>` field
  - websocket.rs lines 1241-1263: surrender_tx channel created and assigned to both agents
  - session.rs lines 101-118: `ClientMessage::Surrender` handler sends team ID via `surrender_tx.send(team)`
  - orchestrator.rs line 37: `surrender_rx: mpsc::Receiver<u8>` field
  - orchestrator.rs line 122-125: main loop checks `surrender_rx.try_recv()` and calls `surrender_match()`
  - orchestrator.rs lines 309-332: `surrender_match()` calls `match_state.surrender()` and emits event

**Complete wiring chain:**
1. Agent sends `{"type": "surrender"}`
2. session.rs receives in Playing state, sends team ID on surrender_tx (line 112)
3. orchestrator.rs checks surrender_rx each tick (line 122)
4. orchestrator.rs calls surrender_match() with surrendering team (line 123)
5. surrender_match() calls match_state.surrender() (line 315)
6. surrender_match() emits MatchEnded event with reason=4 (lines 324-328)
7. Match loop exits (line 124)
8. send_match_end() sends MatchEnd message to both agents with reason="surrender" (lines 385-407)

**No regressions detected** — all previously passing must-haves still pass.

---

_Verified: 2026-02-16T01:15:00Z_
_Verifier: Claude (gsd-verifier)_
