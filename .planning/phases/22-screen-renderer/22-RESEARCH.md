# Phase 22: Screen Renderer - Research

**Researched:** 2026-02-17
**Domain:** Python text rendering for LLM game client, state presentation, token-efficient game screen formatting
**Confidence:** HIGH

## Summary

Phase 22 replaces the existing `format_observation()` function (~130 lines in `agents/llm_agent.py`) with a dedicated Screen Renderer class in a new file (`agents/screen.py`). The Screen Renderer transforms the WorldModel into the text the LLM sees -- its "monitor." It runs every time the LLM is called and produces a structured, human-readable text screen matching the format specified in `docs/LLM_AGENT_DESIGN.md` Section 4.

The existing `format_observation()` already does basic rendering (resources, unit lists split by idle/busy, buildings, production queues, enemies, macro alerts) but is missing 7 of the 9 SCRN requirements: no income rates, no gap log, no unit grouping by activity/location, no fog-of-war display, no production time remaining, no elapsed time/timing info, no failed command display. Only SCRN-04 (can_afford -- partially, via macro alerts) and SCRN-05 (visible enemies -- partial) are covered.

**Primary recommendation:** Create `agents/screen.py` with a `ScreenRenderer` class that takes a `WorldModel` and `OrderTracker`, calls `consume_gap_log()` and `consume_failed_commands()`, and returns a formatted string. Replace the `format_observation()` call site in `_make_decision()` to use the new renderer. Remove the old `format_observation()` function. No external libraries needed -- pure Python string formatting.

## Standard Stack

### Core
| Library | Status | Used For | Notes |
|---------|--------|----------|-------|
| Python 3.12+ | existing | Runtime | Already used for agent |
| textwrap (stdlib) | optional | Line wrapping if needed | Probably not needed for structured screen |

### Supporting
No new dependencies. The Screen Renderer is pure text formatting logic operating on WorldModel data types already defined in `agents/world_model.py`.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Plain string concatenation | Jinja2 templates | Templates add dependency, harder to debug, slower. Plain strings are fine for ~50-100 line output. |
| Manual formatting | Rich library | Rich is for terminal display, not LLM consumption. LLM needs plain text. |
| Single render function | Class with methods | Class allows testing individual sections independently. **Recommended.** |

## What Exists Today

### Current format_observation() (to be replaced)

**File:** `/Users/peteramadon/programming/games/moltBattle/agents/llm_agent.py` (lines 362-490)

The current function is ~130 lines and produces output like:
```
Tick 500 | Minerals:250 Gas:50 Supply:12/20

>>> NEEDS YOUR ORDERS:
  [6] Marine (50,48) HP 60/60 - MOVING to (87,48)

BUSY (auto, do NOT re-command):
  [0] Worker (5,44) - HARVESTING minerals (auto)

MY BUILDINGS:
  [id=0] TownHall (8,48) READY HP 1500/1500

PRODUCTION:
  building 0 (TownHall): IDLE - can produce!

VISIBLE ENEMIES:
  [5] Marine (82,50) HP 60/60
ENEMY BUILDINGS:
  [id=1] TownHall (87,48) HP 1500/1500

!!! MACRO ALERTS !!!
  -> TownHall[0] is IDLE - produce something!
```

**What it covers:**
- Resources (minerals, gas, supply) -- but NO income rates (SCRN-01 partial)
- Units split into "NEEDS ORDERS" vs "BUSY" -- but NOT grouped by activity/location (SCRN-03 missing)
- Buildings with construction progress -- but NO time remaining (SCRN-07 partial)
- Production queues with active/idle status -- but NO time remaining (SCRN-07 partial)
- Visible enemies with HP -- but NO activity (SCRN-05 partial)
- Events (last 5 only, just event_type) -- NOT the gap log (SCRN-02 missing)
- Macro alerts (idle production, supply block, floating minerals) -- decision logic that belongs in the renderer

**What it does NOT cover:**
- SCRN-01: Income rates (+X/sec)
- SCRN-02: Gap log (what happened since last look)
- SCRN-03: Unit grouping by activity and location
- SCRN-06: Fog-of-war memory with staleness timestamps
- SCRN-07: Production time remaining ("~7s left")
- SCRN-08: Tick number + elapsed time + time since last LLM call
- SCRN-09: Failed commands from previous batch

### WorldModel Data Available (from Phase 21)

The Screen Renderer has access to everything via the WorldModel:

