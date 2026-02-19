# Requirements: MoltBots Battleground v3.0

**Defined:** 2026-02-16
**Core Value:** Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable
**Architecture:** docs/LLM_AGENT_DESIGN.md

## v3.0 Requirements

Requirements for the LLM Game Client Architecture milestone. The Python agent becomes a game client -- it presents the game, the LLM plays the game. Every game action must originate from an LLM decision.

### Server Enrichment

- [ ] **SENR-01**: UnitSnapshot includes `activity` field describing current behavior (idle, moving, attacking, harvesting, constructing, dead)
- [ ] **SENR-02**: UnitSnapshot includes `activity_target` field with the target entity ID or position for the current activity
- [ ] **SENR-03**: Server emits UnitUnderAttack event when a unit takes damage (debounced: max once per 2 seconds per unit)
- [ ] **SENR-04**: Server emits BuildingUnderAttack event when a building takes damage (debounced: max once per 2 seconds per building) -- NOTE: Phase 19 defines event type + observation wiring; emission deferred to Phase 20 (no building damage code path exists yet)
- [ ] **SENR-05**: Observe message includes `can_afford` list showing which units, buildings, and upgrades the team can currently afford
- [ ] **SENR-06**: ProductionQueueSnapshot includes `ticks_remaining` for each item in queue
- [ ] **SENR-07**: Attack command supports entity targeting via `target_id` (unit follows and chases target while in vision)
- [ ] **SENR-08**: When an entity-targeted unit leaves vision, the attacking unit moves to last-known position then goes idle
- [ ] **SENR-09**: Server notifies agent when a unit loses its target ("lost target, now idle at position")
- [ ] **SENR-10**: Attack command supports group expansion -- `units` array of IDs expanded to individual commands server-side
- [ ] **SENR-11**: Commands support type selectors (`select: "all_marines"`, `select: "idle_workers"`) expanded to unit lists server-side

### WorldModel

- [ ] **WMOD-01**: WorldModel ingests every Observe message and maintains full game state locally
- [ ] **WMOD-02**: WorldModel tracks object permanence -- remembers enemy units/buildings that leave vision with "last seen at tick X"
- [ ] **WMOD-03**: WorldModel calculates derived income rates (minerals/sec, gas/sec) from deposit deltas across ticks
- [ ] **WMOD-04**: WorldModel tracks what changed since the last LLM call (the "gap log" -- events, state changes, new/lost entities)
- [ ] **WMOD-05**: WorldModel replaces the existing simple GameState class in the Python agent
- [ ] **WMOD-06**: WorldModel stores failed command history so the LLM sees what didn't work

### Screen Renderer

- [ ] **SCRN-01**: Screen renders current resources with income rates (minerals +X/sec, gas +X/sec, supply used/cap)
- [ ] **SCRN-02**: Screen renders the gap log -- what happened since the LLM last looked (events, combat results, completed buildings/units)
- [ ] **SCRN-03**: Screen groups units by activity and location rather than listing raw coordinates individually
- [ ] **SCRN-04**: Screen shows what the LLM can afford (units, buildings, upgrades) based on current resources and tech
- [ ] **SCRN-05**: Screen shows visible enemy units and buildings with current HP and activity
- [ ] **SCRN-06**: Screen shows fog-of-war memory separately with staleness timestamps ("last seen X seconds ago")
- [ ] **SCRN-07**: Screen shows building production progress with time remaining
- [ ] **SCRN-08**: Screen includes tick number, elapsed time, and time since last LLM call
- [ ] **SCRN-09**: Screen reports failed commands from the previous action batch

### Action Translator

- [ ] **ACTN-01**: Action Translator accepts JSON commands from LLM output and converts to server protocol
- [ ] **ACTN-02**: Group commands expand into individual unit commands (e.g., `units: [6,7,8]` becomes 3 separate commands)
- [ ] **ACTN-03**: Type selector commands expand into unit lists (e.g., `select: "all_marines"` resolves to current Marine unit IDs)
- [ ] **ACTN-04**: Commands are validated before sending (coordinates in bounds, units exist, buildings affordable)
- [ ] **ACTN-05**: Building placement finds valid position via spiral search when LLM's chosen coordinates are blocked
- [ ] **ACTN-06**: Failed actions are reported back to WorldModel for display in next screen
- [ ] **ACTN-07**: LLM can output reasoning text before JSON actions -- parser extracts JSON array from anywhere in response
- [ ] **ACTN-08**: Action Translator never makes game decisions -- no target selection, no auto-retry, no semantic location resolution

### Command Queue

- [ ] **CMDQ-01**: LLM submits a batch of actions (a "plan") covering multiple seconds of game time
- [ ] **CMDQ-02**: Client holds the queue and drip-feeds actions to server across ticks (server sees actions every tick)
- [ ] **CMDQ-03**: Actions at the top of the queue execute first -- LLM expresses priority through ordering
- [ ] **CMDQ-04**: When queue empties, the LLM is immediately re-called with updated state
- [ ] **CMDQ-05**: Queue is flushed when an interrupt fires (stale actions based on old state are discarded)

### Call Cycle

