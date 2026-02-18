"""Tests for ActionTranslator -- JSON extraction, reasoning separation, protocol conversion.

Tests cover:
- Pure JSON array extraction
- Reasoning text + JSON extraction
- Markdown code fence stripping
- Empty/invalid response handling
- TranslationResult field population
- Actions pass through unmodified (no decision-making, ACTN-08)
- validate_single() stub pass-through
"""

import pytest

import sys
import os

# Ensure the agents package is importable
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", ".."))

from agents.action_translator import ActionTranslator, TranslationResult
from agents.world_model import WorldModel


# ---------------------------------------------------------------------------
# Fixtures
# ---------------------------------------------------------------------------

@pytest.fixture
def translator():
    """Create an ActionTranslator instance."""
    return ActionTranslator()


@pytest.fixture
def world():
    """Create a minimal WorldModel for testing."""
    w = WorldModel()
    w.my_team = 0
    w.map_width = 96
    w.map_height = 96
    return w


# ---------------------------------------------------------------------------
# Pure JSON array extraction
# ---------------------------------------------------------------------------

class TestPureJsonExtraction:
    """Test extraction when LLM output is a pure JSON array."""

    def test_single_action(self, translator, world):
        llm_output = '[{"type": "move", "unit_id": {"team": 0, "index": 1}, "target_x": 50, "target_y": 50}]'
        result = translator.translate(llm_output, world)

        assert isinstance(result, TranslationResult)
        assert result.reasoning == ""
        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "move"
        assert result.actions[0]["target_x"] == 50
        assert result.failed == []

    def test_multiple_actions(self, translator, world):
        llm_output = """[
            {"type": "produce", "building_id": 2, "unit_type": "Marine"},
            {"type": "move", "unit_id": {"team": 0, "index": 3}, "target_x": 87, "target_y": 48}
        ]"""
        result = translator.translate(llm_output, world)

        assert result.reasoning == ""
        assert len(result.actions) == 2
        assert result.actions[0]["type"] == "produce"
        assert result.actions[1]["type"] == "move"

    def test_empty_array(self, translator, world):
        llm_output = "[]"
        result = translator.translate(llm_output, world)

        assert result.reasoning == ""
        assert result.actions == []
        assert result.failed == []


# ---------------------------------------------------------------------------
# Reasoning text + JSON extraction
# ---------------------------------------------------------------------------

class TestReasoningExtraction:
    """Test extraction when LLM output contains reasoning before JSON."""

    def test_reasoning_before_json(self, translator, world):
        llm_output = """I should build more marines since I have idle barracks. Let me also send my army forward.

[{"type": "produce", "building_id": 2, "unit_type": "Marine"}]"""
        result = translator.translate(llm_output, world)

        assert "build more marines" in result.reasoning
        assert "idle barracks" in result.reasoning
        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "produce"

    def test_multiline_reasoning(self, translator, world):
        llm_output = """Current situation analysis:
- I have 3 idle workers
- Barracks is complete
- Need to produce marines

Strategy: Produce marine and gather minerals.

[{"type": "produce", "building_id": 1, "unit_type": "Marine"}, {"type": "gather", "unit_id": {"team": 0, "index": 0}, "resource_type": "minerals", "target_x": 5, "target_y": 45}]"""
        result = translator.translate(llm_output, world)

        assert "Current situation analysis" in result.reasoning
        assert "Strategy" in result.reasoning
        assert len(result.actions) == 2
        assert result.actions[0]["type"] == "produce"
        assert result.actions[1]["type"] == "gather"

    def test_reasoning_only_no_json(self, translator, world):
        llm_output = "I'm analyzing the battlefield. There's nothing to do right now."
        result = translator.translate(llm_output, world)

        assert result.reasoning == llm_output.strip()
        assert result.actions == []
        assert result.failed == []


# ---------------------------------------------------------------------------
# Markdown code fence stripping
# ---------------------------------------------------------------------------

class TestCodeFenceStripping:
    """Test extraction when LLM wraps JSON in markdown code fences."""

    def test_json_code_fence(self, translator, world):
        llm_output = '```json\n[{"type": "move", "unit_id": {"team": 0, "index": 1}, "target_x": 50, "target_y": 50}]\n```'
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "move"

    def test_plain_code_fence(self, translator, world):
        llm_output = '```\n[{"type": "hold", "unit_id": {"team": 0, "index": 2}}]\n```'
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "hold"

    def test_reasoning_with_code_fence(self, translator, world):
        llm_output = """I need to attack the enemy base now.

```json
[{"type": "attack_building", "unit_id": {"team": 0, "index": 5}, "building_id": 3}]
```"""
        result = translator.translate(llm_output, world)

        assert "attack the enemy base" in result.reasoning
        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "attack_building"