| Data | WorldModel Attribute | Used By Requirement |
|------|---------------------|---------------------|
| Current resources | `minerals`, `gas`, `supply_used`, `supply_cap` | SCRN-01 |
| Income rates | `minerals_per_sec`, `gas_per_sec` | SCRN-01 |
| Gap log | `consume_gap_log()` -> `list[GapEntry]` | SCRN-02 |
| My units (with activity) | `units` (filtered by team, `UnitState.activity`) | SCRN-03 |
| Can afford list | `can_afford: list[str]` | SCRN-04 |
| Enemy units (with HP, activity) | `units` (filtered by enemy team) | SCRN-05 |
| Fog-of-war memory | `get_fog_entries()` -> `list[tuple[str, FogEntry]]` | SCRN-06 |
| Buildings + production queues | `buildings`, `production_queues` (with `ticks_remaining`) | SCRN-07 |
| Tick + timing | `tick`, `last_decision_tick` | SCRN-08 |
| Failed commands | `consume_failed_commands()` -> `list[FailedCommand]` | SCRN-09 |

### OrderTracker Data Available

The `OrderTracker` (in `llm_agent.py`) provides:
- `get_status(unit_index, unit_type)` -> string like "HARVESTING minerals (auto)", "MOVING to (50,48)", "IDLE"
- `is_busy_worker(unit_index)` -> bool

**Key question:** With Phase 19's `activity` field on UnitState, do we still need OrderTracker for the screen?

**Answer:** Yes, but less. The server's `activity` field reflects what the server sees the unit doing. OrderTracker reflects what the LLM *commanded*. They can diverge:
- LLM commands "move to (50,48)" but unit hasn't started yet -> server says "idle", tracker says "MOVING to (50,48)"
- Worker is auto-harvesting -> server says "harvesting", tracker says "HARVESTING minerals (auto)"

For Phase 22, the renderer should primarily use the server's `activity` field (from UnitState) for grouping, but can fall back to OrderTracker for the "what was commanded" context. The design doc says the Screen Renderer "does not decide what's important" -- it should show the server-reported activity.

## Architecture

### File Layout

```
agents/
├── llm_agent.py       # MoltBotsAgent class, LLM providers, action parsing (MODIFY: use ScreenRenderer)
├── world_model.py     # WorldModel class + enriched data types (READ ONLY)
├── screen.py          # NEW: ScreenRenderer class
└── (future phases)
    └── translator.py  # Phase 23: Action Translator
```

### ScreenRenderer Class Design

```python
class ScreenRenderer:
    """Transforms WorldModel state into LLM-readable text screen."""

    def render(self, world: WorldModel, tracker: OrderTracker) -> str:
        """Produce the full screen text for the LLM.

        This method consumes the gap log and failed commands (consume-and-reset).
        Must be called exactly once per LLM call.
        """
        # Consume accumulated data (resets for next cycle)
        gap_entries = world.consume_gap_log()
        failed_cmds = world.consume_failed_commands()

        sections = []
        sections.append(self._render_header(world))
        sections.append(self._render_resources(world))

        if gap_entries:
            sections.append(self._render_gap_log(world, gap_entries))

        sections.append(self._render_my_units(world, tracker))
        sections.append(self._render_my_buildings(world))
        sections.append(self._render_can_afford(world))
        sections.append(self._render_enemies(world))

        fog_entries = world.get_fog_entries()
        if fog_entries:
            sections.append(self._render_fog_memory(world, fog_entries))

        if failed_cmds:
            sections.append(self._render_failed_commands(failed_cmds))

        sections.append(self._render_footer())

        return "\n\n".join(s for s in sections if s)
```

### Target Output Format

From `docs/LLM_AGENT_DESIGN.md` Section 4, the target screen format is:

```
=== MOLTBOTS (Tick 3405 | 05:40 elapsed | 1.8s since last look) ===

RESOURCES: Minerals 420 (+45/sec) | Gas 150 (+12/sec) | Supply 18/20

WHAT HAPPENED SINCE LAST LOOK:
  - Barracks[2] finished producing Marine -> Marine[10] spawned at (14,48)
  - Marine[7] dealt 45 damage to EnemyBarracks[2] (now 355/800 HP)
  - Marine[8] killed by EnemyTurret[3]
  - 2 enemy Workers spotted at (86,46) moving north

YOUR UNITS:
  Workers (6):
    [0-4] harvesting minerals | [5] harvesting gas
  Army (4):
    [6] Marine at (85,47) -- attacking EnemyBarracks[2]
    [7] Marine at (85,48) -- attacking EnemyBarracks[2]
    [9] Marine at (84,49) -- attacking EnemyBarracks[2]
    [10] Marine at (14,48) -- idle, just produced

YOUR BUILDINGS:
  TownHall[0] at (8,48) -- producing Worker (80%, ~2s left)
  Barracks[2] at (14,50) -- idle
  Barracks[3] at (14,46) -- producing Marine (30%, ~7s left)
  SupplyDepot[4] at (12,44)

CAN AFFORD: Marine (50m), Worker (50m), SupplyDepot (100m), Scout (75m)

VISIBLE ENEMIES:
  EnemyBarracks[2] at (85,48) -- 355/800 HP, taking fire from 3 Marines
  EnemyTurret[3] at (84,44) -- 200/200 HP
  EnemyTownHall[1] at (87,48) -- 1500/1500 HP
  2 enemy Workers at (86,46)

ENEMY MEMORY (fog of war):
  6 enemy Marines -- last seen at (82,50), tick 3200 (~20s ago)
```

