# Phase 24: Call Cycle & Command Queue - Research

**Researched:** 2026-02-18
**Domain:** Python asyncio concurrency, LLM streaming API cancellation, real-time game client architecture
**Confidence:** HIGH

## Summary

Phase 24 replaces the current timer-based `_decision_loop` (sleep 0.5s, check ticks_since >= 50) with a continuous call cycle where the LLM operates perpetually: it submits batched action plans, the client drip-feeds them across ticks via a command queue, and critical events trigger interrupts that cancel stale plans and re-call the LLM.

The core architecture is an **asyncio producer-consumer pattern** with three concurrent tasks: (1) a WebSocket listener that ingests observations and detects interrupt conditions, (2) a command queue consumer that drip-feeds actions to the server each tick, and (3) an LLM call cycle that continuously renders screens, calls the LLM, and fills the queue. The interrupt system bridges all three: the listener detects critical events, signals the call cycle to cancel the in-flight LLM call, flushes the queue, and triggers re-invocation with a focused emergency prompt.

**Primary recommendation:** Build a `CommandQueue` class (deque + asyncio.Event signaling) and a `CallCycleManager` class that owns the continuous loop, interrupt detection, adaptive cadence, and streaming integration. Keep these in `agents/llm_agent.py` since they are tightly coupled to the agent's main loop. The `StreamingActionParser` already exists and feeds naturally into the queue.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| asyncio (stdlib) | Python 3.11+ | Task cancellation, Event signaling, Queue | Built-in, no dependencies; task.cancel() is the interrupt mechanism |
| anthropic | 0.79+ | Claude streaming with `.close()` abort | Already in use; `stream.close()` cancels server-side generation |
| openai | 1.x | OpenAI streaming (async generator) | Already in use; breaking the async for loop suffices |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| collections.deque | stdlib | Command queue with O(1) popleft | Queue data structure with maxlen safety |
| time.monotonic | stdlib | Timing for adaptive cadence | Already used for LLM latency measurement |
| logging | stdlib | Structured logging of cycle events | Already in use |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| deque + asyncio.Event | asyncio.Queue | asyncio.Queue adds await overhead per put/get; deque is simpler for single-consumer drip-feed where we control timing |
| asyncio.Task.cancel() | asyncio.Event flag-check | cancel() is cleaner for aborting streaming; flag requires polling at each chunk |
| Separate file for CommandQueue | Keep in llm_agent.py | CommandQueue is <50 lines, tightly coupled to agent loop; separate file is overkill |

## Architecture Patterns

### Recommended File Structure
```
agents/
  llm_agent.py          # Main agent: MoltBotsAgent, CommandQueue, CallCycleManager
  world_model.py        # (unchanged) State engine
  screen.py             # (unchanged) Screen renderer
  action_translator.py  # (unchanged) Action translation
  tests/
    test_command_queue.py    # New: queue + interrupt tests
    test_call_cycle.py       # New: cycle integration tests (optional)
```

### Pattern 1: Continuous Call Cycle with Interrupt
**What:** Three concurrent asyncio tasks cooperating via shared state and events.
**When to use:** Always -- this IS the Phase 24 architecture.

```
_ws_listener (existing, enhanced)
  |-- ingests observations, updates WorldModel
  |-- detects interrupt conditions via WorldModel triggers
  |-- sets interrupt_event when critical condition detected

_queue_consumer (new)
  |-- runs every tick (~100ms, synced to observations)
  |-- pops next action from CommandQueue
  |-- sends to server via WebSocket
  |-- signals queue_empty_event when queue drains

_call_cycle (replaces _decision_loop)
  |-- continuous loop:
  |     1. render screen from WorldModel
  |     2. call LLM (streaming or batch)
  |     3. parse actions, fill CommandQueue
  |     4. wait for queue_empty_event OR interrupt_event
  |-- on interrupt: cancel in-flight LLM task, flush queue, re-call with emergency prompt
  |-- on queue empty: immediately re-call with full screen
```

### Pattern 2: Command Queue with Priority Ordering
**What:** A deque that holds validated actions in LLM-specified order (priority = position).
**When to use:** Every LLM response populates the queue.