# ---------------------------------------------------------------------------
# Empty / invalid response handling
# ---------------------------------------------------------------------------

class TestInvalidInput:
    """Test handling of empty, malformed, or invalid LLM output."""

    def test_empty_string(self, translator, world):
        result = translator.translate("", world)

        assert result.reasoning == ""
        assert result.actions == []
        assert result.failed == []

    def test_whitespace_only(self, translator, world):
        result = translator.translate("   \n\n  ", world)

        assert result.reasoning == ""
        assert result.actions == []

    def test_invalid_json(self, translator, world):
        llm_output = "[{invalid json here}]"
        result = translator.translate(llm_output, world)

        # The full text becomes reasoning since no valid JSON found
        assert result.actions == []

    def test_json_object_not_array(self, translator, world):
        llm_output = '{"type": "move", "unit_id": {"team": 0, "index": 1}}'
        result = translator.translate(llm_output, world)

        # A single object (not array) is not a valid action list
        assert result.actions == []

    def test_partial_json(self, translator, world):
        llm_output = 'Here are my actions: [{"type": "move"'
        result = translator.translate(llm_output, world)

        assert result.actions == []


# ---------------------------------------------------------------------------
# TranslationResult fields
# ---------------------------------------------------------------------------

class TestTranslationResult:
    """Test that TranslationResult fields are populated correctly."""

    def test_dataclass_fields(self):
        result = TranslationResult(
            reasoning="test reasoning",
            actions=[{"type": "move"}],
            failed=[],
        )
        assert result.reasoning == "test reasoning"
        assert result.actions == [{"type": "move"}]
        assert result.failed == []

    def test_failed_defaults_to_empty(self):
        result = TranslationResult(reasoning="", actions=[])
        assert result.failed == []

    def test_failed_with_entries(self):
        result = TranslationResult(
            reasoning="",
            actions=[],
            failed=[
                ({"type": "bad_action"}, "unknown action type"),
                ({"type": "move"}, "unit does not exist"),
            ],
        )
        assert len(result.failed) == 2
        assert result.failed[0][1] == "unknown action type"


# ---------------------------------------------------------------------------
# Pass-through / no decision-making (ACTN-08)
# ---------------------------------------------------------------------------

class TestPassThrough:
    """Verify that actions pass through unmodified -- no game decisions."""

    def test_actions_unmodified(self, translator, world):
        """Actions from the LLM must not be changed by the translator."""
        original_action = {
            "type": "attack",
            "unit_id": {"team": 0, "index": 3},
            "target_id": {"team": 1, "index": 7},
        }
        llm_output = f'[{json.dumps(original_action)}]'
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0] == original_action

    def test_no_extra_actions_added(self, translator, world):
        """Translator must not generate commands the LLM didn't specify."""
        llm_output = '[{"type": "move", "unit_id": {"team": 0, "index": 0}, "target_x": 10, "target_y": 20}]'
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1  # Only what the LLM specified

    def test_no_coordinate_modification(self, translator, world):
        """Coordinates must not be clamped or adjusted in Plan 23-01."""
        llm_output = '[{"type": "move", "unit_id": {"team": 0, "index": 0}, "target_x": 200, "target_y": -5}]'
        result = translator.translate(llm_output, world)

        # In Plan 23-01, actions pass through unmodified
        assert result.actions[0]["target_x"] == 200
        assert result.actions[0]["target_y"] == -5

    def test_unknown_action_type_passes_through(self, translator, world):
        """Unknown action types pass through (validation comes in 23-02)."""
        llm_output = '[{"type": "dance", "unit_id": {"team": 0, "index": 1}}]'
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "dance"


# ---------------------------------------------------------------------------
# validate_single() stub
# ---------------------------------------------------------------------------

class TestValidateSingle:
    """Test the validate_single() method stub for streaming integration."""

    def test_passes_through_valid_action(self, translator, world):
        action = {"type": "move", "unit_id": {"team": 0, "index": 1}, "target_x": 50, "target_y": 50}
        validated, error = translator.validate_single(action, world)

        assert validated == action
        assert error is None

    def test_passes_through_any_action(self, translator, world):
        """Stub passes through everything -- no validation yet."""
        action = {"type": "unknown", "garbage": True}
        validated, error = translator.validate_single(action, world)

        assert validated == action
        assert error is None


# Need json import for TestPassThrough
import json