### Integration Point

In `llm_agent.py` `_make_decision()` method (line 808):
```python
# BEFORE:
observation = format_observation(self.world, self.tracker)

# AFTER:
observation = self.renderer.render(self.world, self.tracker)
```

The `MoltBotsAgent.__init__()` creates the renderer:
```python
self.renderer = ScreenRenderer()
```

## Requirement-by-Requirement Analysis

### SCRN-01: Resources with Income Rates

**What:** `RESOURCES: Minerals 420 (+45/sec) | Gas 150 (+12/sec) | Supply 18/20`

**Data source:** `world.minerals`, `world.gas`, `world.supply_used`, `world.supply_cap`, `world.minerals_per_sec`, `world.gas_per_sec`

**Format:** Show rates as `+X/sec` (or `-X/sec` if net negative after spending). Round to nearest integer for readability.

**Edge case:** At tick 0, income rates are 0.0 (no history yet). Show `+0/sec` rather than omitting.

**Complexity:** Low. Simple string formatting.

### SCRN-02: Gap Log

**What:** `WHAT HAPPENED SINCE LAST LOOK:` section showing events since last LLM call.

**Data source:** `world.consume_gap_log()` returns `list[GapEntry]` where each has `tick`, `entry_type`, `data`.

**Entry types and how to render them:**
| entry_type | Render As |
|------------|-----------|
| `event` (unit_died) | "Your/Enemy Marine[X] was killed" |
| `event` (unit_produced) | "Marine[X] produced at building[Y]" |
| `event` (building_complete) | "Barracks[X] construction complete" |
| `event` (building_destroyed) | "Enemy TownHall[X] destroyed" |
| `event` (unit_under_attack) | "Your Marine[X] is under attack!" |
| `event` (building_under_attack) | "Your TownHall[X] is under attack!" |
| `event` (target_lost) | "Marine[X] lost target, now idle" |
| `event` (upgrade_complete) | "WeaponLv1 research complete" |
| `event` (objective_captured) | "Control point X captured by Team Y" |
| `unit_spawned` | "New [mine/enemy] Marine appeared at (X,Y)" |
| `unit_died` | "[Our/Enemy] Marine[X] died" |
| `unit_fogged` | "Enemy Marine[X] left vision (last seen at X,Y)" |
| `unit_returned` | "Enemy Marine[X] re-sighted" |
| `building_started` | "Building construction started: Barracks" |
| `building_completed` | "Building complete: Barracks[X]" |
| `building_destroyed` | "Building destroyed: [X]" |
| `cp_changed` | "Control point X: Team Y -> Team Z" |
| `command_failed` | Handled separately under SCRN-09 |

**Key design choice:** The gap log contains BOTH server events forwarded as `entry_type="event"` AND WorldModel-derived state transitions (unit_spawned, unit_fogged, etc.). Some overlap exists -- e.g., the server emits a `unit_died` event AND the WorldModel detects `unit_died` via state diff. The renderer should **deduplicate** or **prefer gap log state transitions** over raw server events, since state transitions are higher quality (they come from diffing, not just event forwarding).

**Recommended approach:** Filter `event` entries that duplicate state transitions. For example, if the gap log has both an `event` with `event_type=unit_died` and a `unit_died` state transition for the same entity, show only the state transition (it has cleaner data). Alternatively, skip rendering raw `event` entries entirely and only render state transitions -- but this would lose events like `unit_under_attack` and `target_lost` that have no state-transition equivalent.

**Best approach:** Render state transitions (unit_spawned, unit_died, unit_fogged, unit_returned, building_started, building_completed, building_destroyed, cp_changed) from the gap log. Also render select server events that have no state-transition equivalent: `unit_under_attack`, `building_under_attack`, `target_lost`, `upgrade_complete`. Skip server events that duplicate state transitions (`unit_died`, `unit_produced`, `building_complete`, `building_destroyed`).

