# Phase 25: Benchmarking & Replay - Research

**Researched:** 2026-02-18
**Domain:** LLM decision logging, match metrics, command traceability, replay integration
**Confidence:** HIGH

## Summary

Phase 25 instruments the existing Python agent call cycle to log every LLM decision, track match-level metrics, and make every server command traceable back to a specific LLM call. This is a pure Python-side instrumentation phase -- no Rust server changes are needed.

The existing codebase already has most of the timing infrastructure in place. `_call_cycle()`, `_stream_into_queue()`, and `_batch_into_queue()` already measure `t0 = time.monotonic()` and compute elapsed times. `TranslationResult` already separates reasoning text from actions. The existing replay system (`.mbreplay` binary format, Rust server-side) handles game state replay -- Phase 25 adds a parallel Python-side JSON decision log that can be loaded alongside the game replay for model comparison.

**Primary recommendation:** Create a `DecisionLogger` class in a new `agents/decision_logger.py` file. Each LLM call gets a monotonically incrementing decision ID (simple integer counter, not UUID -- UUIDs add dependency and complexity for no benefit). The logger collects `DecisionRecord` dataclasses and writes them to a JSON Lines (`.jsonl`) file at match end. A `MatchMetrics` class accumulates running statistics. Command traceability is achieved by stamping each queued action with the current `decision_id` before sending to the server.

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| Python stdlib `json` | 3.12+ | JSONL serialization | Already used everywhere in the agent |
| Python stdlib `time` | 3.12+ | Monotonic timestamps | Already used for t0/elapsed timing |
| Python stdlib `dataclasses` | 3.12+ | DecisionRecord, MatchMetrics | Already used for TranslationResult, WorldModel types |
| Python stdlib `pathlib` | 3.12+ | Output file paths | Standard Python path handling |
| Python stdlib `statistics` | 3.12+ | Latency distribution (mean, median, stdev) | Lightweight, no external dependency |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| Python stdlib `logging` | 3.12+ | Debug output for decision logging | Already used throughout agent |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Simple integer decision IDs | UUID4 | UUID adds `uuid` import and 36-char strings for no benefit -- decisions are match-scoped, not globally unique |
| JSON Lines (.jsonl) | SQLite | SQLite adds complexity; JSONL is grep-friendly, appendable, human-readable |
| Python `statistics` module | numpy/scipy | Massive overkill for mean/median/stdev/percentile of a few hundred values |
| Separate .jsonl file | Embed in .mbreplay | .mbreplay is Rust binary format with postcard+zstd -- Python cannot write to it without FFI |

**Installation:**
```bash
# No new dependencies needed -- all stdlib
```

## Architecture Patterns

### Recommended Project Structure
```
agents/
    decision_logger.py   # NEW: DecisionLogger, DecisionRecord, MatchMetrics
    llm_agent.py         # MODIFIED: integrate DecisionLogger into call cycle
    world_model.py       # UNCHANGED
    action_translator.py # UNCHANGED
    screen.py            # UNCHANGED
    tests/
        test_decision_logger.py  # NEW: unit tests
```

### Pattern 1: DecisionRecord Dataclass
**What:** Each LLM call produces a `DecisionRecord` with all BNCH-01 fields.
**When to use:** Created at the START of each LLM call, completed at the END.

```python
@dataclass
class DecisionRecord:
    decision_id: int                 # Monotonically increasing per match
    tick: int                        # Game tick when LLM was called
    timestamp: float                 # time.monotonic() at call start
    is_emergency: bool               # True if interrupt/emergency re-call
    urgency: str                     # "combat" / "alert" / "economy"
    reasoning: str                   # Extracted reasoning text from LLM output
    actions_issued: list[dict]       # Validated actions that were queued
    actions_failed: list[dict]       # Actions that failed validation
    latency_total_sec: float         # Total time from call start to all actions queued
    latency_first_action_sec: float | None  # Time to first valid action (streaming)
    prompt_length: int               # Character count of observation/prompt
    response_length: int             # Character count of raw LLM response
```

### Pattern 2: Command Stamping via decision_id
**What:** Every action dict queued to CommandQueue gets a `_decision_id` field (underscore prefix = metadata, not sent to server). When `_queue_consumer` sends the action to the server, the `_decision_id` is logged but stripped before sending.
**When to use:** In `_stream_into_queue()` and `_batch_into_queue()`.

