"""Action Translator -- extracts JSON actions from LLM output and converts to server protocol.

This is Layer 3 of the three-layer LLM game client architecture:
  Layer 1: WorldModel (state tracking)  -- agents/world_model.py
  Layer 2: Screen Renderer (LLM-readable output)  -- agents/screen.py
  Layer 3: Action Translator (command expansion)  <-- this file

The Action Translator sits between the LLM's raw text output and the
WebSocket server protocol. It implements the Extract-Expand-Validate-Send
pipeline:
  1. Extract: parse LLM text, separate reasoning from JSON actions
  2. Expand: group commands and type selectors -> individual commands
  3. Validate: unit exists, coordinates in bounds, affordability, placement
  4. (Send is handled by the caller)

IMPORTANT (ACTN-08): This module NEVER makes game decisions.
- No target selection or auto-targeting
- No auto-retry of failed commands
- No semantic location resolution ("enemy base" -> coordinates)
- No implicit command generation (e.g., auto-queue workers)
- No command modification beyond protocol formatting and coordinate clamping
The LLM is the player. This module is a translator, not a strategist.
"""

from __future__ import annotations

import json
import logging
import re
from dataclasses import dataclass, field

try:
    from agents.world_model import WorldModel
except ImportError:
    from world_model import WorldModel

try:
    from agents.screen import COST_TABLE
except ImportError:
    from screen import COST_TABLE

log = logging.getLogger("moltbots-translator")

# ---------------------------------------------------------------------------
# Constants
# ---------------------------------------------------------------------------

# Unit actions that target a specific unit (require unit_id)
UNIT_ACTIONS = {"move", "attack", "hold", "use_tactic", "build", "gather", "attack_building", "use_ability"}
# Building actions (require building_id)
BUILDING_ACTIONS = {"produce", "cancel_build", "cancel_production", "set_rally_point", "research"}
# Valid unit/building types
VALID_UNIT_TYPES = {"Worker", "Marine", "Marauder", "Tank", "Firebat", "Scout", "Disruptor", "Sniper"}
VALID_BUILDING_TYPES = {"TownHall", "Barracks", "Armory", "TechLab", "Refinery", "Turret", "SupplyDepot", "Watchtower"}

# Normalization maps: LLM outputs lowercase (from screen), server expects PascalCase
_UNIT_TYPE_NORMALIZE: dict[str, str] = {t.lower(): t for t in VALID_UNIT_TYPES}
_BUILDING_TYPE_NORMALIZE: dict[str, str] = {t.lower(): t for t in VALID_BUILDING_TYPES}
# Also handle snake_case variants the LLM might generate
_BUILDING_TYPE_NORMALIZE.update({
    "town_hall": "TownHall",
    "tech_lab": "TechLab",
    "supply_depot": "SupplyDepot",
})

# Building footprints (width, height) from balance.ron
BUILDING_FOOTPRINTS: dict[str, tuple[int, int]] = {
    "TownHall": (3, 3),
    "Barracks": (3, 2),
    "Armory": (3, 2),
    "TechLab": (3, 2),
    "Refinery": (2, 2),
    "Turret": (2, 2),
    "SupplyDepot": (2, 2),
    "Watchtower": (2, 2),
}

# Supply cost per unit type (buildings use 0 supply)
SUPPLY_COSTS: dict[str, int] = {
    "Worker": 1,
    "Marine": 1,
    "Scout": 1,
    "Marauder": 2,
    "Firebat": 2,
    "Tank": 3,
    "Disruptor": 2,
    "Sniper": 2,
}

# Type selector strings that match the server (orchestrator.rs)
# Maps selector name -> (unit_type_filter, idle_filter)
# unit_type_filter: specific type string, "!Worker" for army, or None for no type filter
# idle_filter: True = only idle units, False = no idle filter
_TYPE_SELECTORS: dict[str, tuple[str | None, bool]] = {
    "all_marines": ("marine", False),
    "all_workers": ("worker", False),
    "all_marauders": ("marauder", False),
    "all_tanks": ("tank", False),
    "all_firebats": ("firebat", False),
    "all_scouts": ("scout", False),
    "all_disruptors": ("disruptor", False),
    "all_snipers": ("sniper", False),
    "idle_workers": ("worker", True),
    "idle_army": ("!worker", True),
    "all_army": ("!worker", False),
}


