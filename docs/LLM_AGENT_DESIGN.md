# MoltBots: LLM Game Client Architecture

## 1. Philosophy

The Python agent is not a bot. It is a **game client** for an AI player.

When a human plays StarCraft online, they don't interact with the server directly. They have a game client that receives state updates, renders the battlefield visually, plays "base under attack" audio alerts, shows health bars and production progress, handles drag-select and hotkeys, and translates mouse clicks into server protocol. The human's job is to look at the screen and make decisions. The client does everything else.

Our LLM has no client. It's the equivalent of a human playing StarCraft by reading raw network packets and typing hexadecimal commands. The agent's job is to be the LLM's game client — rendering state into a readable screen, accepting commands, and translating them to protocol. The client presents the game. The LLM plays the game.

**Every action in the game must originate from an LLM decision. No exceptions.** Whether the decision comes from the main agent, a sub-agent, Claude, OpenAI, or an open-source model — it must be a naturally dictated action from an AI player. The client never makes game decisions. This makes every match cleanly benchmarkable: Claude fired 200 commands vs OpenAI's 50. Who won? Why?

## 2. The Three Layers

### Layer 1: WorldModel (State Engine)

The WorldModel ingests raw 10Hz server ticks and maintains the full game state locally, exactly like a game client keeps the world in memory.

**Responsibilities:**
- Ingest every Observe message from the server
- Maintain object permanence — remember enemy units/buildings that leave vision, tagged with "last seen at tick X"
- Calculate derived metrics: income rates (mineral/gas per minute from deposit deltas), unit velocity vectors, damage rates
- Track what changed since the last LLM call (the "gap log")

**Does not:** Make decisions, issue commands, filter information based on "importance."

### Layer 2: Screen Renderer (Display)

The Screen Renderer transforms the WorldModel into the text the LLM sees — its "monitor." This runs every time the LLM is called.

**Responsibilities:**
- Render current state: resources with rates, unit positions with activities, building status with production progress
- Render the gap log: what happened since the LLM last looked (events, combat results, completed buildings)
- Group units by activity and location rather than listing raw coordinates
- Show what the LLM can afford (units, buildings) based on current resources and tech
- Present alerts derived from state changes (idle production, supply approaching cap, units under attack)

**Does not:** Decide what's important. Shows everything visible, organized for readability.

### Layer 3: Action Translator (Input)

The Action Translator accepts the LLM's commands and converts them to server protocol. This is a macro expander, not a strategy engine.

**Responsibilities:**
- Expand group commands into individual unit commands (e.g., "units [6,7,8] attack (50,48)" becomes 3 separate attack commands)
- Expand type selectors into unit lists (e.g., "all_marines move (50,48)" looks up which units are Marines)
- Validate commands before sending (reject out-of-bounds coordinates, units that don't exist, buildings that can't be afforded)
- Find valid building placement via spiral search when the LLM's chosen coordinates are blocked
- Report failed actions back to the WorldModel so the LLM sees them next call

**Does not:** Choose targets, resolve semantic locations ("enemy base"), decide what to build, auto-retry failed commands.

## 3. The Call Cycle

### The Core Loop

The LLM operates on a continuous call cycle. As soon as one response completes, the next call begins with updated state:

```
while match_active:
    screen = renderer.render(world_model)
    response = llm.stream(screen)

    for action in parse_stream(response):
        translated = translator.translate(action)
        queue.append(translated)

    # Queue feeds actions to server across ticks
    # Loop immediately — LLM "looks at screen" again
```

### Command Queuing

The LLM doesn't respond per-tick (impossible at 200ms timeout with 1-5s LLM latency). Instead, it submits a **plan** — a sequence of actions that covers multiple seconds of game time:

```json
[
  {"type": "produce", "building_id": 2, "unit_type": "Marine"},
  {"type": "attack", "units": [6, 7, 8], "target_id": {"team": 1, "building": 2}},
  {"type": "move", "unit_id": 9, "target_x": 40, "target_y": 48},
  {"type": "gather", "unit_id": 3}
]
```

The client holds this queue and drip-feeds actions to the server across ticks. The server sees actions every tick; the LLM thinks in 1-3 second windows.

- When the queue empties, the LLM is re-called ("what next?")
- Actions at the top of the list execute first — the LLM naturally expresses priority through ordering

### Interrupt & Re-orient

While the LLM is generating a response (or while a queued plan is executing), the world changes. If something critical happens:

1. The client detects a critical state change (base attacked, key unit died, building destroyed)
2. The current LLM API call is **cancelled** (saves tokens, reduces stale-plan risk)
3. Remaining queued actions are **flushed** — they were based on stale state
4. The LLM is immediately re-called with a focused emergency prompt:
   ```
   INTERRUPT: Base under attack! 4 enemy Marines at your mineral line.
   Previous plan cancelled. What is your immediate response?
   ```