```python
# In _stream_into_queue / _batch_into_queue:
validated["_decision_id"] = current_decision_id
self.command_queue.append_one(validated)

# In _queue_consumer (before sending to server):
decision_id = action.pop("_decision_id", None)
# Log: command X traces to decision Y
```

### Pattern 3: JSON Lines Output
**What:** One JSON object per line, one line per decision. Match summary as the final line.
**When to use:** Written at match end by `DecisionLogger.save()`.

```
{"type":"decision","decision_id":0,"tick":5,...}
{"type":"decision","decision_id":1,"tick":42,...}
{"type":"decision","decision_id":2,"tick":85,...}
{"type":"match_summary","total_decisions":3,"total_commands":12,...}
```

### Pattern 4: MatchMetrics Running Accumulation
**What:** A `MatchMetrics` class that accumulates statistics as decisions complete. No post-processing needed -- the final state IS the match summary.
**When to use:** Updated after each decision completes.

```python
@dataclass
class MatchMetrics:
    total_decisions: int = 0
    total_commands_issued: int = 0
    total_commands_failed: int = 0
    latencies: list[float] = field(default_factory=list)
    emergency_calls: int = 0
    # Computed at save time:
    # latency_mean, latency_median, latency_p95, latency_max
    # invalid_action_rate = failed / (issued + failed)
```

### Anti-Patterns to Avoid
- **Writing to file per-decision:** Disk I/O during the game loop adds latency. Accumulate in memory, write once at match end.
- **Modifying WorldModel or ActionTranslator for logging:** These layers should remain unaware of benchmarking. Logging wraps around them, not inside them.
- **Sending _decision_id to the server:** The server protocol doesn't know about decision IDs. Strip before sending.
- **Using global state for the logger:** Pass the logger as a dependency to the agent, just like provider/translator.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Latency percentiles | Custom percentile calc | `statistics.quantiles(data, n=20)` | Handles edge cases, already in stdlib |
| Unique file naming | Manual timestamp formatting | `pathlib.Path` + match_id | match_id is already a UUID from the server |
| JSON serialization of dataclasses | Custom dict conversion | `dataclasses.asdict()` | Handles nested dataclasses automatically |
| Thread-safe logging | Locks/queues | N/A -- agent is single-threaded asyncio | No concurrency issues to solve |

**Key insight:** This phase has zero external dependencies. Every tool needed is in Python stdlib. The agent is single-threaded asyncio, so no thread-safety concerns. The existing timing code (`t0`, `elapsed`, `first_action_time`) already computes what BNCH-01/02 need -- the task is to capture and persist these values, not compute new ones.

## Common Pitfalls

### Pitfall 1: Mutating actions after stamping
**What goes wrong:** If `_decision_id` is added to the action dict and the dict is later modified (e.g., by OrderTracker or during serialization), the stamp could be lost or leak into the server message.
**Why it happens:** Action dicts are mutable and shared across references.
**How to avoid:** Pop `_decision_id` from the action dict in `_queue_consumer` BEFORE sending to server. The popped value is logged; the dict sent to the server has no extra fields.
**Warning signs:** Server error messages about unknown fields, or decision_id appearing in server logs.

### Pitfall 2: Blocking the event loop with file I/O
**What goes wrong:** Calling `open().write()` synchronously during the game loop blocks asyncio.
**Why it happens:** Python file I/O is blocking.
**How to avoid:** Only write the JSONL file at match end (after match_ended is True and the game loop exits). All decisions are accumulated in a list in memory. A typical match has ~100-500 decisions, each ~1KB -- easily fits in memory.
**Warning signs:** Tick timeouts or increased latency during matches.

### Pitfall 3: Missing emergency call decisions
**What goes wrong:** Emergency re-calls (interrupt path in `_call_cycle`) bypass the normal decision flow and don't get logged.
**Why it happens:** Emergency calls go through a different code path than normal calls.
**How to avoid:** Both `_stream_into_queue` and `_batch_into_queue` are called from both normal and emergency paths. The decision_id stamping and record creation should be in these methods (or a wrapper), not in the caller.
**Warning signs:** Decision count doesn't match actual LLM call count; gaps in decision_id sequence.