**Complexity:** Medium. Many entry types, need per-type formatting logic.

### SCRN-03: Units Grouped by Activity and Location

**What:** Instead of listing every unit individually, group them.

**Data source:** `UnitState.activity` (from Phase 19: "idle", "moving", "attacking", "harvesting", "constructing", "dead") plus `UnitState.x`, `UnitState.y` for proximity.

**Grouping strategy:**
1. **Primary group by role:** Workers vs Army (combat units)
2. **Within workers, group by activity:** harvesting minerals, harvesting gas, constructing, idle
3. **Within army, group by activity:** attacking (+ who), moving (+ where), idle
4. **Within each activity group, cluster by proximity:** units within ~5 tiles of each other can be grouped as "at (~X,Y)"
5. **Compact notation for similar units:** `[0-4] harvesting minerals` when 5 workers do the same thing

**Example output:**
```
YOUR UNITS:
  Workers (6):
    [0-4] harvesting minerals | [5] harvesting gas
  Army (5):
    [6,7,9] Marine at (~85,48) -- attacking EnemyBarracks[2]
    [10] Marine at (14,48) -- idle
    [11] Scout at (60,48) -- moving to (87,48)
```

**Implementation:**
- Group units by `(unit_type_category, activity)` first
- Within each group, cluster by spatial proximity (simple: average position, merge units within radius)
- Format with compact index notation where possible (`[0-4]` for consecutive, `[6,7,9]` for non-consecutive)

**Complexity:** Medium. The grouping/clustering logic is the most algorithmically interesting part.

### SCRN-04: Can Afford Display

**What:** `CAN AFFORD: Marine (50m), Worker (50m), SupplyDepot (100m)`

**Data source:** `world.can_afford: list[str]` -- already computed by the server in Phase 19.

**Format:** List each affordable item with its cost. The `can_afford` list from the server contains just names (e.g., `["Marine", "Worker", "SupplyDepot"]`). The renderer needs a cost lookup table to show prices.

**Cost table (from build_system_prompt in llm_agent.py):**
| Item | Cost |
|------|------|
| Worker | 50m 1sup |
| Marine | 50m 1sup |
| Scout | 50m+25g 1sup |
| Marauder | 100m+25g 2sup |
| Firebat | 75m+50g 2sup |
| Tank | 150m+50g 3sup |
| Disruptor | 100m+100g 2sup |
| Sniper | 75m+75g 2sup |
| TownHall | 400m |
| Barracks | 150m |
| Armory | 200m+50g |
| TechLab | 200m+100g |
| Refinery | 75m |
| SupplyDepot | 100m |
| Turret | 100m |
| Watchtower | 75m |

**Complexity:** Low. Lookup table + simple formatting.

### SCRN-05: Visible Enemies with HP and Activity

**What:** Show enemy units and buildings currently visible, with their HP and what they're doing.

**Data source:** `world.units` (filtered by enemy team, alive), `world.buildings` (filtered by enemy team). UnitState has `activity` from Phase 19.

**Format:**
```
VISIBLE ENEMIES:
  Marine[5] at (82,50) HP 45/60 -- attacking
  Marine[6] at (82,51) HP 60/60 -- moving
  TownHall[1] at (87,48) HP 1500/1500
  Barracks[3] at (85,50) HP 600/800 -- constructing 45%
```

**Grouping:** Similar to SCRN-03, enemy units of the same type doing the same thing in the same area could be grouped. E.g., "3 enemy Marines at (~82,50) -- attacking". But individual listing is clearer for targeting. **Recommendation:** Group enemy units of the same type at similar locations with the same activity. List individual units when there are few (<4), group when many.

**Complexity:** Low-Medium. Reuses grouping logic from SCRN-03.

### SCRN-06: Fog-of-War Memory with Staleness

**What:** Show remembered enemies that left vision, with timestamps.

**Data source:** `world.get_fog_entries()` returns `list[tuple[str, FogEntry]]` sorted by `last_seen_tick` (most recent first).

**Format:**
```
ENEMY MEMORY (fog of war):
  6 Marines -- last seen at (~82,50), ~20s ago
  TownHall[1] at (87,48) -- last seen at tick 2800, ~60s ago
```

**Staleness calculation:** `(world.tick - entry.last_seen_tick) / 10` = seconds since last seen (10 ticks/sec).

**Grouping:** Group fog entries by entity type and proximity, same as visible enemies.

**Display threshold:** All fog entries should be shown. The design doc says no filtering. But very stale entries (>120s) could be annotated as "possibly outdated."

**Complexity:** Low. Simple iteration with time calculation.

### SCRN-07: Building Production with Time Remaining