```python
class CommandQueue:
    def __init__(self):
        self._queue: deque[dict] = deque()
        self._empty_event = asyncio.Event()
        self._empty_event.set()  # starts empty

    def fill(self, actions: list[dict]):
        """Replace queue contents with new action plan."""
        self._queue.clear()
        self._queue.extend(actions)
        if actions:
            self._empty_event.clear()

    def pop_next(self) -> dict | None:
        """Pop the next action (highest priority = front of queue)."""
        if self._queue:
            action = self._queue.popleft()
            if not self._queue:
                self._empty_event.set()  # signal empty
            return action
        return None

    def flush(self):
        """Discard all queued actions (interrupt scenario)."""
        self._queue.clear()
        self._empty_event.set()

    async def wait_until_empty(self):
        """Block until queue drains (continuous cycle trigger)."""
        await self._empty_event.wait()

    @property
    def size(self) -> int:
        return len(self._queue)
```

### Pattern 3: LLM Call Cancellation via asyncio.Task
**What:** Wrap the LLM streaming call in an asyncio.Task, cancel it on interrupt.
**When to use:** Every interrupt scenario (CYCL-03).

```python
# In the call cycle:
llm_task = asyncio.create_task(self._stream_into_queue(screen))
try:
    # Wait for LLM to finish OR interrupt
    done, pending = await asyncio.wait(
        [llm_task, interrupt_event_task],
        return_when=asyncio.FIRST_COMPLETED,
    )
    if interrupt_event_task in done:
        # Interrupt fired -- cancel LLM call
        llm_task.cancel()
        try:
            await llm_task  # allow CancelledError to propagate
        except asyncio.CancelledError:
            pass
        self.command_queue.flush()
        # Re-call with emergency prompt
        await self._emergency_call()
except asyncio.CancelledError:
    raise  # propagate outer cancellation
```

### Pattern 4: Streaming into Queue (CYCL-07 + CMDQ-01)
**What:** Stream LLM response, parse incrementally, validate, and append to queue.
**When to use:** Every non-emergency LLM call.

```python
async def _stream_into_queue(self, screen: str):
    """Stream LLM response directly into the command queue."""
    parser = StreamingActionParser()
    actions_buffer = []

    async for chunk in self.provider.stream(self.system_prompt, screen):
        new_actions = parser.feed(chunk)
        for raw in new_actions:
            validated, reason = self.translator.validate_single(raw, self.world)
            if validated:
                actions_buffer.append(validated)
                self.command_queue.append_one(validated)  # immediately available
            else:
                self.world.record_failed_command(self.world.tick, raw, reason or "validation_failed")
```

### Pattern 5: Adaptive Cadence (CYCL-06)
**What:** Adjust decision aggressiveness based on game state.
**When to use:** Every call cycle iteration.

```python
def _assess_urgency(self) -> str:
    """Assess current game urgency level."""
    # Check for active combat (visible enemies attacking our units/buildings)
    under_attack = any(
        e.entry_type == "event" and e.data.get("event_type") in ("UnitUnderAttack", "BuildingUnderAttack")
        for e in self.world.gap_log
    )
    visible_enemies = any(
        u for u in self.world.units
        if u.unit_id.get("team") != self.world.my_team and u.alive
    )

    if under_attack:
        return "combat"     # frequent calls, smaller screens
    elif visible_enemies:
        return "alert"      # moderate frequency
    else:
        return "economy"    # sparse calls, can afford to batch more
```

### Pattern 6: Emergency Prompt (CYCL-04, CYCL-05)
**What:** Smaller, focused prompt for interrupt scenarios.
**When to use:** When interrupt fires (base attacked, key unit died, building destroyed).

The emergency prompt includes:
- Minimal header (tick, resources, supply)
- The interrupt event description
- Visible enemies only
- Available army units only
- No fog memory, no full gap log, no worker details

This is significantly smaller than a full screen (~40% of tokens) for faster LLM response.

