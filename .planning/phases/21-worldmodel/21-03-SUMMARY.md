# 21-03 Summary: Income Rates + Gap Log + Failed Commands

**Status:** COMPLETE
**Duration:** ~5 min
**Date:** 2026-02-17

## What Was Done

### Task 1: Added income rates, gap log, and failed commands to WorldModel

Modified `agents/world_model.py` to add three features:

**New data types (dataclasses):**
- `ResourceSnapshot`: tick, minerals, gas -- for income rate sliding window
- `GapEntry`: tick, entry_type, data -- tracks state transitions between LLM calls
- `FailedCommand`: tick, command, reason -- records validation failures and server errors

**Income rate calculation (WMOD-03):**
- Sliding window of `ResourceSnapshot` entries in a `deque(maxlen=50)` (~5 seconds of ticks)
- `minerals_per_sec` and `gas_per_sec` calculated on each ingest() using net deltas
- Formula: `(current - oldest) / tick_delta * 10` (10 ticks per second)
- Uses net deltas (simple approach from research); spending causes temporary dips that average out

**Gap log (WMOD-04):**
- `gap_log: deque[GapEntry]` with maxlen=200 accumulates between LLM calls
- Previous state tracked via `_prev_my_unit_keys`, `_prev_enemy_unit_keys`, `_prev_building_keys`, `_prev_cp_owners_gap`
- Entry types generated on each ingest():
  - `event`: Server events forwarded directly
  - `unit_spawned`: New unit appeared (mine or enemy)
  - `unit_died`: Unit confirmed dead (mine or enemy)
  - `unit_fogged`: Enemy unit left vision (now in fog_memory)
  - `unit_returned`: Enemy unit reappeared from fog memory
  - `building_started`: New building appeared in observation
  - `building_completed`: Building transitioned from constructing to ready
  - `building_destroyed`: Building disappeared from observation
  - `cp_changed`: Control point owner changed
  - `command_failed`: Failed command recorded (via record_failed_command)
- Does NOT track individual HP changes (prevents gap log explosion during combat -- Pitfall 2)
- Fog memory integration: snapshots fog_memory keys before `_update_fog_memory()` to correctly detect returning vs newly spawned enemies

**Failed command history (WMOD-06):**
- `failed_commands: list[FailedCommand]` stores validation failures and server errors
- `record_failed_command(tick, command, reason)` appends to both `failed_commands` and `gap_log`
- `consume_failed_commands()` returns and clears the list (consume-and-reset pattern)
- `consume_gap_log()` returns and clears the gap log (consume-and-reset pattern)

### Task 2: Wired failed command recording into llm_agent.py

Modified `agents/llm_agent.py` at three call sites:

1. **`_stream_decision()`**: Added `else` branch after `validate_action()` returns None -- calls `self.world.record_failed_command(tick, raw_action, "validation_failed")`
2. **`_batch_decision()`**: Added `on_reject` callback parameter to `parse_llm_response()` -- lambda calls `self.world.record_failed_command(tick, action, "validation_failed")`
3. **`_ws_listener()`**: Added `record_failed_command()` call in the `msg_type == "error"` handler -- records server errors with error code and message

Also added `on_reject` optional callback parameter to `parse_llm_response()` function signature.

## Verification Results

| Check | Expected | Actual |
|-------|----------|--------|
| `WorldModel(); print(minerals_per_sec, gap_log, failed_commands)` | `0.0 0 0` | `0.0 0 0` |
| `grep -c "record_failed_command" agents/llm_agent.py` | >= 2 | 3 |
| `grep -c "consume_gap_log\|consume_failed_commands" agents/world_model.py` | >= 2 | 2 |
| Income rates calculated after 2 ticks | Positive rate | 50.0 minerals/sec |
| Gap log has unit_spawned entries | Present | Present |
| Gap log has command_failed entries | Present | Present |
| Gap log has building lifecycle entries | Started/completed/destroyed | All present |
| Gap log has cp_changed entries | Present | Present |
| HP change does NOT generate gap entry | No entries | No entries (Pitfall 2 avoided) |
| consume_gap_log clears the log | len(gap_log) == 0 | 0 |
| consume_failed_commands clears the list | len(failed_commands) == 0 | 0 |
| No syntax errors in either file | py_compile passes | Passes |

## Key Decisions

| Decision | Rationale |
|----------|-----------|
| Separate `_prev_cp_owners_gap` from existing `prev_cp_owners` | Existing field is a list used for trigger logic; gap log needs a dict keyed by CP id for per-CP diffing |
| Snapshot fog keys before `_update_fog_memory()` | Fog update removes reappeared units from fog_memory; gap log needs pre-update state to detect `unit_returned` |
| Lost enemy units: check fog_memory (post-update) for fogged, check observation for dead | Fog update has already run by this point, so if key is in fog_memory it was just fogged; otherwise check if dead in obs |
| `on_reject` callback on `parse_llm_response()` | Least intrusive way to hook failed command recording into the batch path without restructuring parse logic |
| Server errors recorded with `{"server_error": code}` as command dict | Provides structured data for the LLM to understand what went wrong |

## Files Modified

| File | Action | Lines |
|------|--------|-------|
| `agents/world_model.py` | Modified (added 3 data types, income rates, gap log, failed commands) | ~606 (was ~279 before 21-02) |
| `agents/llm_agent.py` | Modified (added 3 record_failed_command call sites, on_reject callback) | ~977 (was ~970) |

## What's Next

- **Phase 22 (Screen Renderer)**: Will call `consume_gap_log()` and `consume_failed_commands()` to display changes and failures in the LLM prompt
- **Phase 23 (Action Translator)**: Will call `record_failed_command()` for translation failures