**What:** Show buildings with production queue status and time remaining.

**Data source:** `world.buildings` (my team), `world.production_queues` (with `ticks_remaining` from Phase 19).

**Format:**
```
YOUR BUILDINGS:
  TownHall[0] at (8,48) -- producing Worker (80%, ~2s left)
  Barracks[2] at (14,50) -- idle
  Barracks[3] at (14,46) -- producing Marine (30%, ~7s left)
  SupplyDepot[4] at (12,44)
```

**Time remaining conversion:** `ticks_remaining / 10` = seconds. Round to nearest second.

**Construction progress:** For buildings under construction, show: `"constructing (X%)"`. No ticks_remaining for construction -- only production queues have it.

**Which buildings to show production for:** TownHall, Barracks, Armory, TechLab (production buildings). SupplyDepot, Refinery, Turret, Watchtower just show status (ready or constructing).

**Complexity:** Low. Join buildings with their production queues.

### SCRN-08: Tick Number, Elapsed Time, Time Since Last LLM Call

**What:** Header line with timing context.

**Data source:** `world.tick`, `world.last_decision_tick`

**Calculations:**
- Elapsed time: `world.tick / 10` = seconds since match start. Format as `MM:SS`.
- Time since last LLM call: `(world.tick - world.last_decision_tick) / 10` = seconds. Format as `X.Xs`.

**Format:** `=== MOLTBOTS (Tick 3405 | 05:40 elapsed | 1.8s since last look) ===`

**Edge case:** First call: `last_decision_tick` is 0. Show "first look" or "N/A" instead of a misleading number.

**Complexity:** Low. Simple arithmetic and formatting.

### SCRN-09: Failed Commands from Previous Batch

**What:** Show what commands failed, so the LLM doesn't repeat mistakes.

**Data source:** `world.consume_failed_commands()` returns `list[FailedCommand]` where each has `tick`, `command`, `reason`.

**Format:**
```
FAILED COMMANDS (last batch):
  - produce Marine at building 5: "validation_failed"
  - move unit[99] to (50,50): "validation_failed"
  - server error: "unit_not_found"
```

**Rendering logic:** Extract the action type and key params from the `command` dict, pair with the `reason`.

**Complexity:** Low. Simple formatting of dict contents.

## Patterns

### Pattern 1: Section-Based Rendering

Each SCRN requirement maps to one or two render methods. The main `render()` method composes them:

```python
def render(self, world, tracker):
    sections = []
    sections.append(self._render_header(world))        # SCRN-08
    sections.append(self._render_resources(world))      # SCRN-01
    sections.append(self._render_gap_log(...))           # SCRN-02
    sections.append(self._render_my_units(...))          # SCRN-03
    sections.append(self._render_my_buildings(world))    # SCRN-07
    sections.append(self._render_can_afford(world))      # SCRN-04
    sections.append(self._render_enemies(world))         # SCRN-05
    sections.append(self._render_fog_memory(world))      # SCRN-06
    sections.append(self._render_failed_commands(...))   # SCRN-09
    return "\n\n".join(s for s in sections if s)
```

This is clean, testable, and each section can be verified independently.

### Pattern 2: Unit Grouping Algorithm

```python
def _group_units(self, units: list[UnitState], proximity_radius: int = 5):
    """Group units by (type, activity) then cluster by proximity."""
    groups = defaultdict(list)
    for u in units:
        key = (u.unit_type, u.activity)
        groups[key].append(u)

    result = []
    for (utype, activity), units_in_group in groups.items():
        clusters = self._cluster_by_proximity(units_in_group, proximity_radius)
        for cluster in clusters:
            result.append({
                "unit_type": utype,
                "activity": activity,
                "units": cluster,
                "center": self._centroid(cluster),
            })
    return result
```

### Pattern 3: Consume-on-Render

The Screen Renderer consumes gap log and failed commands at render time. This means:
- `render()` must be called exactly once per LLM call
- The data is consumed (cleared) after rendering -- next call gets fresh data
- If `render()` is called twice without an intervening LLM call, the second render sees empty gap log

This is the correct pattern per the WorldModel design (Phase 21 research, "Pattern 3: Consume-and-Reset").

### Pattern 4: Compact Index Notation

For displaying unit indices compactly:
```python
def _format_indices(self, indices: list[int]) -> str:
    """Format [0,1,2,3,5] as '[0-3,5]'"""
    if not indices:
        return "[]"
    indices = sorted(indices)
    ranges = []
    start = indices[0]
    end = start
    for i in indices[1:]:
        if i == end + 1:
            end = i
        else:
            ranges.append(f"{start}-{end}" if end > start else str(start))
            start = end = i
    ranges.append(f"{start}-{end}" if end > start else str(start))
    return f"[{','.join(ranges)}]"
```