### Anti-Patterns to Avoid
- **Polling in a tight loop for interrupts:** Use asyncio.Event, not `while True: check_flag(); await sleep(0.01)`. Event-driven is correct.
- **Sending actions faster than the server consumes them:** Server reads ONE action message per team per tick. Queue consumer must pace to ~1 action per observation.
- **Cancelling asyncio tasks without awaiting them:** Always `await` cancelled tasks to let CancelledError propagate. Unawaited cancelled tasks leak.
- **Modifying the command queue from multiple tasks simultaneously:** The queue consumer (pop) and LLM streamer (fill/append) should be the only writers. Use the GIL's protection for deque operations (single-threaded asyncio).
- **Re-using a cancelled provider stream:** After cancelling an LLM streaming task, create a fresh stream for the next call. Don't try to resume.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Async task cancellation | Custom flag-polling loop | `asyncio.Task.cancel()` + `await` | Built-in, handles all edge cases, works at any await point |
| Stream abort (Anthropic) | Breaking the async for loop only | `stream.close()` inside context manager | `close()` sends abort signal to server, saves tokens |
| Timer-based tick sync | `asyncio.sleep(0.1)` | Sync to incoming observations | Observations arrive every tick; using them as clock avoids drift |
| Concurrent task coordination | Manual flag + sleep polling | `asyncio.wait()` with FIRST_COMPLETED | Kernel-level efficiency, no busy-waiting |
| JSON streaming parse | New parser | Existing `StreamingActionParser` | Already built and tested in Phase 23 |

**Key insight:** Python's asyncio provides all the concurrency primitives needed. The architecture is event-driven (observations arrive, triggers fire, queue drains), not timer-driven. Use asyncio.Event, asyncio.Task, and asyncio.wait() -- not sleep loops.

## Common Pitfalls

### Pitfall 1: Server Only Accepts One Action Message Per Team Per Tick
**What goes wrong:** Agent sends multiple ws.send() calls during one tick, expecting all to be processed. Server reads only one per team per tick from the mpsc channel.
**Why it happens:** The `collect_commands_with_timeout()` in orchestrator.rs marks a team as `received_teams[team] = true` after the first message, then stops reading for that team.
**How to avoid:** The queue consumer must send exactly ONE action message per observation received (one message per tick). Extra messages queue in the channel buffer (size 32) and get consumed in subsequent ticks -- but this wastes actions on stale ticks.
**Warning signs:** Actions silently dropped or delayed by multiple ticks.

**IMPORTANT NUANCE:** Actually, the mpsc channel buffer means queued messages ARE consumed on subsequent ticks (the server calls recv() each tick). So sending multiple action messages quickly effectively drip-feeds them across subsequent ticks. However, the tick number in those messages will be stale (the server ignores it via `_tick`). The safer pattern is to pace sends to match observations.

### Pitfall 2: Race Between Interrupt Detection and Queue Fill
**What goes wrong:** LLM stream is filling the queue, interrupt fires, queue gets flushed, but a few more streamed actions arrive and get added after the flush.
**Why it happens:** `_stream_into_queue` and interrupt handler run concurrently.
**How to avoid:** After setting the interrupt event, cancel the LLM streaming task FIRST, await its cancellation, THEN flush the queue. Cancellation happens at the next await point in the streaming loop (the `async for chunk` yield point).
**Warning signs:** Queue contains 1-2 stale actions after an interrupt.

### Pitfall 3: Anthropic Stream Context Manager Cleanup
**What goes wrong:** Cancelling a task that's inside `async with client.messages.stream(...) as stream:` might leave the HTTP connection in a bad state.
**Why it happens:** asyncio.CancelledError propagates through the context manager's `__aexit__`.
**How to avoid:** The Anthropic SDK handles this correctly -- the context manager calls `stream.close()` on exit (including exceptional exit). The stream is designed to be cancelled. Just ensure the provider's `stream()` method uses the context manager pattern (it already does in ClaudeProvider).
**Warning signs:** HTTP connection errors on subsequent LLM calls.

### Pitfall 4: Emergency Prompt Still Too Large
**What goes wrong:** Emergency prompt tries to include full game state, negating the speed benefit.
**Why it happens:** Not properly filtering the screen for emergency scenarios.
**How to avoid:** Emergency renderer produces a FOCUSED subset: interrupt event, resources, supply, visible enemies, army units. Skip workers, fog memory, full gap log, can-afford. Target is <40% of full screen token count.
**Warning signs:** Emergency LLM response takes as long as normal response.

