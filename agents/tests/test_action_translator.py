"""Tests for ActionTranslator -- JSON extraction, expansion, validation, spiral search.

Tests cover:
- Pure JSON array extraction
- Reasoning text + JSON extraction
- Markdown code fence stripping
- Empty/invalid response handling
- TranslationResult field population
- Group command expansion (ACTN-02)
- Type selector expansion (ACTN-03)
- Command validation: unit existence, coordinate bounds, building existence (ACTN-04)
- Running resource balance (Pitfall 5)
- Building spiral search (ACTN-05)
- validate_single() for streaming
- No game-decision logic (ACTN-08)
"""

import json
import pytest

import sys
import os

# Ensure the agents package is importable
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", ".."))

from agents.action_translator import ActionTranslator, TranslationResult
from agents.world_model import WorldModel, UnitState, BuildingState


# ---------------------------------------------------------------------------
# Fixtures
# ---------------------------------------------------------------------------

@pytest.fixture
def translator():
    """Create an ActionTranslator instance."""
    return ActionTranslator()


@pytest.fixture
def world():
    """Create a WorldModel with units and buildings for testing."""
    w = WorldModel()
    w.my_team = 0
    w.map_width = 96
    w.map_height = 96
    w.minerals = 500
    w.gas = 200
    w.supply_used = 6
    w.supply_cap = 20

    # Add alive units on my team (unit_type is lowercase in observation data)
    w.units = [
        UnitState(unit_id={"team": 0, "index": 0}, unit_type="worker",
                  x=10, y=48, hp=60, max_hp=60, alive=True, activity="idle"),
        UnitState(unit_id={"team": 0, "index": 1}, unit_type="worker",
                  x=12, y=48, hp=60, max_hp=60, alive=True, activity="Gathering"),
        UnitState(unit_id={"team": 0, "index": 2}, unit_type="worker",
                  x=14, y=48, hp=60, max_hp=60, alive=True, activity="idle"),
        UnitState(unit_id={"team": 0, "index": 3}, unit_type="marine",
                  x=20, y=50, hp=80, max_hp=80, alive=True, activity="idle"),
        UnitState(unit_id={"team": 0, "index": 4}, unit_type="marine",
                  x=22, y=50, hp=80, max_hp=80, alive=True, activity="Moving"),
        UnitState(unit_id={"team": 0, "index": 5}, unit_type="marine",
                  x=24, y=50, hp=80, max_hp=80, alive=True, activity="idle"),
        UnitState(unit_id={"team": 0, "index": 6}, unit_type="marauder",
                  x=26, y=50, hp=120, max_hp=120, alive=True, activity="idle"),
        UnitState(unit_id={"team": 0, "index": 7}, unit_type="tank",
                  x=28, y=50, hp=200, max_hp=200, alive=True, activity="idle"),
        # Dead unit
        UnitState(unit_id={"team": 0, "index": 8}, unit_type="marine",
                  x=30, y=50, hp=0, max_hp=80, alive=False, activity=""),
        # Enemy units
        UnitState(unit_id={"team": 1, "index": 0}, unit_type="marine",
                  x=80, y=50, hp=80, max_hp=80, alive=True, activity="idle"),
        UnitState(unit_id={"team": 1, "index": 1}, unit_type="worker",
                  x=82, y=50, hp=60, max_hp=60, alive=True, activity="idle"),
    ]

    # Add buildings
    w.buildings = [
        BuildingState(building_id=1, building_type="TownHall",
                      x=5, y=47, hp=1500, max_hp=1500, team=0,
                      is_constructing=False, construction_progress=100),
        BuildingState(building_id=2, building_type="Barracks",
                      x=10, y=44, hp=800, max_hp=800, team=0,
                      is_constructing=False, construction_progress=100),
        # Enemy building
        BuildingState(building_id=100, building_type="TownHall",
                      x=88, y=47, hp=1500, max_hp=1500, team=1,
                      is_constructing=False, construction_progress=100),
    ]

    return w