### Pitfall 4: Logging raw LLM response in decision record
**What goes wrong:** Storing the full raw LLM response text (potentially 2000+ chars of JSON) balloons the JSONL file size.
**Why it happens:** BNCH-01 says "reasoning text" not "full response."
**How to avoid:** Store only the extracted reasoning text (from TranslationResult.reasoning). The actions are already stored separately in `actions_issued`. For batch mode, TranslationResult gives us this. For streaming mode, reasoning isn't extracted inline -- store an empty string or reconstruct from the buffer.
**Warning signs:** JSONL files growing to 10MB+ per match.

### Pitfall 5: Coupling replay format to decision log
**What goes wrong:** Trying to embed decision data in the .mbreplay binary format requires Rust changes and cross-language serialization.
**Why it happens:** BNCH-04 says "match replay includes full LLM decision history alongside game replay."
**How to avoid:** "Alongside" = separate file, same directory. The .mbreplay file is the game replay (Rust, binary, zstd). The .jsonl file is the decision log (Python, text). A viewer or analysis tool loads both. The match_id links them.
**Warning signs:** Attempting to modify Rust replay code, postcard serialization errors.

## Code Examples

### Example 1: DecisionLogger Integration Points

The logger integrates at 4 points in `_call_cycle()`:

```python
# 1. Before LLM call: create decision record
decision_id = self.logger.begin_decision(
    tick=self.world.tick,
    is_emergency=False,
    urgency=self._assess_urgency(),
    prompt_length=len(observation),
)

# 2. In _stream_into_queue / _batch_into_queue: stamp actions
validated["_decision_id"] = self.logger.current_decision_id

# 3. After LLM call completes: finalize decision record
self.logger.end_decision(
    reasoning=result.reasoning,  # or "" for streaming
    actions_issued=[...],
    actions_failed=[...],
    latency_total=elapsed,
    latency_first_action=first_action_time,
    response_length=len(raw_response),
)

# 4. In _queue_consumer: log command trace
decision_id = action.pop("_decision_id", None)
if decision_id is not None and self.logger:
    self.logger.record_command_sent(decision_id, action, self.world.tick)
```

### Example 2: JSONL Output Format

```json
{"type":"decision","decision_id":0,"tick":5,"timestamp":0.501,"is_emergency":false,"urgency":"economy","reasoning":"Need to start gathering minerals...","actions_issued":[{"type":"gather","unit_id":{"team":0,"index":0},"resource_type":"minerals","target_x":5,"target_y":46}],"actions_failed":[],"latency_total_sec":1.234,"latency_first_action_sec":0.45,"prompt_length":2100,"response_length":350}
{"type":"command_sent","decision_id":0,"tick":6,"action_type":"gather","unit_index":0}
{"type":"decision","decision_id":1,"tick":42,"timestamp":5.102,"is_emergency":false,"urgency":"economy","reasoning":"Barracks is idle, produce Marine...","actions_issued":[{"type":"produce","building_id":2,"unit_type":"Marine"}],"actions_failed":[],"latency_total_sec":0.890,"latency_first_action_sec":null,"prompt_length":2400,"response_length":180}
{"type":"match_summary","match_id":"abc-123","model":"claude-sonnet-4-20250514","total_decisions":42,"total_commands_issued":187,"total_commands_failed":12,"emergency_calls":3,"invalid_action_rate":0.060,"latency_mean_sec":1.12,"latency_median_sec":0.95,"latency_p95_sec":2.34,"latency_max_sec":3.56,"duration_ticks":6000}
```

### Example 3: File Naming Convention