def _parse_cost(item_name: str) -> tuple[int, int]:
    """Parse COST_TABLE entry into (minerals, gas) tuple.

    Handles formats: "50m", "100m+25g", "200m+50g".
    Returns (0, 0) if not found in COST_TABLE.
    """
    cost_str = COST_TABLE.get(item_name)
    if not cost_str:
        return (0, 0)

    minerals = 0
    gas = 0
    # Split on "+" to handle combined costs
    for part in cost_str.split("+"):
        part = part.strip()
        if part.endswith("m"):
            minerals = int(part[:-1])
        elif part.endswith("g"):
            gas = int(part[:-1])
    return (minerals, gas)


# ---------------------------------------------------------------------------
# Result type
# ---------------------------------------------------------------------------

@dataclass
class TranslationResult:
    """Result of translating LLM output to server commands.

    Fields:
        reasoning: Extracted reasoning text that appeared before the JSON
                   action array. Empty string if the LLM output was pure JSON.
        actions:   List of action dicts ready to send to the server.
                   In Plan 23-01 these pass through unmodified from the LLM.
                   Plan 23-02 adds expansion and validation.
        failed:    List of (raw_command, reason) tuples for commands that
                   could not be translated. Empty in Plan 23-01; populated
                   once validation is added in Plan 23-02.
    """
    reasoning: str
    actions: list[dict]
    failed: list[tuple[dict, str]] = field(default_factory=list)


# ---------------------------------------------------------------------------
# ActionTranslator
# ---------------------------------------------------------------------------

