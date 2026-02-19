---
phase: 26-string-contract-fix
verified: 2026-02-19T23:32:50Z
status: passed
score: 7/7 must-haves verified
---

# Phase 26: String Contract Fix Verification Report

**Phase Goal:** Fix all casing mismatches between Rust server and Python client so that interrupt detection, unit grouping, type selectors, and gap log rendering work correctly
**Verified:** 2026-02-19T23:32:50Z
**Status:** passed
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Event type checks in Python match server snake_case strings | VERIFIED | `event.get("event_type") == "building_under_attack"` (llm_agent.py:710); `event_type == "unit_under_attack"` (screen.py:274); zero PascalCase event_type comparisons found |
| 2 | BuildingUnderAttack interrupt correctly identifies TownHall buildings via building_id lookup from WorldModel | VERIFIED | llm_agent.py:710-722: unwraps serde envelope via `raw_data.get("BuildingUnderAttack", raw_data)`, extracts `building_id`, loops `world.buildings` to match `b.building_id == bid` and checks `btype == "TownHall"` |
| 3 | Screen renderer groups workers (unit_type=="worker") vs army correctly | VERIFIED | screen.py:421-422: `workers = [u for u in my_units if u.unit_type == "worker"]`, `army = [u for u in my_units if u.unit_type != "worker"]`; also _render_army_only:87 uses `u.unit_type != "worker"` |
| 4 | Type selectors (all_workers, idle_workers, all_army, idle_army) resolve to correct unit lists using lowercase unit_type | VERIFIED | action_translator.py:84-96: _TYPE_SELECTORS uses `("worker", ...)` and `("!worker", ...)`; _resolve_type_selector:357-359 checks `type_filter == "!worker"` then `u.unit_type == "worker"` |
| 5 | _should_interrupt does NOT fire for worker deaths (worker filter uses lowercase 'worker') | VERIFIED | llm_agent.py:735: `if unit and unit.unit_type != "worker"` — uses lowercase; worker deaths are skipped, non-workers trigger interrupt |
| 6 | Screen renderer correctly renders under-attack and target-lost events from gap log | VERIFIED | screen.py:274-287: `if event_type == "unit_under_attack"` and `if event_type == "target_lost"` with serde envelope unwrapping (lines 266-272); `_assess_urgency` in llm_agent.py:789 also uses `("unit_under_attack", "building_under_attack")` |
| 7 | Existing tests pass with updated lowercase unit_type in test fixtures | VERIFIED | 54/54 tests pass; UnitState fixtures use lowercase `unit_type="worker"`, `unit_type="marine"`, `unit_type="marauder"`, `unit_type="tank"`; produce command dicts retain PascalCase |

**Score:** 7/7 truths verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `agents/llm_agent.py` | Fixed event_type and unit_type casing in _should_interrupt and _assess_urgency | VERIFIED | 1295 lines; event_type checks use snake_case; unit_type check uses lowercase "worker"; serde envelope unwrap present |
| `agents/screen.py` | Fixed event_type casing in _SKIP_EVENT_TYPES and _format_server_event, fixed unit_type casing in unit grouping | VERIFIED | 744 lines; _SKIP_EVENT_TYPES (lines 190-193) uses snake_case; _format_server_event serde unwrap present; grouping uses lowercase |
| `agents/action_translator.py` | Fixed _TYPE_SELECTORS to use lowercase unit_type for observation comparisons | VERIFIED | 686 lines; _TYPE_SELECTORS uses `"worker"` and `"!worker"`; _resolve_type_selector uses `"!worker"` filter |
| `agents/world_model.py` | Fixed BuildingDestroyed event_type check to snake_case | VERIFIED | Line 570: `event.get("event_type") == "building_destroyed"` — snake_case confirmed |
| `agents/tests/test_action_translator.py` | Test fixtures use lowercase unit_type matching server observation format | VERIFIED | Lines 55-77: all UnitState fixtures use lowercase (worker, marine, marauder, tank); command dicts retain PascalCase "Marine" etc. |
| `agents/starter_bot.py` | Fixed worker filter to lowercase | VERIFIED | Line 68: `u["unit_type"] == "worker"` — lowercase confirmed; no PascalCase unit_type observation comparisons remain |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `agents/llm_agent.py` | `src/server/observation.rs` | event_type string matching | WIRED | `event.get("event_type") == "building_under_attack"` (line 710), matches server snake_case |
| `agents/llm_agent.py` | `src/server/observation.rs` | unit_type string matching | WIRED | `unit.unit_type != "worker"` (line 735), matches server lowercase |
| `agents/screen.py` | `src/server/observation.rs` | unit_type string matching | WIRED | `u.unit_type == "worker"` (line 421) and `u.unit_type != "worker"` (lines 422, 87) |
| `agents/action_translator.py` | `src/server/observation.rs` | type selector unit_type matching | WIRED | _TYPE_SELECTORS uses `"worker"`/`"!worker"` (lines 84-96), _resolve_type_selector checks `u.unit_type == "worker"` (line 358) |
| BuildingUnderAttack interrupt | WorldModel.buildings | building_id lookup | WIRED | llm_agent.py:716-722: iterates `world.buildings`, matches `b.building_id == bid`, reads `b.building_type` |
| serde envelope unwrap | event data fields | single-key dict detection | WIRED | Both llm_agent.py:713 and screen.py:267-272 correctly unwrap the serde externally-tagged envelope |

### Requirements Coverage

| Requirement | Status | Notes |
|-------------|--------|-------|
| INT-01: Event type PascalCase vs snake_case | SATISFIED | Zero PascalCase event_type comparisons remain; all use snake_case |
| INT-02: BuildingUnderAttack missing building_type | SATISFIED | building_id lookup from WorldModel implemented and wired |
| INT-03: Unit type PascalCase vs lowercase | SATISFIED | All observation-side comparisons use lowercase; command-side PascalCase preserved |
| FLOW-01: Base attack interrupt fires when TownHall attacked | SATISFIED | event_type check + serde unwrap + building_id lookup all correct |
| FLOW-02: Screen renderer groups workers vs army correctly | SATISFIED | lowercase "worker" comparisons in both _render_my_units and _render_army_only |
| FLOW-03: Type selectors resolve correctly | SATISFIED | lowercase unit_type in _TYPE_SELECTORS; tests pass |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `agents/action_translator.py` | 82 | Comment reads `"!Worker"` but code uses `"!worker"` | Info | Comment-only mismatch; code is correct |

The comment on line 82 (`# unit_type_filter: specific type string, "!Worker" for army`) is a minor stale comment — the actual code uses `"!worker"` correctly. This does not affect behavior.

### Human Verification Required

None identified. All observable truths can be verified structurally. Live end-to-end behavior (real WebSocket match where a TownHall is attacked) would confirm the interrupt fires in practice, but the structural wiring is complete and correct.

### Gaps Summary

No gaps. All 7 must-have truths are verified. All 6 required artifacts exist, are substantive (44–1295 lines each), and are correctly wired. The three integration bugs (INT-01, INT-02, INT-03) have all been closed:

- INT-01: Zero PascalCase event_type comparisons remain in any Python agent file.
- INT-02: BuildingUnderAttack interrupt correctly unwraps the serde externally-tagged envelope and looks up building_type from WorldModel via building_id.
- INT-03: All observation-side unit_type comparisons use lowercase; command-side PascalCase is preserved in VALID_UNIT_TYPES, SUPPLY_COSTS, and produce command dicts.
- 54/54 tests pass with updated lowercase unit_type fixtures.

---

_Verified: 2026-02-19T23:32:50Z_
_Verifier: Claude (gsd-verifier)_