## Anti-Patterns to Avoid

1. **Don't make strategic decisions in the renderer.** The current `format_observation()` has "MACRO ALERTS" that tell the LLM what to do ("produce something!", "build SupplyDepot!"). The Screen Renderer should present information, not advice. Alerts like "idle production" are fine to show as facts ("Barracks[2] -- idle") but not as commands ("produce something!"). The system prompt handles strategic guidance.

2. **Don't filter information based on importance.** The design doc is explicit: "Does not: Decide what's important. Shows everything visible, organized for readability." Show all visible enemies, all fog memory, all gap log entries. Let the LLM decide what matters.

3. **Don't include the response format instruction in the screen.** The current `format_observation()` ends with `"JSON array only. Prioritize: produce > build > army movement. If nothing to do, respond with []"`. This is system prompt material, not screen content. The screen should only show game state.

4. **Don't embed coordinate-specific strategic info.** The current system prompt has team-specific coordinates ("YOUR TownHall at (8,48)"). The screen should derive these from WorldModel data, not hardcode them. The system prompt can still contain general strategy.

5. **Don't over-optimize for token count at the cost of clarity.** A slightly longer, well-organized screen is better than a compressed screen the LLM misreads. The design doc prioritizes readability. That said, avoid redundancy -- don't show the same unit in multiple sections.

## Common Pitfalls

### Pitfall 1: Gap Log Deduplication

**What goes wrong:** The gap log contains both server events (`entry_type="event"`) and WorldModel state transitions (`entry_type="unit_died"`, etc.). If both are rendered, the LLM sees "Marine[8] killed" twice.

**Why it happens:** WorldModel forwards ALL server events to the gap log AND generates its own state transitions via diffing. Both can describe the same real-world event.

**How to avoid:** When rendering the gap log, categorize entries:
- State transitions (unit_spawned, unit_died, unit_fogged, unit_returned, building_started, building_completed, building_destroyed, cp_changed): Always render these -- they are the canonical representation.
- Server events (entry_type="event"): Only render event types that have NO corresponding state transition. Specifically: `unit_under_attack`, `building_under_attack`, `target_lost`, `upgrade_complete`, `worker_reassigned`, `mineral_patch_depleted`. Skip: `unit_died`, `unit_produced`, `building_complete`, `building_destroyed`, `objective_captured`, `objective_neutralized`.

**Warning signs:** The LLM mentions the same event twice in its reasoning.

### Pitfall 2: Gap Log Ordering

**What goes wrong:** Gap log entries from many ticks are mixed together. The LLM sees a confusing jumble.

**Why it happens:** Gap log entries have tick timestamps but aren't organized by narrative flow.

**How to avoid:** Sort gap log entries by tick (chronological). Within the same tick, order by importance: combat events > production events > movement events. Or simply render in tick order, which naturally reads as a chronological narrative.

### Pitfall 3: Unit Grouping Edge Cases

**What goes wrong:** A worker commanded to "move" shows activity="moving" but OrderTracker says "BUILDING Barracks". Grouping by server activity puts it in "moving" when it's conceptually building.

**Why it happens:** There's a brief transition period between command and server activity update. The server updates activity every tick, but the command may take a tick to process.

**How to avoid:** For the screen, prefer the server's `activity` field as the source of truth. It reflects what the unit is actually doing. The OrderTracker's status is useful as additional context but should not override server-reported activity for grouping purposes.

### Pitfall 4: Empty Sections Cluttering the Screen

**What goes wrong:** The screen shows "ENEMY MEMORY (fog of war):" with nothing underneath, or "FAILED COMMANDS:" with no failures.

**Why it happens:** Not all sections have content every render.

**How to avoid:** Only render a section if it has content. The `render()` method should skip empty sections: `if fog_entries:` before rendering fog section, `if failed_cmds:` before rendering failed commands, etc.

### Pitfall 5: Token Cost of Long Screens

**What goes wrong:** With many units, buildings, fog entries, and a long gap log, the screen becomes 200+ lines and costs significant tokens.

**Why it happens:** Mid-to-late game with large armies and lots of activity.

**How to avoid:** For Phase 22, don't add token budgets or truncation -- show everything, per the design doc. Future phases (adaptive cadence) may add different detail levels. However, be aware that grouping (SCRN-03) is the primary token-saving mechanism. "5 Marines at (~82,50) attacking" is much cheaper than listing 5 individual lines.

### Pitfall 6: Timing Calculation Before First Decision

