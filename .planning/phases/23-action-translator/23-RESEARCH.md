# Phase 23: Action Translator - Research

**Researched:** 2026-02-17
**Domain:** LLM output parsing, command expansion/validation, building placement heuristics (Python, game client layer)
**Confidence:** HIGH

## Summary

Phase 23 builds Layer 3 of the three-layer LLM game client architecture: the Action Translator. It sits between the LLM's raw text output and the WebSocket server protocol. The LLM outputs reasoning text followed by a JSON action array; the Action Translator extracts the JSON, expands group/type-selector commands into individual server commands, validates each command against WorldModel state, applies spiral-search placement for blocked buildings, and sends valid commands to the server. Invalid commands are reported back to WorldModel so the ScreenRenderer can show them on the next LLM call.

The codebase already has significant infrastructure to build on. `llm_agent.py` has `StreamingActionParser` (streaming JSON extraction), `parse_llm_response()` (batch JSON extraction with regex fallback), and `validate_action()` (basic type/range checking). The server-side (`orchestrator.rs`) already handles `expand_group_commands()` and `resolve_type_selector()` for group/type-selector expansion. The key insight is that the server already does group expansion (Phase 20-03), but the Action Translator should ALSO do it client-side so the LLM can use convenient group syntax, and the client can validate individual commands before sending them. The server expansion is a fallback.

**Primary recommendation:** Create a new `agents/action_translator.py` module containing the `ActionTranslator` class. Refactor existing parsing and validation logic out of `llm_agent.py` into this new module. The translator must be a pure function layer with no game-decision logic (ACTN-08).

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| Python stdlib `json` | 3.x | JSON parsing | Already used; no external deps needed |
| Python stdlib `re` | 3.x | Regex for extracting JSON from mixed text | Already used in `parse_llm_response()` |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `dataclasses` | stdlib | Structured return types (TranslatedResult) | For typed return values from translate() |
| `logging` | stdlib | Debug/warning logging | Already used via `log` in llm_agent.py |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| stdlib `json` | `orjson` | Faster but adds a dependency; not needed at LLM output parsing scale |
| Manual spiral search | External spatial library | Overkill for simple grid spiral; hand-written is fine and standard for RTS games |

No new dependencies needed. The Action Translator is pure Python with stdlib only.

## Architecture Patterns

### Recommended Project Structure
```
agents/
├── world_model.py         # Layer 1 (existing, Phase 21)
├── screen.py              # Layer 2 (existing, Phase 22)
├── action_translator.py   # Layer 3 (NEW, Phase 23)  <-- this file
└── llm_agent.py           # Orchestrator (refactored to use ActionTranslator)
```

### Pattern 1: Pure Translation Layer (No Game Decisions)
**What:** ActionTranslator is a stateless translation function -- it transforms LLM output into server commands using WorldModel as read-only context for validation. It never chooses targets, retries commands, or resolves semantic locations like "my base" or "enemy base."
**When to use:** Always. This is a hard constraint (ACTN-08).
**Key insight from codebase:** The system prompt in `build_system_prompt()` already tells the LLM exact coordinates (e.g., "YOUR TEAM: 0 | TownHall at (8,48)"). The LLM is responsible for all decisions including coordinate choices. The translator only validates and translates.

### Pattern 2: Extract-Expand-Validate-Send Pipeline
**What:** Four-stage pipeline for processing LLM output.
**Stages:**
1. **Extract**: Parse LLM text output, separate reasoning text from JSON actions array
2. **Expand**: Convert group commands (`units: [6,7,8]`) and type selectors (`select: "all_marines"`) into individual unit commands
3. **Validate**: Check each individual command (unit exists, coordinates in bounds, building affordable, building_id exists)
4. **Send**: Valid commands go to server; invalid ones go to `world.record_failed_command()`

**Key design decision:** Expansion happens client-side using WorldModel state, not server-side. The server also expands (Phase 20-03 fallback), but client-side expansion allows client-side validation of each individual command.