```python
# Output path: replays/{match_id}_{agent_name}_decisions.jsonl
# Example: replays/abc-123_llm_agent_decisions.jsonl
# The match_id links this to the .mbreplay file:
#   replays/abc-123.mbreplay  (game replay from Rust server)
#   replays/abc-123_team0_decisions.jsonl  (team 0 LLM decisions)
#   replays/abc-123_team1_decisions.jsonl  (team 1 LLM decisions)
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Log to Python `logging` module only | Structured JSONL decision logs | Phase 25 | Machine-parseable, enables automated comparison |
| No decision traceability | decision_id on every command | Phase 25 | Every server command traces to a specific LLM call |
| Game replay only (Rust .mbreplay) | Game replay + decision log (JSONL) | Phase 25 | Side-by-side model comparison possible |

**Existing infrastructure being leveraged:**
- `t0 = time.monotonic()` in `_call_cycle()` -- already computes total latency
- `first_action_time` in `_stream_into_queue()` -- already computes time-to-first-action
- `TranslationResult.reasoning` -- already extracts reasoning text
- `TranslationResult.failed` -- already tracks validation failures
- `world.match_id` -- already available from server handshake

## Open Questions

1. **Streaming mode reasoning capture**
   - What we know: In batch mode, `TranslationResult.reasoning` captures reasoning text. In streaming mode, `StreamingActionParser` doesn't separate reasoning from JSON -- it just looks for JSON objects in the stream.
   - What's unclear: Should we capture the full streamed text buffer and attempt to extract reasoning post-hoc, or accept that streaming mode has no reasoning text?
   - Recommendation: For Phase 25, store empty string for reasoning in streaming mode. The reasoning is already logged via `log.info()` in batch mode. A future enhancement could buffer the full stream text and run `_extract_actions()` on it post-hoc, but this is not required by BNCH-01.

2. **Decision log file location**
   - What we know: The .mbreplay files are saved by the Rust server to a path provided at match start. The Python agent currently doesn't write any files.
   - What's unclear: Where should the JSONL decision log be saved? The agent doesn't know where the server saves replays.
   - Recommendation: Add a `--decision-log-dir` CLI flag (default: `./decisions/`). The file is named `{match_id}_{agent_name}_decisions.jsonl`. The match_id is the link between game replay and decision log.

3. **BNCH-04 "alongside game replay" scope**
   - What we know: BNCH-04 says "match replay includes full LLM decision history alongside game replay." The game replay is a Rust binary format.
   - What's unclear: Does "alongside" mean embedded in the same file, or co-located as separate files?
   - Recommendation: Separate files linked by match_id. Embedding in .mbreplay would require Rust changes and cross-language format negotiation, which is out of scope for a Python-side instrumentation phase.

## Requirement-to-Implementation Mapping

| Requirement | Implementation | Confidence |
|-------------|---------------|------------|
| BNCH-01: Every LLM decision logged with timestamp, reasoning, actions | `DecisionRecord` dataclass written to JSONL | HIGH |
| BNCH-02: Match metrics (commands, latency distribution, invalid rate) | `MatchMetrics` accumulator, summary line in JSONL | HIGH |
| BNCH-03: Every command traceable to specific LLM call | `_decision_id` stamp on queued actions, `command_sent` log entries | HIGH |
| BNCH-04: Match replay includes LLM decision history | Separate JSONL file linked by match_id to .mbreplay | HIGH |

## Sources

### Primary (HIGH confidence)
- Direct code inspection of `agents/llm_agent.py` (1154 lines) -- existing timing, call cycle, streaming/batch paths
- Direct code inspection of `agents/action_translator.py` (686 lines) -- TranslationResult with reasoning/actions/failed
- Direct code inspection of `agents/world_model.py` (611 lines) -- match_id, tick, failed commands
- Direct code inspection of `src/replay/format.rs` -- .mbreplay binary format with postcard+zstd
- Direct code inspection of `src/replay/recorder.rs` -- server-side replay recording
- Direct code inspection of `src/server/orchestrator.rs` -- match flow, replay integration

### Secondary (MEDIUM confidence)
- Python stdlib `statistics` module documentation -- quantiles() available since Python 3.8
- Python stdlib `dataclasses.asdict()` -- handles nested dataclasses

### Tertiary (LOW confidence)
- None -- all findings verified against source code

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all stdlib, no external dependencies, verified against existing codebase
- Architecture: HIGH -- follows existing patterns (separate file per concern, dataclass types, try/except imports)
- Pitfalls: HIGH -- derived from direct code inspection of call cycle and queue consumer
- Integration points: HIGH -- exact line numbers and method signatures identified in existing code

**Research date:** 2026-02-18
**Valid until:** 2026-03-18 (stable -- no external dependencies to drift)