**What goes wrong:** `time_since_last_look = (tick - last_decision_tick) / 10` gives a huge number on the first call because `last_decision_tick` starts at 0.

**Why it happens:** No LLM call has happened yet, so `last_decision_tick` is the default value.

**How to avoid:** Check `if world.last_decision_tick == 0: show "first look"` instead of calculating the delta.

## Code Examples

### Example: Header Rendering (SCRN-08)

```python
def _render_header(self, world: WorldModel) -> str:
    elapsed_sec = world.tick / 10.0
    minutes = int(elapsed_sec) // 60
    seconds = int(elapsed_sec) % 60

    if world.last_decision_tick == 0:
        since_last = "first look"
    else:
        since_last_sec = (world.tick - world.last_decision_tick) / 10.0
        since_last = f"{since_last_sec:.1f}s since last look"

    return f"=== MOLTBOTS (Tick {world.tick} | {minutes:02d}:{seconds:02d} elapsed | {since_last}) ==="
```

### Example: Resource Line (SCRN-01)

```python
def _render_resources(self, world: WorldModel) -> str:
    m_rate = f"+{world.minerals_per_sec:.0f}" if world.minerals_per_sec >= 0 else f"{world.minerals_per_sec:.0f}"
    g_rate = f"+{world.gas_per_sec:.0f}" if world.gas_per_sec >= 0 else f"{world.gas_per_sec:.0f}"
    return f"RESOURCES: Minerals {world.minerals} ({m_rate}/sec) | Gas {world.gas} ({g_rate}/sec) | Supply {world.supply_used}/{world.supply_cap}"
```

### Example: Fog Memory (SCRN-06)

```python
def _render_fog_memory(self, world: WorldModel, entries: list[tuple[str, FogEntry]]) -> str:
    lines = ["ENEMY MEMORY (fog of war):"]
    for key, entry in entries:
        staleness_sec = (world.tick - entry.last_seen_tick) / 10.0
        if staleness_sec < 60:
            age_str = f"~{staleness_sec:.0f}s ago"
        else:
            age_str = f"~{staleness_sec / 60:.1f}min ago"

        d = entry.data
        if entry.entity_type == "unit":
            lines.append(f"  {d.get('unit_type', '?')} at ({d.get('x')},{d.get('y')}) -- last seen {age_str}")
        else:
            lines.append(f"  {d.get('building_type', '?')}[{key.split(':')[1]}] at ({d.get('x')},{d.get('y')}) -- last seen {age_str}")

    return "\n".join(lines)
```

### Example: Compact Index Formatting

```python
def _format_indices(self, indices: list[int]) -> str:
    """Format [0,1,2,3,5] as '[0-3,5]'."""
    if not indices:
        return "[]"
    indices = sorted(indices)
    ranges = []
    start = end = indices[0]
    for i in indices[1:]:
        if i == end + 1:
            end = i
        else:
            ranges.append(f"{start}-{end}" if end > start else str(start))
            start = end = i
    ranges.append(f"{start}-{end}" if end > start else str(start))
    return f"[{','.join(ranges)}]"
```

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Template engine | Custom string template parser | Plain f-strings and `"\n".join()` | The output is simple enough that f-strings are cleaner than any template system. No loops-within-templates needed. |
| JSON pretty-printer for failed commands | Custom dict-to-string formatter | Extract key fields, format manually | Failed commands should show the action type and key params, not raw JSON. A human-readable summary is better. |

**Key insight:** The Screen Renderer is fundamentally string concatenation with per-section logic. No framework or library adds value here. The complexity is in the data transformation (grouping, gap log dedup), not in the text generation.

## Suggested Plan Decomposition

### Plan 22-01: Core ScreenRenderer + Header/Resources/Buildings (SCRN-01, SCRN-07, SCRN-08)

Create `agents/screen.py` with the `ScreenRenderer` class skeleton. Implement the header (tick, elapsed time, time since last look), resource line (with income rates), and building section (with production progress and time remaining). Wire into `llm_agent.py` replacing `format_observation()`.

**Files:** NEW `agents/screen.py`, MODIFY `agents/llm_agent.py`
**Scope:** ~120 lines new, ~20 lines modified
**Covers:** SCRN-01, SCRN-07, SCRN-08

### Plan 22-02: Gap Log + Failed Commands (SCRN-02, SCRN-09)

Implement gap log rendering with entry-type formatting, deduplication of server events vs state transitions, and chronological ordering. Implement failed command rendering.

**Files:** MODIFY `agents/screen.py`
**Scope:** ~80 lines
**Covers:** SCRN-02, SCRN-09