@pytest.fixture
def empty_world():
    """Create a minimal WorldModel with no units or buildings."""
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
        llm_output = '[{"type": "move", "unit_id": {"team": 0, "index": 3}, "target_x": 50, "target_y": 50}]'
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
        llm_output = '```json\n[{"type": "move", "unit_id": {"team": 0, "index": 3}, "target_x": 50, "target_y": 50}]\n```'
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "move"

    def test_plain_code_fence(self, translator, world):
        llm_output = '```\n[{"type": "hold", "unit_id": {"team": 0, "index": 3}}]\n```'
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "hold"

    def test_reasoning_with_code_fence(self, translator, world):
        llm_output = """I need to attack the enemy base now.

```json
[{"type": "attack_building", "unit_id": {"team": 0, "index": 5}, "building_id": 100}]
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
# Group command expansion (ACTN-02)
# ---------------------------------------------------------------------------

class TestGroupExpansion:
    """Test that group commands with units array expand into individual commands."""

    def test_group_move_expands_to_individual_moves(self, translator, world):
        """Group move with 3 units expands to 3 individual move commands."""
        llm_output = json.dumps([{
            "type": "move",
            "units": [3, 4, 5],
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 3
        for i, idx in enumerate([3, 4, 5]):
            assert result.actions[i]["type"] == "move"
            assert result.actions[i]["unit_id"] == {"team": 0, "index": idx}
            assert result.actions[i]["target_x"] == 50
            assert result.actions[i]["target_y"] == 50
            assert "units" not in result.actions[i]

    def test_group_attack_expands_correctly(self, translator, world):
        """Group attack with 2 units expands to 2 individual attack commands."""
        llm_output = json.dumps([{
            "type": "attack",
            "units": [3, 6],
            "target_id": {"team": 1, "index": 0},
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 2
        for i, idx in enumerate([3, 6]):
            assert result.actions[i]["type"] == "attack"
            assert result.actions[i]["unit_id"] == {"team": 0, "index": idx}
            assert result.actions[i]["target_id"] == {"team": 1, "index": 0}

    def test_non_group_command_passes_through(self, translator, world):
        """Commands without units or select field pass through unchanged."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 0, "index": 3},
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "move"
        assert result.actions[0]["unit_id"] == {"team": 0, "index": 3}

    def test_group_hold_expands(self, translator, world):
        """Group hold expands to individual hold commands."""
        llm_output = json.dumps([{
            "type": "hold",
            "units": [3, 5],
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 2
        assert result.actions[0]["type"] == "hold"
        assert result.actions[1]["type"] == "hold"


# ---------------------------------------------------------------------------
# Type selector expansion (ACTN-03)
# ---------------------------------------------------------------------------

class TestTypeSelectorExpansion:
    """Test type selector commands resolve against WorldModel and expand."""

    def test_all_marines_resolves_to_correct_indices(self, translator, world):
        """Type selector 'all_marines' resolves to alive marine indices."""
        llm_output = json.dumps([{
            "type": "move",
            "select": "all_marines",
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        # World has marines at indices 3, 4, 5 (alive); 8 is dead
        assert len(result.actions) == 3
        indices = [a["unit_id"]["index"] for a in result.actions]
        assert indices == [3, 4, 5]  # sorted by index

    def test_idle_workers_filters_by_activity(self, translator, world):
        """Type selector 'idle_workers' only includes workers with idle activity."""
        llm_output = json.dumps([{
            "type": "gather",
            "select": "idle_workers",
            "resource_type": "minerals",
            "target_x": 5,
            "target_y": 45,
        }])
        result = translator.translate(llm_output, world)

        # Workers: index 0 (idle), index 1 (Gathering - NOT idle), index 2 (idle)
        assert len(result.actions) == 2
        indices = [a["unit_id"]["index"] for a in result.actions]
        assert indices == [0, 2]

    def test_all_army_excludes_workers(self, translator, world):
        """Type selector 'all_army' includes all non-Worker alive units."""
        llm_output = json.dumps([{
            "type": "move",
            "select": "all_army",
            "target_x": 60,
            "target_y": 60,
        }])
        result = translator.translate(llm_output, world)

        # Army: indices 3, 4, 5 (Marines), 6 (Marauder), 7 (Tank); 8 is dead
        assert len(result.actions) == 5
        indices = [a["unit_id"]["index"] for a in result.actions]
        assert indices == [3, 4, 5, 6, 7]

    def test_idle_army_filters_idle_non_workers(self, translator, world):
        """Type selector 'idle_army' includes non-Worker idle units only."""
        llm_output = json.dumps([{
            "type": "hold",
            "select": "idle_army",
        }])
        result = translator.translate(llm_output, world)

        # Army idle: 3 (idle), 5 (idle), 6 (idle), 7 (idle); 4 is Moving
        assert len(result.actions) == 4
        indices = [a["unit_id"]["index"] for a in result.actions]
        assert indices == [3, 5, 6, 7]

    def test_unknown_selector_produces_failed_entry(self, translator, world):
        """Unknown selector string is rejected with reason 'unknown_selector'."""
        llm_output = json.dumps([{
            "type": "move",
            "select": "all_medics",
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "unknown_selector"

    def test_selector_with_no_matching_units(self, translator, world):
        """Valid selector that matches no units produces no commands (not a failure)."""
        llm_output = json.dumps([{
            "type": "move",
            "select": "all_firebats",
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        # No firebats exist, so no commands generated but also no failure
        assert len(result.actions) == 0
        assert len(result.failed) == 0

    def test_selector_excludes_enemy_units(self, translator, world):
        """Type selectors only include units from my_team."""
        llm_output = json.dumps([{
            "type": "move",
            "select": "all_workers",
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        # Only my workers (indices 0, 1, 2), NOT enemy worker (team 1, index 1)
        assert len(result.actions) == 3
        for a in result.actions:
            assert a["unit_id"]["team"] == 0


# ---------------------------------------------------------------------------
# Validation: unit existence and alive (ACTN-04)
# ---------------------------------------------------------------------------

class TestUnitValidation:
    """Test that unit commands are validated against WorldModel state."""

    def test_dead_unit_command_rejected(self, translator, world):
        """Command targeting a dead unit is rejected."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 0, "index": 8},
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "unit_not_found_or_dead"

    def test_nonexistent_unit_rejected(self, translator, world):
        """Command targeting non-existent unit index is rejected."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 0, "index": 99},
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "unit_not_found_or_dead"

    def test_alive_unit_command_accepted(self, translator, world):
        """Command targeting alive unit passes validation."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 0, "index": 3},
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "move"

    def test_unit_team_forced_to_my_team(self, translator, world):
        """Unit team is forced to my_team regardless of what LLM sent."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 99, "index": 3},
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["unit_id"]["team"] == 0

    def test_attack_own_unit_rejected(self, translator, world):
        """Attack targeting own team is rejected."""
        llm_output = json.dumps([{
            "type": "attack",
            "unit_id": {"team": 0, "index": 3},
            "target_id": {"team": 0, "index": 5},
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "cannot_attack_own_unit"


# ---------------------------------------------------------------------------
# Validation: coordinate clamping (ACTN-04)
# ---------------------------------------------------------------------------

class TestCoordinateClamping:
    """Test that out-of-bounds coordinates are clamped."""

    def test_out_of_bounds_coordinates_clamped(self, translator, world):
        """Coordinates beyond map bounds are clamped to 0..95."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 0, "index": 3},
            "target_x": 200,
            "target_y": -5,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["target_x"] == 95  # clamped from 200
        assert result.actions[0]["target_y"] == 0   # clamped from -5

    def test_valid_coordinates_unchanged(self, translator, world):
        """Valid coordinates are not modified."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 0, "index": 3},
            "target_x": 50,
            "target_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert result.actions[0]["target_x"] == 50
        assert result.actions[0]["target_y"] == 50


# ---------------------------------------------------------------------------
# Validation: building existence (ACTN-04)
# ---------------------------------------------------------------------------

class TestBuildingValidation:
    """Test that building commands are validated against WorldModel."""

    def test_nonexistent_building_rejected(self, translator, world):
        """Command targeting non-existent building_id is rejected."""
        llm_output = json.dumps([{
            "type": "produce",
            "building_id": 999,
            "unit_type": "Marine",
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "building_not_found"

    def test_enemy_building_rejected(self, translator, world):
        """Command targeting enemy building is rejected."""
        llm_output = json.dumps([{
            "type": "produce",
            "building_id": 100,
            "unit_type": "Marine",
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "building_not_found"

    def test_own_building_accepted(self, translator, world):
        """Command targeting own building passes validation."""
        llm_output = json.dumps([{
            "type": "produce",
            "building_id": 2,
            "unit_type": "Marine",
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "produce"


# ---------------------------------------------------------------------------
# Validation: affordability + running resource balance (Pitfall 5)
# ---------------------------------------------------------------------------

class TestAffordability:
    """Test affordability checks with running resource balance."""

    def test_produce_checks_affordability(self, translator, world):
        """Produce command that is affordable passes validation."""
        # Marine costs 50m, world has 500m
        llm_output = json.dumps([{
            "type": "produce",
            "building_id": 2,
            "unit_type": "Marine",
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.failed == []

    def test_produce_unaffordable_rejected(self, translator, world):
        """Produce command that exceeds resources is rejected."""
        world.minerals = 30  # Not enough for Marine (50m)
        llm_output = json.dumps([{
            "type": "produce",
            "building_id": 2,
            "unit_type": "Marine",
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "cannot_afford"

    def test_running_balance_prevents_double_spending(self, translator, world):
        """Two produce commands: first passes, second fails if not enough minerals."""
        world.minerals = 80  # Enough for 1 Marine (50m), not 2 (100m)
        llm_output = json.dumps([
            {"type": "produce", "building_id": 2, "unit_type": "Marine"},
            {"type": "produce", "building_id": 2, "unit_type": "Marine"},
        ])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1  # First passes
        assert len(result.failed) == 1   # Second fails
        assert result.failed[0][1] == "cannot_afford"

    def test_running_balance_gas_check(self, translator, world):
        """Running balance tracks gas costs too."""
        world.minerals = 300
        world.gas = 30  # Scout costs 50m+25g, only enough for 1
        llm_output = json.dumps([
            {"type": "produce", "building_id": 2, "unit_type": "Scout"},
            {"type": "produce", "building_id": 2, "unit_type": "Scout"},
        ])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert len(result.failed) == 1
        assert result.failed[0][1] == "cannot_afford"

    def test_running_balance_supply_check(self, translator, world):
        """Running balance tracks supply costs."""
        world.supply_used = 19
        world.supply_cap = 20  # Only 1 supply left
        world.minerals = 500
        llm_output = json.dumps([
            {"type": "produce", "building_id": 2, "unit_type": "Marine"},  # 1 supply
            {"type": "produce", "building_id": 2, "unit_type": "Marine"},  # 1 supply -- exceeds
        ])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert len(result.failed) == 1
        assert result.failed[0][1] == "cannot_afford"

    def test_build_command_affordability(self, translator, world):
        """Build command checks affordability for buildings."""
        world.minerals = 100  # Barracks costs 150m
        llm_output = json.dumps([{
            "type": "build",
            "unit_id": {"team": 0, "index": 0},
            "building_type": "Barracks",
            "position_x": 20,
            "position_y": 20,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "cannot_afford"


# ---------------------------------------------------------------------------
# Building spiral search (ACTN-05)
# ---------------------------------------------------------------------------

class TestBuildingSpiralSearch:
    """Test building placement with spiral search fallback."""

    def test_build_at_valid_position(self, translator, world):
        """Build command at a valid empty position succeeds without spiral search."""
        llm_output = json.dumps([{
            "type": "build",
            "unit_id": {"team": 0, "index": 0},
            "building_type": "SupplyDepot",
            "position_x": 30,
            "position_y": 30,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
        assert result.actions[0]["position_x"] == 30
        assert result.actions[0]["position_y"] == 30

    def test_build_at_blocked_position_uses_spiral(self, translator, world):
        """Build at a position blocked by existing building triggers spiral search."""
        # TownHall is at (5, 47) with 3x3 footprint. Try to build on top of it.
        llm_output = json.dumps([{
            "type": "build",
            "unit_id": {"team": 0, "index": 0},
            "building_type": "SupplyDepot",
            "position_x": 5,
            "position_y": 47,
        }])
        result = translator.translate(llm_output, world)

        # Should find a nearby valid position via spiral search
        assert len(result.actions) == 1
        px = result.actions[0]["position_x"]
        py = result.actions[0]["position_y"]
        # Position should be different from the blocked one
        assert (px, py) != (5, 47)
        # Position should be within 10 tiles of original
        assert abs(px - 5) <= 10
        assert abs(py - 47) <= 10

    def test_build_no_valid_placement_fails(self, translator, world):
        """Build command with no valid position within 10 tiles fails."""
        # Fill the area with buildings to block all positions
        for x_off in range(-10, 11, 2):
            for y_off in range(-10, 11, 2):
                world.buildings.append(
                    BuildingState(
                        building_id=200 + (x_off + 10) * 21 + (y_off + 10),
                        building_type="SupplyDepot",
                        x=50 + x_off,
                        y=50 + y_off,
                        hp=400, max_hp=400, team=0,
                        is_constructing=False, construction_progress=100,
                    )
                )
        llm_output = json.dumps([{
            "type": "build",
            "unit_id": {"team": 0, "index": 0},
            "building_type": "SupplyDepot",
            "position_x": 50,
            "position_y": 50,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 0
        assert len(result.failed) == 1
        assert result.failed[0][1] == "no_valid_placement"


# ---------------------------------------------------------------------------
# validate_single() for streaming
# ---------------------------------------------------------------------------

class TestValidateSingle:
    """Test the validate_single() method for streaming integration."""

    def test_validates_valid_action(self, translator, world):
        """Valid action passes single validation."""
        action = {"type": "move", "unit_id": {"team": 0, "index": 3},
                  "target_x": 50, "target_y": 50}
        validated, error = translator.validate_single(action, world)

        assert validated is not None
        assert validated["type"] == "move"
        assert error is None

    def test_rejects_dead_unit(self, translator, world):
        """Single validation rejects dead unit."""
        action = {"type": "move", "unit_id": {"team": 0, "index": 8},
                  "target_x": 50, "target_y": 50}
        validated, error = translator.validate_single(action, world)

        assert validated is None
        assert error == "unit_not_found_or_dead"

    def test_rejects_nonexistent_building(self, translator, world):
        """Single validation rejects non-existent building."""
        action = {"type": "produce", "building_id": 999, "unit_type": "Marine"}
        validated, error = translator.validate_single(action, world)

        assert validated is None
        assert error == "building_not_found"

    def test_validates_building_action(self, translator, world):
        """Valid building action passes single validation."""
        action = {"type": "produce", "building_id": 2, "unit_type": "Marine"}
        validated, error = translator.validate_single(action, world)

        assert validated is not None
        assert error is None

    def test_rejects_invalid_format(self, translator, world):
        """Invalid action format is rejected."""
        action = {"garbage": True}
        validated, error = translator.validate_single(action, world)

        assert validated is None
        assert error == "invalid_action_format"


# ---------------------------------------------------------------------------
# Pass-through / no decision-making (ACTN-08)
# ---------------------------------------------------------------------------

class TestPassThrough:
    """Verify no game decisions are made -- only translation."""

    def test_unknown_action_type_passes_through(self, translator, world):
        """Unknown action types pass through (server will handle)."""
        llm_output = json.dumps([{"type": "dance", "unit_id": {"team": 0, "index": 1}}])
        result = translator.translate(llm_output, world)

        # Unknown types are not in UNIT_ACTIONS or BUILDING_ACTIONS,
        # so they pass through without validation
        assert len(result.actions) == 1
        assert result.actions[0]["type"] == "dance"

    def test_no_extra_actions_added(self, translator, world):
        """Translator must not generate commands the LLM didn't specify."""
        llm_output = json.dumps([{
            "type": "move",
            "unit_id": {"team": 0, "index": 3},
            "target_x": 10,
            "target_y": 20,
        }])
        result = translator.translate(llm_output, world)

        assert len(result.actions) == 1
