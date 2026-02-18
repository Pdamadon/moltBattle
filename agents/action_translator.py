"""Action Translator -- extracts JSON actions from LLM output and converts to server protocol.

This is Layer 3 of the three-layer LLM game client architecture:
  Layer 1: WorldModel (state tracking)  -- agents/world_model.py
  Layer 2: Screen Renderer (LLM-readable output)  -- agents/screen.py
  Layer 3: Action Translator (command expansion)  <-- this file

The Action Translator sits between the LLM's raw text output and the
WebSocket server protocol. It extracts JSON from mixed reasoning+JSON
output and passes actions through to the server.

IMPORTANT (ACTN-08): This module NEVER makes game decisions.
- No target selection or auto-targeting
- No auto-retry of failed commands
- No semantic location resolution ("enemy base" -> coordinates)
- No implicit command generation (e.g., auto-queue workers)
- No command modification beyond protocol formatting
The LLM is the player. This module is a translator, not a strategist.

Expansion (group/type-selector commands) and validation (unit exists,
coordinates in bounds, affordability) are added in Plan 23-02.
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

log = logging.getLogger("moltbots-translator")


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

    The translate() method is the main entry point. It:
      1. Extracts reasoning text and JSON actions from the LLM output
      2. Returns a TranslationResult with the separated parts

    This class does NOT make game decisions (ACTN-08). It only translates
    what the LLM specified into the server's expected format. No targets
    are chosen, no commands are retried, no locations are resolved.

    Expansion (group commands, type selectors) and validation (unit exists,
    coordinates in bounds, affordability) will be added in Plan 23-02.
    """

    def translate(self, llm_output: str, world: WorldModel) -> TranslationResult:
        """Parse LLM output and return server-ready commands.

        Args:
            llm_output: Raw text from the LLM, which may contain reasoning
                        text followed by a JSON action array.
            world:      WorldModel instance for context (used by validation
                        in Plan 23-02; currently unused).

        Returns:
            TranslationResult with reasoning, actions, and failed fields.

        Note: This method does NOT modify, infer, or generate any game
        decisions. It only extracts and passes through what the LLM wrote.
        """
        reasoning, raw_actions = self._extract_actions(llm_output)
        # Plan 23-01: actions pass through unmodified.
        # Plan 23-02 will add _expand_commands() and _validate_commands().
        return TranslationResult(
            reasoning=reasoning,
            actions=raw_actions,
            failed=[],
        )

    def validate_single(self, action: dict, world: WorldModel) -> tuple[dict | None, str | None]:
        """Validate a single action for streaming integration.

        Used by the streaming pipeline to validate each action as it
        arrives from the LLM, rather than waiting for the full batch.

        Args:
            action: A single action dict parsed from the stream.
            world:  WorldModel instance for validation context.

        Returns:
            (validated_action, None) if valid, or (None, error_reason) if invalid.

        Note: Plan 23-01 stub -- passes through all actions without
        validation. Full validation added in Plan 23-02.
        """
        # Pass through for now. Full validation in Plan 23-02.
        return (action, None)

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