### Pattern 3: Spiral Search for Building Placement (ACTN-05)
**What:** When the LLM requests a building at coordinates that are blocked, spiral outward from the requested position to find the nearest valid placement. This is NOT a game decision -- it's mechanical position adjustment, like snapping to grid in an RTS GUI.
**When to use:** Only for `build` commands where the requested position fails placement validation.
**Algorithm:**
```python
def spiral_search(center_x, center_y, footprint_w, footprint_h, world, max_radius=10):
    """Spiral outward from center to find valid building placement."""
    for radius in range(1, max_radius + 1):
        for dx in range(-radius, radius + 1):
            for dy in range(-radius, radius + 1):
                if abs(dx) != radius and abs(dy) != radius:
                    continue  # Only check perimeter of current radius
                x, y = center_x + dx, center_y + dy
                if is_valid_placement(x, y, footprint_w, footprint_h, world):
                    return (x, y)
    return None  # No valid position found within max_radius
```
**Validation for placement:**
- Position + footprint within map bounds (0..95 for 96x96 map)
- No overlap with existing buildings (check WorldModel.buildings footprints)
- Note: Cannot check server's exact `is_walkable()` grid, so use building overlap + bounds as proxy

### Pattern 4: Reasoning Text Extraction (ACTN-07)
**What:** LLMs naturally want to "think out loud" before outputting JSON. The parser must handle text like:
```
I should build more marines since I have idle barracks. Let me also send my army forward.

[{"type": "produce", "building_id": 2, "unit_type": "Marine"}, ...]
```
**Implementation:** The existing `parse_llm_response()` already does this with `re.search(r"\[.*\]", text, re.DOTALL)`. For streaming, `StreamingActionParser` ignores all text before the first `[`. The reasoning text can be extracted as everything before the JSON array.

### Anti-Patterns to Avoid
- **Auto-targeting:** Never pick an attack target for the LLM. If the LLM says "attack" without a valid target_id, reject the command.
- **Semantic location resolution:** Never translate "enemy base" or "near my TownHall" into coordinates. The LLM must provide coordinates.
- **Auto-retry on failure:** Never re-issue a failed command with modified parameters. Record the failure and let the LLM see it on the next screen.
- **Implicit command generation:** Never generate commands the LLM didn't explicitly request (e.g., don't auto-queue workers even if TownHall is idle).

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| JSON extraction from mixed text | Complex regex parser | Existing `StreamingActionParser` + `re.search()` fallback | Already tested and handles edge cases (escaped strings, nested objects) |
| Group command expansion | Custom expansion logic | Mirror server's `expand_group_commands()` pattern from orchestrator.rs | Server-side pattern is proven correct; client-side should match exactly |
| Type selector resolution | Custom matching | Mirror server's `resolve_type_selector()` selectors | Must match exactly: `all_marines`, `all_workers`, `idle_workers`, `idle_army`, `all_army`, etc. |
| Building cost lookup | Query server | Hardcoded cost table (already exists in screen.py as `COST_TABLE`) | Game constants; change rarely; keeps client self-contained |

**Key insight:** The server already handles group expansion and type selector resolution (orchestrator.rs lines 1260-1348). The client should mirror this logic exactly for client-side validation, but the server's expansion is the authority for actual game state.

## Common Pitfalls

### Pitfall 1: Server vs Client Validation Mismatch
**What goes wrong:** Client validates with WorldModel state that may be 1-2 ticks stale. Client rejects a command that the server would accept, or accepts one the server rejects.
**Why it happens:** WorldModel is updated from Observe messages, which have fog-of-war filtering and slight tick delay.
**How to avoid:** Client-side validation should be conservative: reject clearly invalid commands (dead units, out-of-bounds) but not micromanage edge cases. The server is the authority. Use `record_failed_command()` for server errors too (already wired in `_ws_listener`).
**Warning signs:** Commands that were valid when the LLM decided but invalid by the time they reach the server (e.g., unit died in between).

### Pitfall 2: Type Selector Mismatch with Server
**What goes wrong:** Client resolves `all_marines` to a different set of unit IDs than the server would.
**Why it happens:** Server uses ECS Alive/MovementTarget/AttackTarget components; client uses WorldModel snapshot.
**How to avoid:** For type selectors, expand client-side and send individual commands to the server. Don't send the type selector command to the server (it works, but the client can't validate individual results). Match the server's selector strings exactly: `all_marines`, `all_workers`, `all_marauders`, `all_tanks`, `all_firebats`, `all_scouts`, `all_disruptors`, `all_snipers`, `idle_workers`, `idle_army`, `all_army`.
**Warning signs:** LLM uses a selector string not in the above list.