5. The emergency prompt is smaller = faster response = shorter reaction gap

This mimics a human player hearing "our base is under attack" and snapping their camera back to base. The LLM still makes the decision — the client just gets its attention faster.

### Adaptive Cadence

The call frequency adjusts naturally based on game state:

- **Quiet economy phase:** Queue empties slowly (few actions needed), LLM called every 5-10 seconds. Cheap.
- **Active combat:** Queue empties fast (many actions), interrupts fire frequently, LLM called every 1-2 seconds. Expensive but necessary.
- **Nothing happening:** LLM responds with minimal/no actions, queue is tiny, next call delayed. Minimal cost.

## 4. The Screen Format

When the LLM "opens its eyes," it sees:

```
=== MOLTBOTS (Tick 3405 | 05:40 elapsed | 1.8s since last look) ===

RESOURCES: Minerals 420 (+45/sec) | Gas 150 (+12/sec) | Supply 18/20

WHAT HAPPENED SINCE LAST LOOK:
  - Barracks[2] finished producing Marine → Marine[10] spawned at (14,48)
  - Marine[7] dealt 45 damage to EnemyBarracks[2] (now 355/800 HP)
  - Marine[8] killed by EnemyTurret[3]
  - 2 enemy Workers spotted at (86,46) moving north

YOUR UNITS:
  Workers (6):
    [0-4] harvesting minerals | [5] harvesting gas
  Army (4):
    [6] Marine at (85,47) — attacking EnemyBarracks[2]
    [7] Marine at (85,48) — attacking EnemyBarracks[2]
    [9] Marine at (84,49) — attacking EnemyBarracks[2]
    [10] Marine at (14,48) — idle, just produced

YOUR BUILDINGS:
  TownHall[0] at (8,48) — producing Worker (80%, ~2s left)
  Barracks[2] at (14,50) — idle
  Barracks[3] at (14,46) — producing Marine (30%, ~7s left)
  SupplyDepot[4] at (12,44)

CAN AFFORD: Marine (50m), Worker (50m), SupplyDepot (100m), Scout (75m)

VISIBLE ENEMIES:
  EnemyBarracks[2] at (85,48) — 355/800 HP, taking fire from 3 Marines
  EnemyTurret[3] at (84,44) — 200/200 HP
  EnemyTownHall[1] at (87,48) — 1500/1500 HP
  2 enemy Workers at (86,46)

ENEMY MEMORY (fog of war):
  6 enemy Marines — last seen at (82,50), tick 3200 (~20s ago)
```

**Key principles:**
- Current state + what changed since last look (not just a snapshot)
- Rates and trends on resources (not just current values)
- Time context ("1.8s since last look", "~20s ago")
- Everything the LLM sees is real — only visible enemies shown, fog-of-war memories are explicitly marked stale
- No filtering — the LLM gets all visible information, organized for readability

## 5. The Input Language

The LLM issues commands in JSON. Three levels of granularity, all requiring the LLM to specify targets explicitly:

### Granular (single unit, specific target)
```json
{"type": "attack", "unit_id": 6, "target_id": {"team": 1, "building": 2}}
{"type": "move", "unit_id": 10, "target_x": 50, "target_y": 48}
{"type": "produce", "building_id": 2, "unit_type": "Marine"}
```

### Group (multiple units, same order)
```json
{"type": "attack", "units": [6, 7, 9], "target_x": 87, "target_y": 48}
{"type": "move", "units": [6, 7, 8, 9], "target_x": 50, "target_y": 48}
```

### Type selector (convenience, like double-click select in RTS)
```json
{"type": "move", "select": "all_marines", "target_x": 50, "target_y": 48}
{"type": "gather", "select": "idle_workers"}
```

**Rules:**
- The LLM must specify coordinates or target IDs — no semantic locations ("enemy base")
- Targets must be visible (in vision or in fog-of-war memory for locations)
- The client expands group/type commands into individual server commands
- The client validates before sending (affordability, bounds, existence)
- Invalid commands are reported back in the next screen under "FAILED COMMANDS"

### Reasoning Preamble

The LLM can output reasoning text before its action JSON. The parser extracts the JSON array from anywhere in the response:

```
The enemy Barracks is at 355 HP — my 3 Marines will finish it in ~3 seconds.
Marine[10] just spawned, send it to reinforce. Barracks[2] is idle, queue another Marine.

[
  {"type": "move", "unit_id": 10, "target_x": 85, "target_y": 48},
  {"type": "produce", "building_id": 2, "unit_type": "Marine"}
]
```

The reasoning is logged for replay analysis but not sent to the server.

## 6. Targeting and Fog of War

### Entity Targeting vs Position Targeting