- [ ] **CYCL-01**: LLM operates on a continuous call cycle -- as soon as one response completes, next call begins with updated state
- [ ] **CYCL-02**: Interrupt system detects critical state changes (base attacked, key unit died, building destroyed)
- [ ] **CYCL-03**: On interrupt, current LLM API call is cancelled (saves tokens, reduces stale-plan risk)
- [ ] **CYCL-04**: On interrupt, remaining queued actions are flushed and LLM is re-called with focused emergency prompt
- [ ] **CYCL-05**: Emergency prompts are smaller than full screens for faster response
- [ ] **CYCL-06**: Adaptive cadence -- call frequency adjusts based on game state (sparse during economy, frequent during combat)
- [ ] **CYCL-07**: Call cycle supports streaming responses -- actions parsed and queued as they arrive from the LLM

### Benchmarking

- [ ] **BNCH-01**: Every LLM decision is logged with timestamp, reasoning text, and actions issued
- [ ] **BNCH-02**: Metrics tracked per match: total commands issued, response latency distribution, invalid action rate
- [ ] **BNCH-03**: Every command is traceable to a specific LLM call (decision ID)
- [ ] **BNCH-04**: Match replay includes full LLM decision history alongside game replay

### Server Balance

- [ ] **SBAL-01**: Unit time-to-kill (TTK) tuned for LLM reaction times (5-10 seconds, not 1-3 seconds)
- [ ] **SBAL-02**: Unit movement speed moderate enough for LLM to intercept and reposition (2s reaction gap is punishing but not fatal)
- [ ] **SBAL-03**: Building HP high enough to prevent instant-kill rushes before LLM can respond

## Out of Scope

| Feature | Reason |
|---------|--------|
| Coded automation (auto-retreat, auto-produce, auto-gather) | Violates "LLM is the player" philosophy |
| Doctrine / stance system | Coded client behavior, even if LLM-configured |
| Semantic location resolution ("attack enemy base") | LLM must specify coordinates |
| Client-side threat prioritization | LLM decides targets |
| Sub-agent orchestration | Developer's choice, not a platform feature |
| Multi-race support | Single race keeps balance manageable |
| Air units | Ground-only for AI simplicity |
| Cloud deployment | Local only for now |
| Bronze league intent-based API | Deferred -- LLM uses Gold-tier commands |
| Multi-language SDKs | Deferred -- Python only |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| SENR-01 | Phase 19 | Complete |
| SENR-02 | Phase 19 | Complete |
| SENR-03 | Phase 19 | Complete |
| SENR-04 | Phase 19 | Complete |
| SENR-05 | Phase 19 | Complete |
| SENR-06 | Phase 19 | Complete |
| SENR-07 | Phase 20 | Complete |
| SENR-08 | Phase 20 | Complete |
| SENR-09 | Phase 20 | Complete |
| SENR-10 | Phase 20 | Complete |
| SENR-11 | Phase 20 | Complete |
| WMOD-01 | Phase 21 | Complete |
| WMOD-02 | Phase 21 | Complete |
| WMOD-03 | Phase 21 | Complete |
| WMOD-04 | Phase 21 | Complete |
| WMOD-05 | Phase 21 | Complete |
| WMOD-06 | Phase 21 | Complete |
| SCRN-01 | Phase 22 | Complete |
| SCRN-02 | Phase 22 | Complete |
| SCRN-03 | Phase 22 | Complete |
| SCRN-04 | Phase 22 | Complete |
| SCRN-05 | Phase 22 | Complete |
| SCRN-06 | Phase 22 | Complete |
| SCRN-07 | Phase 22 | Complete |
| SCRN-08 | Phase 22 | Complete |
| SCRN-09 | Phase 22 | Complete |
| ACTN-01 | Phase 23 | Complete |
| ACTN-02 | Phase 23 | Complete |
| ACTN-03 | Phase 23 | Complete |
| ACTN-04 | Phase 23 | Complete |
| ACTN-05 | Phase 23 | Complete |
| ACTN-06 | Phase 23 | Complete |
| ACTN-07 | Phase 23 | Complete |
| ACTN-08 | Phase 23 | Complete |
| CMDQ-01 | Phase 24 | Complete |
| CMDQ-02 | Phase 24 | Complete |
| CMDQ-03 | Phase 24 | Complete |
| CMDQ-04 | Phase 24 | Complete |
| CMDQ-05 | Phase 24 | Complete |
| CYCL-01 | Phase 24 | Complete |
| CYCL-02 | Phase 24 | Complete |
| CYCL-03 | Phase 24 | Complete |
| CYCL-04 | Phase 24 | Complete |
| CYCL-05 | Phase 24 | Complete |
| CYCL-06 | Phase 24 | Complete |
| CYCL-07 | Phase 24 | Complete |
| BNCH-01 | Phase 25 | Complete |
| BNCH-02 | Phase 25 | Complete |
| BNCH-03 | Phase 25 | Complete |
| BNCH-04 | Phase 25 | Complete |
| SBAL-01 | Phase 20 | Complete |
| SBAL-02 | Phase 20 | Complete |
| SBAL-03 | Phase 20 | Complete |

**Coverage:**
- v3.0 requirements: 53 total
- Mapped to phases: 53
- Unmapped: 0

---
*Requirements defined: 2026-02-16*
*Last updated: 2026-02-19 -- All 53 requirements marked Complete (v3.0 milestone)*