### Pitfall 3: Spiral Search Making Game Decisions
**What goes wrong:** Spiral search always finds a valid position, even if it's far from where the LLM intended (e.g., on the other side of the map). This silently changes the LLM's intent.
**How to avoid:** Cap spiral search radius (10 tiles max). If no valid position is found within radius, report the build command as failed rather than placing it somewhere unexpected. The LLM will see the failure and pick a new position.
**Warning signs:** Buildings appearing in unexpected locations; LLM confused about where buildings went.

### Pitfall 4: Breaking Streaming with Heavy Validation
**What goes wrong:** Action Translator adds validation overhead to each streamed action, introducing latency and breaking the streaming advantage.
**Why it happens:** Validation queries WorldModel for every command, which is fine for 5-10 commands but could be slow if expanded type selectors produce 20+ individual commands.
**How to avoid:** Keep validation lightweight. Use set lookups for unit existence (pre-build a set of alive unit indices at start of translation). Building existence is O(n) over buildings list but n is small (<20).
**Warning signs:** First-action latency significantly higher with validation than without.

### Pitfall 5: Affordability Check Double-Counting
**What goes wrong:** If the LLM issues two "produce Marine" commands, the first is affordable but the second requires the minerals that the first will spend. Client-side validation doesn't track running resource balance.
**Why it happens:** WorldModel.minerals reflects the current state, not the state after previous commands in the same batch are applied.
**How to avoid:** Track a running resource balance during batch validation. Deduct costs as commands pass validation within the same batch. This is a simple accumulator pattern, not a full simulation.
**Warning signs:** Second/third produce commands fail on the server despite passing client validation.

### Pitfall 6: Building Footprint Data Mismatch
**What goes wrong:** Client uses wrong footprint sizes for placement validation, causing either false positives (allow overlap) or false negatives (reject valid placements).
**Why it happens:** Footprint sizes are defined in `data/balance.ron` and used by the server. Client needs to know these too.
**How to avoid:** Hardcode building footprints in the action translator (same as cost table in screen.py). Footprints from balance.ron: TownHall (3x3), Barracks (3x2), Armory (3x2), TechLab (3x2), Refinery (2x2), Turret (2x2), SupplyDepot (2x2), Watchtower (2x2).
**Warning signs:** Buildings that the server accepts but client rejects, or vice versa.

## Code Examples

Verified patterns from the existing codebase:

### Existing Parse Pattern (batch, from llm_agent.py)
```python
# Source: agents/llm_agent.py lines 484-524
def parse_llm_response(text, my_team, valid_indices, on_reject=None):
    text = text.strip()
    text = re.sub(r"^```(?:json)?\s*", "", text)
    text = re.sub(r"\s*```$", "", text)
    text = text.strip()

    actions = None
    try:
        parsed = json.loads(text)
        if isinstance(parsed, list):
            actions = parsed
    except json.JSONDecodeError:
        pass

    if actions is None:
        match = re.search(r"\[.*\]", text, re.DOTALL)
        if match:
            try:
                actions = json.loads(match.group())
            except json.JSONDecodeError:
                pass

    if not actions or not isinstance(actions, list):
        return []

    validated = []
    for action in actions:
        v = validate_action(action, my_team, valid_indices)
        if v:
            validated.append(v)
        elif on_reject is not None:
            on_reject(action)
    return validated