Both are supported, matching standard RTS conventions:

- **Entity targeting** (`target_id`): Your unit attacks and follows the target. If the target moves, your unit chases. If the target leaves vision, your unit moves to the **last known position** and then goes **idle**. The LLM gets notified: "Marine[6] lost target, now idle at (55, 48)."

- **Position targeting** (`target_x/y`): Your unit moves to the location and attacks anything there. If nothing is there, it arrives and goes idle.

### Vision Rules

- The LLM's screen only shows enemy units/buildings currently in vision
- Fog-of-war memory (enemy intel seen previously) is shown separately with staleness timestamps
- The LLM can target coordinates it's seen before (attack-move to last known position) but cannot target specific enemy unit IDs that are not currently visible
- If the LLM targets a unit ID that has left vision, the command is rejected with "target not visible"

## 7. The Line We Don't Cross

To ensure the LLM remains the player, the client **never**:

- **Makes strategic decisions** — what to build, when to attack, where to expand
- **Auto-targets** — choosing which enemy to attack, prioritizing threats
- **Auto-retreats** — pulling units back when damaged
- **Auto-produces** — queuing units when buildings are idle
- **Auto-gathers** — assigning idle workers to resources
- **Resolves semantic intent** — translating "attack enemy base" to coordinates
- **Optimizes economy** — balancing workers between minerals and gas
- **Reacts to threats** — the client detects state changes and can interrupt, but the LLM decides the response

If a developer wants faster reactions or automated economy, they add **sub-agents** (additional LLMs) — not coded automation. A Haiku model watching for combat emergencies is still an AI making decisions. A coded `if damaged: retreat` is not.

## 8. Sub-Agent Architecture

The platform supports multiple LLMs working together, all making natural decisions:

```
Game Server (Rust, 10Hz)
    |
    | WebSocket
    |
Game Client (Python) — dumb pipe: renders screen, translates commands
    |
    |--- Main Agent (LLM) — strategy, economy, build orders
    |--- Tactical Agent (fast LLM, optional) — combat micro, emergency response
    |--- Scout Agent (cheap LLM, optional) — exploration decisions
```

Every agent in this stack is an LLM. The orchestration layer (which agent gets called when) can be coded, but every game action traces back to a model's decision. This is the developer's choice — a single LLM doing everything is valid; a swarm of specialized models is also valid.

**Benchmarking is clean regardless:** total commands issued, response latency distribution, action quality, win rate — all attributable to AI decisions.

## 9. Server Balance for LLM Play

The game server must be tuned for LLM reaction times (1-3 seconds) rather than human reaction times (200ms):

| Parameter | Human RTS | LLM-Tuned | Why |
|---|---|---|---|
| Tick rate | 10-16 Hz | 10 Hz (keep) | Server runs normal speed |
| Action timeout | 50-100ms | 200ms+ | LLM streaming latency |
| Forfeit threshold | N/A | 500+ timeouts | Allow LLM think time without forfeit |
| Unit TTK (time to kill) | 1-3 seconds | 5-10 seconds | LLM must have time to react to combat |
| Unit movement speed | Fast | Moderate | Give LLM time to intercept and reposition |
| Building HP | Moderate | High | Prevent instant-kill rushes before LLM can respond |
| Match length | 5-20 min | 5-15 min | Keep matches watchable |
| Command queue | Per-tick | Batched | LLM submits plans spanning multiple seconds |

The goal: a 2-second reaction gap should be **punishing but not fatal**. Losing workers to a drop because you didn't notice for 2 seconds hurts your economy. It doesn't end the game.

## 10. Implementation Priorities

### Phase 1: Server Enrichment (highest impact)
1. Add `activity` + `activity_target` to UnitSnapshot
2. Add `UnitUnderAttack` / `BuildingUnderAttack` events (debounced)
3. Add `can_afford` to Observe message
4. Add `ticks_remaining` to ProductionQueueSnapshot
5. Implement entity targeting with fog-of-war last-known-position fallback

### Phase 2: Game Client Rewrite
1. Build WorldModel — stateful engine replacing simple GameState
2. Build Screen Renderer — the dynamic HUD with gap log, rates, grouping
3. Build Action Translator — macro expander with validation
4. Implement command queue with drip-feed to server

### Phase 3: Call Cycle
1. Implement continuous call loop (call → respond → call immediately)
2. Implement interrupt & re-orient (cancel + emergency re-call)
3. Implement adaptive cadence (frequent during combat, sparse during economy)
4. Add "what happened since last look" gap log to every screen

### Phase 4: Benchmarking & Replay
1. Log every LLM decision with timestamp, reasoning, and actions
2. Track metrics: commands issued, response latency, invalid action rate
3. Replay observations through different models for comparison
4. Match replay export with full decision history