### Plan 22-03: Unit Grouping + Enemies + Fog Memory + Can Afford (SCRN-03, SCRN-04, SCRN-05, SCRN-06)

Implement unit grouping by activity and location with compact index notation. Implement visible enemy display with HP/activity. Implement fog-of-war memory with staleness timestamps. Implement can-afford display.

**Files:** MODIFY `agents/screen.py`
**Scope:** ~150 lines
**Covers:** SCRN-03, SCRN-04, SCRN-05, SCRN-06

## Dependencies

### What Phase 22 Depends On

- **Phase 21 (COMPLETE):** WorldModel with fog_memory, gap_log, income rates, failed commands, consume-and-reset methods. All data is available.
- **Phase 19 (COMPLETE):** Server enrichments (activity on UnitState, ticks_remaining on ProductionQueueState, can_afford list). Already stored in WorldModel.

### What Depends on Phase 22

- **Phase 23 (Action Translator):** Independent of Screen Renderer. Both depend on Phase 21.
- **Phase 24 (Call Cycle):** Uses the Screen Renderer to build the LLM prompt. May need a "compact" or "emergency" rendering mode for interrupt prompts (CYCL-05). Phase 22 should build a full render; Phase 24 can add a compact mode later.

## Open Questions

1. **Should the Screen Renderer remove the "MACRO ALERTS" section?**
   - The current `format_observation()` has macro alerts ("TownHall is IDLE - produce something!"). These are strategic advice, which violates "does not decide what's important."
   - **Recommendation:** Remove macro alerts from the screen. The facts are already visible (building shown as "idle" in production section). The system prompt provides strategic guidance.
   - **Confidence:** HIGH -- supported by design doc philosophy.

2. **Should the renderer use server `activity` or OrderTracker for unit grouping?**
   - **Recommendation:** Use server `activity` from UnitState. It reflects reality. OrderTracker reflects intent, which may be stale. Show OrderTracker context for idle units that were recently commanded (e.g., "idle (was: MOVING to X,Y)") only if it adds value. For Phase 22, stick with server activity.
   - **Confidence:** HIGH.

3. **What about the system prompt -- does it change in Phase 22?**
   - The current `build_system_prompt()` contains both game rules and the observation format description. Phase 22 changes the observation format. The system prompt's "OBSERVATION FORMAT" section should be updated to match the new screen format.
   - **Recommendation:** Update the system prompt to describe the new screen sections. Remove the old "NEEDS YOUR ORDERS"/"BUSY" format description.
   - **Confidence:** HIGH -- the system prompt describes what the LLM will see, and Phase 22 changes what it sees.

4. **Should the cost lookup table for CAN AFFORD be hardcoded or derived from server data?**
   - The server's `can_afford` list only contains names, not costs. The renderer needs costs for display.
   - **Recommendation:** Hardcode the cost table in `screen.py`. The costs are game constants defined in the Rust server. They change rarely and are already hardcoded in the system prompt.
   - **Confidence:** HIGH.

5. **How should the renderer handle the unit-type-category split (Workers vs Army)?**
   - **Recommendation:** Workers are any unit with `unit_type == "Worker"`. All others are army. This matches the existing split in `format_observation()`.
   - **Confidence:** HIGH.

## Files Requiring Modification

| File | Changes | Scope |
|------|---------|-------|
| `agents/screen.py` | **NEW FILE.** ScreenRenderer class with per-section render methods, unit grouping, gap log formatting, fog memory display | Large -- 300-400 lines |
| `agents/llm_agent.py` | Import ScreenRenderer, create in `__init__`, replace `format_observation()` call in `_make_decision()`, remove old `format_observation()` function, update system prompt observation format description | Medium -- ~50 lines changed |

## References

- Architecture spec: `docs/LLM_AGENT_DESIGN.md` (Section 4 -- The Screen Format)
- Requirements: `.planning/REQUIREMENTS.md` (SCRN-01 through SCRN-09)
- WorldModel: `agents/world_model.py` (all data types and consume methods)
- Current renderer: `agents/llm_agent.py` (format_observation, lines 362-490)
- Phase 21 research: `.planning/phases/21-worldmodel/21-RESEARCH.md`
- Phase 21 summaries: `.planning/phases/21-worldmodel/21-01-SUMMARY.md` through `21-03-SUMMARY.md`

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- no libraries needed, pure Python string formatting
- Architecture: HIGH -- design doc Section 4 provides exact target format; WorldModel provides all data
- Pitfalls: HIGH -- based on direct code analysis of existing format_observation() and WorldModel
- Requirements mapping: HIGH -- all 9 SCRN requirements mapped to specific WorldModel data sources

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (stable -- no external dependencies to go stale)