```

### Server Group Expansion Pattern (from orchestrator.rs)
```rust
// Source: src/server/orchestrator.rs lines 1260-1316
fn expand_group_commands(actions: &[UnitAction], team: u8, world: &mut World) -> Vec<UnitAction> {
    let mut expanded = Vec::new();
    for action in actions {
        match action {
            UnitAction::GroupMove { units, target_x, target_y } => {
                for uid in units {
                    expanded.push(UnitAction::Move { unit_id: *uid, target_x: *target_x, target_y: *target_y });
                }
            }
            // ... similar for GroupAttack, GroupHold, GroupGather, GroupAttackBuilding
            UnitAction::TypeSelectorMove { select, target_x, target_y } => {
                for uid in resolve_type_selector(select, team, world) {
                    expanded.push(UnitAction::Move { unit_id: uid, target_x: *target_x, target_y: *target_y });
                }
            }
            // ... similar for TypeSelectorAttack, TypeSelectorHold, TypeSelectorAttackBuilding
            other => expanded.push(other.clone()),
        }
    }
    expanded
}
```

### Type Selector Strings (from orchestrator.rs)
```rust
// Source: src/server/orchestrator.rs lines 1320-1348
// Valid selectors (must match exactly in Python client):
// "all_marines", "all_workers", "all_marauders", "all_tanks",
// "all_firebats", "all_scouts", "all_disruptors", "all_snipers",
// "idle_workers", "idle_army", "all_army"
```

### Building Footprint Data (from balance.ron)
```python
# Source: data/balance.ron -- hardcode in action_translator.py
BUILDING_FOOTPRINTS = {
    "TownHall": (3, 3),
    "Barracks": (3, 2),
    "Armory": (3, 2),
    "TechLab": (3, 2),
    "Refinery": (2, 2),
    "Turret": (2, 2),
    "SupplyDepot": (2, 2),
    "Watchtower": (2, 2),
}
```

### Building Cost Data (already in screen.py)
```python
# Source: agents/screen.py lines 31-48
COST_TABLE = {
    "Worker": "50m", "Marine": "50m", "Scout": "50m+25g",
    "Marauder": "100m+25g", "Firebat": "75m+50g", "Tank": "150m+50g",
    "Disruptor": "100m+100g", "Sniper": "75m+75g",
    "TownHall": "400m", "Barracks": "150m", "Armory": "200m+50g",
    "TechLab": "200m+100g", "Refinery": "75m", "SupplyDepot": "100m",
    "Turret": "100m", "Watchtower": "75m",
}
```

### Proposed ActionTranslator Interface
```python
@dataclass
class TranslationResult:
    """Result of translating LLM output to server commands."""
    reasoning: str              # Extracted reasoning text (before JSON)
    actions: list[dict]         # Valid server-ready action dicts
    failed: list[tuple[dict, str]]  # (raw_command, reason) pairs

class ActionTranslator:
    """Layer 3: Translates LLM JSON output to validated server commands."""

    def translate(self, llm_output: str, world: WorldModel) -> TranslationResult:
        """Parse, expand, validate, and return server-ready commands."""
        # 1. Extract: separate reasoning from JSON
        reasoning, raw_actions = self._extract_actions(llm_output)
        # 2. Expand: group/type-selector -> individual commands
        expanded = self._expand_commands(raw_actions, world)
        # 3. Validate: check each command against world state
        valid, failed = self._validate_commands(expanded, world)
        return TranslationResult(reasoning=reasoning, actions=valid, failed=failed)
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `parse_llm_response()` inline in llm_agent.py | Separate `ActionTranslator` class | Phase 23 (now) | Clean separation, testable, extensible |
| No group command client expansion | Client-side expansion + validation | Phase 23 (now) | Client validates individual commands before sending |
| No building placement adjustment | Spiral search fallback | Phase 23 (now) | LLM doesn't need pixel-perfect placement |
| Direct JSON-only LLM output | Reasoning text + JSON supported | Phase 23 (now) | LLM can think before acting |

**Deprecated/outdated:**
- `parse_llm_response()` in llm_agent.py: Will be superseded by `ActionTranslator.translate()` but can remain as fallback
- `validate_action()` in llm_agent.py: Will be replaced by `ActionTranslator._validate_commands()` with richer validation

## Key Constraints from Existing Code

### Server Protocol (from protocol.rs)
- Actions sent as: `{"type": "action", "tick": N, "actions": [...]}`
- Unit ID format: `{"team": T, "index": I}`
- Building actions use `building_id` (integer)
- Map is 96x96 (coordinates 0-95)
- MAX_ACTIONS_PER_TICK = 5 (pre-expansion; applies to what agent sends)

### WorldModel Available Data (from world_model.py)
- `world.units`: list of UnitState (unit_id, unit_type, x, y, hp, alive, activity)
- `world.buildings`: list of BuildingState (building_id, building_type, x, y, hp, team, is_constructing)
- `world.minerals`, `world.gas`, `world.supply_used`, `world.supply_cap`
- `world.my_team`, `world.map_width`, `world.map_height`
- `world.can_afford`: list of item names currently affordable
- `world.record_failed_command(tick, command, reason)`: already wired

### Existing Validation (from llm_agent.py validate_action())
Already validates:
- Action type is recognized
- Unit ID has correct team
- Unit index exists in valid_indices
- Coordinates clamped to 0-95
- Attack target is enemy team
- Building type is valid
- Resource type is minerals/gas