class ActionTranslator:
    """Layer 3: Translates LLM JSON output to server protocol commands.

    The translate() method is the main entry point. It implements the
    Extract-Expand-Validate pipeline:
      1. Extract: separate reasoning text from JSON actions
      2. Expand: group commands and type selectors to individual commands
      3. Validate: check unit existence, bounds, affordability, placement

    This class does NOT make game decisions (ACTN-08). It only translates
    what the LLM specified into the server's expected format. No targets
    are chosen, no commands are retried, no locations are resolved.
    """

    def translate(self, llm_output: str, world: WorldModel) -> TranslationResult:
        """Parse, expand, validate, and return server-ready commands.

        The caller is responsible for reporting ``result.failed`` entries to
        ``WorldModel.record_failed_command()`` so they appear in the next
        screen's FAILED COMMANDS section.  The translator does **not** call
        ``record_failed_command()`` itself to avoid double-recording.

        Args:
            llm_output: Raw text from the LLM, which may contain reasoning
                        text followed by a JSON action array.
            world:      WorldModel instance for expansion and validation.

        Returns:
            TranslationResult with reasoning, valid actions, and failed list.

        Note: This method does NOT modify, infer, or generate any game
        decisions. It only extracts and passes through what the LLM wrote
        (ACTN-08).
        """
        reasoning, raw_actions = self._extract_actions(llm_output)
        # Normalize LLM lowercase to server PascalCase
        raw_actions = [self._normalize_command(a) for a in raw_actions]
        # Expand group commands and type selectors into individual commands
        expanded, expand_failed = self._expand_commands(raw_actions, world)
        # Validate each expanded command against world state
        valid, validate_failed = self._validate_commands(expanded, world)
        return TranslationResult(
            reasoning=reasoning,
            actions=valid,
            failed=expand_failed + validate_failed,
        )

    def validate_single(self, action: dict, world: WorldModel) -> tuple[dict | None, str | None]:
        """Validate a single action for streaming integration.

        Used by the streaming pipeline to validate each action as it
        arrives from the LLM, rather than waiting for the full batch.
        Does NOT track running resource balance (batch-only concern).

        The caller is responsible for recording failures via
        ``WorldModel.record_failed_command()`` when this method returns
        ``(None, reason)``.

        Args:
            action: A single action dict parsed from the stream.
            world:  WorldModel instance for validation context.

        Returns:
            (validated_action, None) if valid, or (None, reason_string) if
            invalid.  The reason string describes why validation failed
            (e.g. ``"unit_not_found_or_dead"``, ``"building_not_found"``).
        """
        action_type = action.get("type")
        if not isinstance(action, dict) or not action_type:
            return (None, "invalid_action_format")

        # Normalize LLM lowercase to server PascalCase
        action = self._normalize_command(action)

        # Build alive unit index set for validation
        alive_indices = {
            u.unit_id["index"]
            for u in world.units
            if u.unit_id.get("team") == world.my_team and u.alive
        }
        my_building_ids = {
            b.building_id
            for b in world.buildings
            if b.team == world.my_team
        }

        # Validate unit actions
        if action_type in UNIT_ACTIONS:
            uid = action.get("unit_id")
            if not isinstance(uid, dict):
                return (None, "missing_unit_id")
            # Force correct team
            action["unit_id"]["team"] = world.my_team
            idx = uid.get("index")
            if idx is None or idx not in alive_indices:
                return (None, "unit_not_found_or_dead")
            # Clamp coordinates
            action = self._clamp_coordinates(action, world)
            # Validate attack target team
            if action_type == "attack":
                tid = action.get("target_id")
                if isinstance(tid, dict) and tid.get("team") == world.my_team:
                    return (None, "cannot_attack_own_unit")

        # Validate building actions
        elif action_type in BUILDING_ACTIONS:
            bid = action.get("building_id")
            if not isinstance(bid, int):
                return (None, "invalid_building_id")
            if bid not in my_building_ids:
                return (None, "building_not_found")

        return (action, None)

    # -------------------------------------------------------------------
    # Normalize stage (lowercase -> PascalCase for server)
    # -------------------------------------------------------------------

    @staticmethod
    def _normalize_command(cmd: dict) -> dict:
        """Normalize LLM lowercase types to server PascalCase.

        The screen shows lowercase unit/building types (observation convention),
        so LLMs naturally output lowercase in commands. The server expects
        PascalCase for command fields (unit_type, building_type, upgrade).
        """
        ut = cmd.get("unit_type")
        if isinstance(ut, str):
            normalized = _UNIT_TYPE_NORMALIZE.get(ut.lower())
            if normalized:
                cmd["unit_type"] = normalized

        bt = cmd.get("building_type")
        if isinstance(bt, str):
            normalized = _BUILDING_TYPE_NORMALIZE.get(bt.lower())
            if normalized:
                cmd["building_type"] = normalized

        return cmd

    # -------------------------------------------------------------------
    # Expand stage (ACTN-02, ACTN-03)
    # -------------------------------------------------------------------

    def _expand_commands(
        self, raw_actions: list[dict], world: WorldModel
    ) -> tuple[list[dict], list[tuple[dict, str]]]:
        """Expand group commands and type selectors into individual commands.

        Group commands have a ``units`` field (list of unit indices) and are
        expanded into one command per unit.  Type selectors have a ``select``
        field (e.g. ``"all_marines"``) and are resolved against WorldModel
        units, then expanded similarly.

        Commands without ``units`` or ``select`` pass through unchanged.

        Returns:
            (expanded_commands, failed_commands)
        """
        expanded: list[dict] = []
        failed: list[tuple[dict, str]] = []

        for cmd in raw_actions:
            if not isinstance(cmd, dict):
                failed.append((cmd, "invalid_command_format"))
                continue

            if "select" in cmd:
                # Type selector expansion (ACTN-03)
                resolved = self._resolve_type_selector(cmd["select"], world)
                if resolved is None:
                    failed.append((cmd, "unknown_selector"))
                    continue
                if not resolved:
                    # Valid selector but no matching units -- silently skip
                    # (not a failure, just no units match)
                    continue
                expanded.extend(
                    self._expand_single_to_units(cmd, resolved, world)
                )

            elif "units" in cmd:
                # Group command expansion (ACTN-02)
                unit_indices = cmd["units"]
                if not isinstance(unit_indices, list) or not unit_indices:
                    failed.append((cmd, "empty_or_invalid_units_list"))
                    continue
                unit_ids = [
                    {"team": world.my_team, "index": idx}
                    for idx in unit_indices
                ]
                expanded.extend(
                    self._expand_single_to_units(cmd, unit_ids, world)
                )

            else:
                # Individual command -- pass through
                expanded.append(cmd)

        return expanded, failed

    @staticmethod
    def _expand_single_to_units(
        cmd: dict, unit_ids: list[dict], world: WorldModel
    ) -> list[dict]:
        """Produce one individual command per unit_id from a group/selector command.

        Strips the ``units`` and ``select`` fields from the resulting commands
        and sets ``unit_id`` instead.
        """
        result: list[dict] = []
        for uid in unit_ids:
            individual = dict(cmd)  # shallow copy
            individual.pop("units", None)
            individual.pop("select", None)
            individual["unit_id"] = uid
            result.append(individual)
        return result

    @staticmethod
    def _resolve_type_selector(
        selector: str, world: WorldModel
    ) -> list[dict] | None:
        """Resolve a type selector string to a list of unit_id dicts.

        Returns None if the selector is unrecognized.
        Returns an empty list if recognized but no units match.
        """
        spec = _TYPE_SELECTORS.get(selector)
        if spec is None:
            return None

        type_filter, idle_only = spec
        matches: list[dict] = []

        for u in world.units:
            if u.unit_id.get("team") != world.my_team:
                continue
            if not u.alive:
                continue

            # Type filter
            if type_filter == "!worker":
                if u.unit_type == "worker":
                    continue
            elif type_filter is not None:
                if u.unit_type != type_filter:
                    continue

            # Idle filter
            if idle_only:
                activity = (u.activity or "").lower()
                if activity not in ("idle", ""):
                    continue

            matches.append(u.unit_id)

        # Sort by unit index for deterministic order (matches server behavior)
        matches.sort(key=lambda uid: uid.get("index", 0))
        return matches

    # -------------------------------------------------------------------
    # Validate stage (ACTN-04, ACTN-05)
    # -------------------------------------------------------------------

    def _validate_commands(
        self, expanded: list[dict], world: WorldModel
    ) -> tuple[list[dict], list[tuple[dict, str]]]:
        """Validate expanded commands against WorldModel state.

        Checks: unit existence and alive, coordinate bounds (clamp),
        building existence, affordability with running resource balance,
        and building placement with spiral search.

        Returns:
            (valid_commands, failed_commands)
        """
        valid: list[dict] = []
        failed: list[tuple[dict, str]] = []

        # Pre-build lookup sets for O(1) checks
        alive_indices = {
            u.unit_id["index"]
            for u in world.units
            if u.unit_id.get("team") == world.my_team and u.alive
        }
        my_building_ids = {
            b.building_id
            for b in world.buildings
            if b.team == world.my_team
        }

        # Running resource balance (Pitfall 5)
        remaining_minerals = world.minerals
        remaining_gas = world.gas
        remaining_supply = world.supply_cap - world.supply_used

        for cmd in expanded:
            if not isinstance(cmd, dict):
                failed.append((cmd, "invalid_command_format"))
                continue

            action_type = cmd.get("type")
            if not action_type:
                failed.append((cmd, "missing_action_type"))
                continue

            # --- Unit actions ---
            if action_type in UNIT_ACTIONS:
                reason = self._validate_unit_action(
                    cmd, action_type, world, alive_indices
                )
                if reason:
                    failed.append((cmd, reason))
                    continue

                # Clamp coordinates
                cmd = self._clamp_coordinates(cmd, world)

                # Special handling for build commands
                if action_type == "build":
                    building_type = cmd.get("building_type")
                    if building_type and building_type in VALID_BUILDING_TYPES:
                        # Check affordability
                        cost_m, cost_g = _parse_cost(building_type)
                        if cost_m > remaining_minerals or cost_g > remaining_gas:
                            failed.append((cmd, "cannot_afford"))
                            continue
                        # Spiral search for valid placement (ACTN-05)
                        px = cmd.get("position_x", 0)
                        py = cmd.get("position_y", 0)
                        result_pos = self._find_build_position(
                            px, py, building_type, world
                        )
                        if result_pos is None:
                            failed.append((cmd, "no_valid_placement"))
                            continue
                        cmd["position_x"], cmd["position_y"] = result_pos
                        # Deduct cost from running balance
                        remaining_minerals -= cost_m
                        remaining_gas -= cost_g

                valid.append(cmd)

            # --- Building actions ---
            elif action_type in BUILDING_ACTIONS:
                bid = cmd.get("building_id")
                if not isinstance(bid, int) or bid not in my_building_ids:
                    failed.append((cmd, "building_not_found"))
                    continue

                # Affordability for produce
                if action_type == "produce":
                    unit_type = cmd.get("unit_type")
                    if unit_type and unit_type in VALID_UNIT_TYPES:
                        cost_m, cost_g = _parse_cost(unit_type)
                        supply_cost = SUPPLY_COSTS.get(unit_type, 0)
                        if (cost_m > remaining_minerals
                                or cost_g > remaining_gas
                                or supply_cost > remaining_supply):
                            failed.append((cmd, "cannot_afford"))
                            continue
                        # Deduct from running balance
                        remaining_minerals -= cost_m
                        remaining_gas -= cost_g
                        remaining_supply -= supply_cost

                valid.append(cmd)

            else:
                # Unknown action type -- pass through (server will handle)
                valid.append(cmd)

        return valid, failed

    @staticmethod
    def _validate_unit_action(
        cmd: dict,
        action_type: str,
        world: WorldModel,
        alive_indices: set[int],
    ) -> str | None:
        """Validate a unit action. Returns an error reason or None if valid."""
        uid = cmd.get("unit_id")
        if not isinstance(uid, dict):
            return "missing_unit_id"

        # Force correct team
        uid["team"] = world.my_team

        idx = uid.get("index")
        if idx is None or idx not in alive_indices:
            return "unit_not_found_or_dead"

        # Attack target must be enemy team
        if action_type == "attack":
            tid = cmd.get("target_id")
            if isinstance(tid, dict) and tid.get("team") == world.my_team:
                return "cannot_attack_own_unit"

        return None

    @staticmethod
    def _clamp_coordinates(cmd: dict, world: WorldModel) -> dict:
        """Clamp coordinate fields to map bounds (0..map_size-1)."""
        max_x = world.map_width - 1
        max_y = world.map_height - 1
        for key in ("target_x", "target_y", "position_x", "position_y"):
            val = cmd.get(key)
            if val is not None:
                if key.endswith("_x"):
                    cmd[key] = max(0, min(max_x, int(val)))
                else:
                    cmd[key] = max(0, min(max_y, int(val)))
        return cmd

    # -------------------------------------------------------------------
    # Building placement spiral search (ACTN-05)
    # -------------------------------------------------------------------

    def _find_build_position(
        self,
        center_x: int,
        center_y: int,
        building_type: str,
        world: WorldModel,
        max_radius: int = 10,
    ) -> tuple[int, int] | None:
        """Find a valid building placement near (center_x, center_y).

        First checks the requested position.  If blocked, spirals outward
        up to ``max_radius`` tiles checking each perimeter position.

        This is NOT a game decision (ACTN-08) -- it is mechanical position
        adjustment, like grid-snapping in an RTS GUI.

        Returns (x, y) if found, or None if no valid position within radius.
        """
        fw, fh = BUILDING_FOOTPRINTS.get(building_type, (2, 2))

        # Check requested position first
        if self._is_valid_placement(center_x, center_y, fw, fh, world):
            return (center_x, center_y)

        # Spiral outward
        for radius in range(1, max_radius + 1):
            for dx in range(-radius, radius + 1):
                for dy in range(-radius, radius + 1):
                    # Only check perimeter of current radius ring
                    if abs(dx) != radius and abs(dy) != radius:
                        continue
                    x, y = center_x + dx, center_y + dy
                    if self._is_valid_placement(x, y, fw, fh, world):
                        return (x, y)

        return None

    @staticmethod
    def _is_valid_placement(
        x: int, y: int, fw: int, fh: int, world: WorldModel
    ) -> bool:
        """Check if a building footprint can be placed at (x, y).

        Validates:
        - Footprint within map bounds (0..map_width-1, 0..map_height-1)
        - No overlap with existing buildings (comparing footprint rectangles)
        """
        # Bounds check: footprint must fit within map
        if x < 0 or y < 0:
            return False
        if x + fw > world.map_width or y + fh > world.map_height:
            return False

        # Overlap check with existing buildings
        for b in world.buildings:
            bw, bh = BUILDING_FOOTPRINTS.get(b.building_type, (2, 2))
            # AABB overlap test
            if (x < b.x + bw and x + fw > b.x
                    and y < b.y + bh and y + fh > b.y):
                return False

        return True

    # -------------------------------------------------------------------
    # Extract stage
    # -------------------------------------------------------------------

    def _extract_actions(self, llm_output: str) -> tuple[str, list[dict]]:
        """Separate reasoning text from JSON actions in LLM output.

        Handles all common LLM output formats:
        - Pure JSON array: ``[{"type": "move", ...}]``
        - Reasoning + JSON: ``"I should build marines.\\n\\n[{...}]"``
        - Markdown code fences: ``\\`\\`\\`json\\n[...]\\n\\`\\`\\`''``
        - No valid JSON: returns full text as reasoning, empty actions

        This method does NOT modify the parsed actions in any way.
        It extracts exactly what the LLM wrote (ACTN-08).

        Args:
            llm_output: Raw LLM text output.

        Returns:
            (reasoning_text, list_of_action_dicts)
        """
        text = llm_output.strip()
        if not text:
            return ("", [])

        # Strip markdown code fences if present
        stripped = self._strip_code_fences(text)

        # Try 1: Parse the entire (fence-stripped) text as a JSON array
        try:
            parsed = json.loads(stripped)
            if isinstance(parsed, list):
                # If we stripped fences, the reasoning is everything outside the fences.
                # If no fences were stripped (stripped == text.strip()), it's pure JSON.
                reasoning = self._extract_reasoning_before_json(text) if stripped != text.strip() else ""
                return (reasoning, parsed)
        except (json.JSONDecodeError, ValueError):
            pass

        # Try 2: Search for a JSON array within the text
        match = re.search(r"\[.*\]", text, re.DOTALL)
        if match:
            try:
                actions = json.loads(match.group())
                if isinstance(actions, list):
                    # Reasoning is everything before the JSON array
                    reasoning = text[:match.start()].strip()
                    return (reasoning, actions)
            except (json.JSONDecodeError, ValueError):
                pass

        # No valid JSON found -- entire text is reasoning
        log.warning("No valid JSON action array found in LLM output (%d chars)", len(text))
        return (text, [])

    @staticmethod
    def _strip_code_fences(text: str) -> str:
        """Remove markdown code fences wrapping a JSON block.

        Handles: ```json\\n...\\n``` and ```\\n...\\n```
        Only strips if the fences wrap the JSON content.
        """
        # Match opening fence at start (with optional language tag) and closing fence at end
        pattern = r"^```(?:json)?\s*\n?(.*?)\n?\s*```$"
        m = re.match(pattern, text, re.DOTALL)
        if m:
            return m.group(1).strip()

        # Also handle fences that appear within reasoning text
        pattern_inner = r"```(?:json)?\s*\n?(.*?)\n?\s*```"
        m = re.search(pattern_inner, text, re.DOTALL)
        if m:
            inner = m.group(1).strip()
            # Only use this if the inner content looks like a JSON array
            if inner.startswith("["):
                return inner

        return text

    @staticmethod
    def _extract_reasoning_before_json(text: str) -> str:
        """Extract reasoning text that appears before a code fence block."""
        # Find the start of the code fence
        fence_match = re.search(r"```(?:json)?", text)
        if fence_match:
            return text[:fence_match.start()].strip()
        return ""