### Pitfall 5: Queue Drains Too Fast or Too Slow
**What goes wrong:** If queue has 10 actions and they drain in 10 ticks (1 second), the LLM is re-called every second during quiet economy. Or if the queue drains in 1 tick (all actions sent at once), the drip-feed benefit is lost.
**Why it happens:** Incorrect pacing of queue consumer.
**How to avoid:** Consumer pops ONE action per tick (per observation). A 10-action plan covers 10 ticks = 1 second. This matches the game's action rhythm. During economy, LLM plans can cover more ticks (20-30 actions = 2-3 seconds). The adaptive cadence doesn't change the drain rate -- it changes how quickly the LLM is re-called after drain.
**Warning signs:** LLM called too frequently (token waste) or too infrequently (stale plans).

### Pitfall 6: Forgotten cleanup of OrderTracker / WorldModel State
**What goes wrong:** After an interrupt flushes the queue, OrderTracker still shows units as "busy" with commands that were flushed and never executed.
**Why it happens:** OrderTracker.record() was called when actions were validated, but the actions were flushed before being sent.
**How to avoid:** Only call OrderTracker.record() when actions are actually SENT to the server (in the queue consumer), not when they're added to the queue. Alternatively, clear OrderTracker entries for units whose commands were flushed.
**Warning signs:** LLM sees units as "MOVING to (x,y)" when they're actually idle.

### Pitfall 7: Infinite Emergency Loop
**What goes wrong:** An interrupt fires (e.g., base under attack), emergency LLM call happens, but the base is still under attack next tick, so another interrupt fires immediately, creating an infinite loop of emergency calls.
**Why it happens:** Interrupt condition persists across multiple ticks.
**How to avoid:** Implement interrupt cooldown -- after an emergency call, suppress the same interrupt category for N ticks (e.g., 30 ticks = 3 seconds). Or use a "one-shot" pattern where an interrupt type is consumed once and requires a new trigger to fire again.
**Warning signs:** Rapid-fire LLM calls during combat, massive token burn.

## Code Examples

### Example 1: Queue Consumer Synced to Observations
```python
async def _queue_consumer(self, ws):
    """Drip-feed queued actions to the server, one per tick."""
    while self._running and not self.world.match_ended:
        # Wait for next observation (tick sync)
        await self._observation_received.wait()
        self._observation_received.clear()

        action = self.command_queue.pop_next()
        if action:
            msg = json.dumps({
                "type": "action",
                "tick": self.world.tick,
                "actions": [action],
            })
            await ws.send(msg)
            self.tracker.record(action, self.world.tick)
            log.debug("Queue sent action %s (remaining: %d)",
                      action["type"], self.command_queue.size)
```

### Example 2: Interrupt Detection in WS Listener
```python
async def _ws_listener(self, ws):
    """Listen for server messages, update state, detect interrupts."""
    async for raw in ws:
        msg = json.loads(raw)
        msg_type = msg.get("type")

        if msg_type == "observe":
            triggers = self.world.ingest(msg)
            self._observation_received.set()  # wake queue consumer

            # Check for interrupt conditions
            if self._should_interrupt(triggers):
                self._interrupt_event.set()

        elif msg_type == "match_end":
            # ... existing match_end handling
```

### Example 3: Interrupt Condition Detection
```python
def _should_interrupt(self, triggers: list[str]) -> bool:
    """Determine if current game state warrants an interrupt."""
    if self._interrupt_cooldown > 0:
        self._interrupt_cooldown -= 1
        return False

    # Critical events that warrant interrupt:
    # 1. Base (TownHall) under attack
    for event in self.world.events:
        et = event.get("event_type")
        if et == "BuildingUnderAttack":
            btype = event.get("data", {}).get("building_type")
            if btype == "TownHall":
                self._interrupt_cooldown = 30  # 3 second cooldown
                return True

    # 2. Key unit died (significant army loss)
    if "unit_died" in triggers:
        # Could check if it was a high-value unit
        return True

    # 3. Building destroyed
    for entry in self.world.gap_log:
        if entry.entry_type == "building_destroyed":
            if entry.data.get("team") == self.world.my_team:
                self._interrupt_cooldown = 30
                return True

    return False
```