Does NOT validate (needs adding in Phase 23):
- Unit is alive (WorldModel tracks this)
- Building exists by building_id
- Building is affordable (minerals + gas + supply)
- Building placement not overlapping
- Produce target building exists and is correct type
- Running resource balance across batch

### OrderTracker Integration
The `OrderTracker` in llm_agent.py records what command was issued to each unit. The Action Translator should not interfere with this -- valid commands still get tracked after translation. The tracker is used by the ScreenRenderer to show unit activity status.

## Open Questions

1. **Client-side type selector resolution for `idle_workers` and `idle_army`**
   - What we know: Server checks ECS `MovementTarget` and `AttackTarget` components to determine idle status. Client has `activity` field from observations.
   - What's unclear: Does `activity == "idle"` in WorldModel exactly match the server's idle definition (no MovementTarget AND no AttackTarget)?
   - Recommendation: Use `activity.lower() in ("idle", "")` as the idle check. If the server's idle differs slightly, the individual expanded commands will still be validated server-side. Worst case: a few extra commands rejected.

2. **Should the translator send group commands or expanded individual commands to the server?**
   - What we know: Server handles both. Group commands count as 1 action for the 5-action limit. Expanded individual commands count separately.
   - What's unclear: Is it better to let the server expand (more efficient, uses real-time state) or expand client-side (allows client validation)?
   - Recommendation: Expand client-side for validation, then send individual commands. The 5-action pre-expansion limit applies to what the LLM outputs, not what the translator sends. The server validates expanded count separately. If the LLM outputs 3 group commands that expand to 15 individual commands, send all 15 -- the server only counts pre-expansion.
   - **UPDATE from orchestrator.rs analysis:** The server enforces `MAX_ACTIONS_PER_TICK = 5` on pre-expansion commands (line 354-365 in orchestrator.rs checks `actions.len()` before expansion). So the translator should keep track of the original action count. The safest approach: send the commands as the LLM wrote them (including groups/selectors) and let the server expand. The client validates what it can but doesn't need to expand for the server.
   - **Final recommendation:** Validate client-side (expand to check individual commands), but SEND the original LLM commands (possibly including groups) to the server. This respects the 5-action pre-expansion limit while still catching obvious errors client-side. Alternatively, if the LLM output is always individual commands (which the current system prompt encourages), this distinction doesn't matter.

3. **Streaming vs batch integration**
   - What we know: `_stream_decision()` uses `StreamingActionParser` to send each action immediately. `_batch_decision()` uses `parse_llm_response()` to send all at once.
   - What's unclear: Should the ActionTranslator handle streaming (validate each action as it arrives) or only batch mode?
   - Recommendation: Support both. For streaming: validate each action individually as StreamingActionParser yields it. For batch: validate the full batch with running resource tracking. The translator's `translate()` method is batch-oriented; add a `validate_single()` method for streaming use.

## Sources

### Primary (HIGH confidence)
- `agents/llm_agent.py` -- Existing parsing, validation, streaming, and agent loop
- `agents/world_model.py` -- WorldModel API, data types, failed command recording
- `agents/screen.py` -- ScreenRenderer, cost table, building types
- `src/server/protocol.rs` -- Server protocol definitions, UnitAction enum, all action types
- `src/server/orchestrator.rs` -- Group expansion, type selector resolution, apply_single_action
- `src/server/validation.rs` -- Server-side validation logic, error types
- `src/resources/map.rs` -- GameMap, is_walkable(), register_building(), footprint system
- `data/balance.ron` -- Building costs, footprints, unit costs, tech tree

### Secondary (MEDIUM confidence)
- `.planning/STATE.md` -- Architectural decisions, current project state
- `.planning/REQUIREMENTS.md` -- ACTN-01 through ACTN-08 requirement definitions
- `.planning/ROADMAP.md` -- Phase dependencies and success criteria

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- No external dependencies needed; pure Python stdlib
- Architecture: HIGH -- Clear three-layer pattern established in Phase 21/22; existing code provides strong patterns to follow
- Pitfalls: HIGH -- Thorough analysis of server/client interaction from actual code
- Building placement spiral search: HIGH -- Standard RTS pattern, well-understood algorithm
- Type selector resolution: MEDIUM -- Client-side idle detection may not exactly match server ECS state

**Research date:** 2026-02-17
**Valid until:** Indefinite (game-specific architecture, not library-dependent)