### Example 4: Adaptive Cadence Wait
```python
async def _adaptive_wait(self):
    """Wait after queue drains before re-calling LLM, based on game urgency."""
    urgency = self._assess_urgency()

    if urgency == "combat":
        # No additional wait -- re-call immediately
        return
    elif urgency == "alert":
        # Short wait -- visible enemies but not under attack
        await asyncio.sleep(0.5)
    else:
        # Economy mode -- wait for queue to drain naturally
        # The LLM plan should cover enough ticks that we don't need to rush
        await asyncio.sleep(1.0)
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Timer-based decision loop (sleep + tick check) | Event-driven continuous cycle (observation-synced) | Phase 24 | Eliminates wasted ticks waiting for timer |
| Send all actions at once | Drip-feed via command queue | Phase 24 | Actions execute at server's tick rate, not in burst |
| No interrupt mechanism | Cancel + flush + emergency re-call | Phase 24 | Responsive to combat surprises |
| Fixed 5-second decision interval | Adaptive cadence (economy/alert/combat) | Phase 24 | Saves tokens during peace, responsive during war |
| Streaming sends each action immediately | Streaming fills queue, queue drip-feeds | Phase 24 | Decouples LLM response timing from server tick timing |

## Critical Server Constraints (Verified from Source)

These findings come from reading the Rust server source code directly:

1. **Tick rate:** 100ms per tick (10 ticks/second), set in `orchestrator.rs` line 50.
2. **Action timeout:** 5000ms default per tick (configurable via CLI `--action-timeout-ms`).
3. **One action message per team per tick:** `collect_commands_with_timeout()` reads ONE message per team, then marks that team as received.
4. **Channel buffer:** mpsc channel has buffer size 32. Messages beyond the first per tick queue in the buffer and are consumed on subsequent ticks.
5. **Tick field in action message is ignored:** Server uses `_tick` (underscore prefix = unused parameter) in `session.rs` line 310.
6. **Observations sent every tick:** After simulation, `send_observations(current_tick)` is called every iteration.
7. **Forfeit threshold:** 10 consecutive timeouts (no action within 5s) = forfeit. The queue consumer must ensure at least ONE action is sent every few ticks.

## Design Decisions for Planning

### Decision 1: Queue Consumer Pacing
**Recommendation:** One action per observation (one per tick). The queue consumer wakes when an observation arrives, pops one action, sends it. This naturally paces at the server's tick rate.

**Alternative:** Send all actions at once (current streaming behavior). This wastes the drip-feed benefit but is simpler.

**Why one-per-tick:** The LLM plans multi-second action sequences. Drip-feeding lets the server interleave these with game state updates, so each action executes in the context of the latest game state. Burst-sending means all actions execute based on the state when the LLM made its decision.

### Decision 2: Emergency Prompt Content
**Recommendation:** Build a `render_emergency()` method on ScreenRenderer that takes the interrupt event context and produces a focused prompt:
- Header (tick, resources, supply)
- Interrupt event description (what happened)
- Army units only (no workers unless base defense)
- Visible enemies
- No fog memory, no full gap log, no production details

### Decision 3: Where to Put New Code
**Recommendation:** Keep CommandQueue and call cycle logic in `llm_agent.py`. The file is 888 lines; adding ~200-250 lines for queue + cycle + interrupt logic brings it to ~1100 lines. This is manageable and avoids import complexity.

**If it grows beyond 1200 lines:** Extract CommandQueue into a separate file (agents/command_queue.py).

### Decision 4: OrderTracker Integration
**Recommendation:** Move OrderTracker.record() to the queue consumer (when actions are SENT), not when they're added to the queue. This ensures OrderTracker reflects what was actually sent to the server, not what's pending.

### Decision 5: Interrupt Categories and Cooldowns
**Recommendation:** Three interrupt categories with separate cooldowns:
- `base_attacked`: TownHall under attack (cooldown: 30 ticks = 3s)
- `unit_lost`: Key unit died (cooldown: 20 ticks = 2s)
- `building_destroyed`: Our building destroyed (cooldown: 30 ticks = 3s)

Each category tracks its own cooldown timer independently.

### Decision 6: Streaming + Queue Integration
**Recommendation:** When streaming, actions are added to the queue AS THEY ARRIVE from the LLM (not after the full response). The queue consumer can start drip-feeding before the LLM finishes responding. This gives the best latency -- the first action reaches the server as soon as the LLM generates it.

## Open Questions

1. **Should the queue consumer send empty action messages?**
   - What we know: If the queue is empty and no action is sent, the server's timeout counter increments. After 10 consecutive timeouts = forfeit.
   - What's unclear: Does the LLM always respond fast enough to keep the queue non-empty?
   - Recommendation: Send `{"type": "action", "tick": T, "actions": []}` (empty actions list) when queue is empty, to prevent timeout accumulation. Verify the server accepts empty action lists.

2. **How many actions should a typical LLM plan contain?**
   - What we know: Each action is consumed in one tick (100ms). A 10-action plan covers 1 second.
   - What's unclear: Optimal plan size for economy vs combat.
   - Recommendation: Don't constrain plan size in code. Let the LLM decide. The system prompt should guide: "Submit a plan of 5-20 actions covering the next few seconds."

3. **Should interrupts cancel queued actions or just prepend emergency actions?**
   - What we know: Requirements say "flush" the queue on interrupt (CMDQ-05).
   - What's unclear: Whether some queued actions (e.g., ongoing production) should survive an interrupt.
   - Recommendation: Full flush per requirements. The emergency re-call will generate new appropriate actions. Keeping old actions risks stale commands.

## Sources

### Primary (HIGH confidence)
- Anthropic SDK helpers.md - Streaming API, `stream.close()`, async context manager behavior
- Anthropic SDK README.md - `client.messages.stream()` async pattern, `text_stream` iterator
- Python 3.14 docs (asyncio-task.html) - Task cancellation, CancelledError, `asyncio.wait()`
- **Server source code (HIGH confidence):**
  - `src/server/orchestrator.rs` lines 50, 108, 259-297 - Tick delay (100ms), action collection (one per team per tick), timeout (5000ms)
  - `src/server/session.rs` lines 310-349 - Action handling, `_tick` unused parameter
  - `src/main.rs` lines 25-36 - CLI defaults: action_timeout_ms=5000, forfeit_threshold=10
- **Agent source code (HIGH confidence):**
  - `agents/llm_agent.py` - Current architecture, StreamingActionParser, providers, OrderTracker
  - `agents/world_model.py` - Triggers (unit_died, cp_changed, enemy_spotted), gap log, events
  - `agents/screen.py` - Current renderer, gap log formatting, UnitUnderAttack/BuildingUnderAttack events
  - `agents/action_translator.py` - validate_single() for streaming, translate() for batch

### Secondary (MEDIUM confidence)
- [Anthropic SDK Python GitHub](https://github.com/anthropics/anthropic-sdk-python) - Stream abort via `.close()`, context manager cleanup
- [Asyncio Task Cancellation Best Practices](https://superfastpython.com/asyncio-task-cancellation-best-practices/) - cancel() + await pattern
- [Python asyncio Queue docs](https://docs.python.org/3/library/asyncio-queue.html) - Queue patterns for producer-consumer

### Tertiary (LOW confidence)
- [OpenAI streaming cancel issue #2643](https://github.com/openai/openai-python/issues/2643) - OpenAI streaming cancellation is less clean than Anthropic; breaking the async for loop and letting the generator be garbage collected is the current approach

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All stdlib asyncio primitives, existing SDK methods verified via docs
- Architecture: HIGH - Patterns derived from server source code analysis and asyncio best practices
- Server constraints: HIGH - Read directly from Rust source code
- Pitfalls: HIGH - Derived from server architecture analysis (one action per tick, channel buffer)
- Emergency prompt: MEDIUM - Design is logical but untested; token savings estimate (40%) is approximate

**Research date:** 2026-02-18
**Valid until:** 2026-03-18 (stable -- all patterns use stdlib, server code unlikely to change)
