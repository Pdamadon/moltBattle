"""Unit tests for agents.decision_logger module.

Covers: record creation, ID incrementing, metrics accumulation,
summary computation (including edge cases), command tracing,
JSONL file output, directory creation, and emergency call counting.
"""

import json
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", ".."))
from agents.decision_logger import DecisionLogger, DecisionRecord, MatchMetrics


# ------------------------------------------------------------------
# Helpers
# ------------------------------------------------------------------

def _log_one_decision(
    logger: DecisionLogger,
    tick: int = 100,
    is_emergency: bool = False,
    urgency: str = "economy",
    prompt_length: int = 500,
    reasoning: str = "build more workers",
    actions_issued: list | None = None,
    actions_failed: list | None = None,
    latency_total: float = 2.0,
    latency_first_action: float | None = None,
    response_length: int = 200,
) -> int:
    """Helper: log a complete begin+end decision cycle."""
    did = logger.begin_decision(tick, is_emergency, urgency, prompt_length)
    logger.end_decision(
        reasoning=reasoning,
        actions_issued=actions_issued if actions_issued is not None else [{"type": "build"}],
        actions_failed=actions_failed if actions_failed is not None else [],
        latency_total=latency_total,
        latency_first_action=latency_first_action,
        response_length=response_length,
    )
    return did


# ------------------------------------------------------------------
# Tests
# ------------------------------------------------------------------

class TestBeginEndDecision:
    """Test 1: begin_decision / end_decision lifecycle."""

    def test_begin_end_decision(self):
        logger = DecisionLogger()
        did = logger.begin_decision(
            tick=50, is_emergency=False, urgency="economy", prompt_length=1000
        )
        assert did == 0
        assert logger.current_decision_id == 0

        logger.end_decision(
            reasoning="expand base",
            actions_issued=[{"type": "build", "target": "hatchery"}],
            actions_failed=[],
            latency_total=1.5,
            latency_first_action=0.8,
            response_length=300,
        )

        assert len(logger._decisions) == 1
        rec = logger._decisions[0]
        assert rec.decision_id == 0
        assert rec.tick == 50
        assert rec.is_emergency is False
        assert rec.urgency == "economy"
        assert rec.reasoning == "expand base"
        assert rec.actions_issued == [{"type": "build", "target": "hatchery"}]
        assert rec.actions_failed == []
        assert rec.latency_total_sec == 1.5
        assert rec.latency_first_action_sec == 0.8
        assert rec.prompt_length == 1000
        assert rec.response_length == 300


class TestDecisionIdIncrements:
    """Test 2: decision IDs increment monotonically."""

    def test_decision_id_increments(self):
        logger = DecisionLogger()
        ids = []
        for i in range(3):
            did = _log_one_decision(logger, tick=100 + i)
            ids.append(did)
        assert ids == [0, 1, 2]


class TestMetricsAccumulation:
    """Test 3: MatchMetrics accumulates across decisions."""

    def test_metrics_accumulation(self):
        logger = DecisionLogger()

        _log_one_decision(
            logger, latency_total=1.0,
            actions_issued=[{"type": "build"}, {"type": "move"}],
            actions_failed=[{"type": "bad"}],
        )
        _log_one_decision(
            logger, latency_total=2.0,
            actions_issued=[{"type": "attack"}],
            actions_failed=[],
        )
        _log_one_decision(
            logger, latency_total=3.0,
            actions_issued=[],
            actions_failed=[{"type": "oops"}, {"type": "oops2"}],
        )

        m = logger.metrics
        assert m.total_decisions == 3
        assert m.total_commands_issued == 3  # 2 + 1 + 0
        assert m.total_commands_failed == 3  # 1 + 0 + 2
        assert m.latencies == [1.0, 2.0, 3.0]


class TestMetricsSummaryDict:
    """Test 4: summary_dict computes correct statistics."""

    def test_metrics_summary_dict(self):
        m = MatchMetrics(
            total_decisions=5,
            total_commands_issued=10,
            total_commands_failed=2,
            latencies=[1.0, 2.0, 3.0, 4.0, 5.0],
            emergency_calls=1,
        )
        s = m.summary_dict()

        assert s["latency_mean_sec"] == 3.0
        assert s["latency_median_sec"] == 3.0
        assert s["latency_max_sec"] == 5.0
        # p95 from quantiles(n=20) on [1,2,3,4,5]: interpolation yields 5.7
        assert s["latency_p95_sec"] == pytest.approx(5.7, abs=0.01)
        # invalid_action_rate = 2 / (10 + 2) = 1/6
        assert s["invalid_action_rate"] == pytest.approx(2 / 12)


class TestMetricsSummaryEmptyLatencies:
    """Test 5: empty latencies -> all latency stats 0.0."""

    def test_metrics_summary_empty_latencies(self):
        m = MatchMetrics()
        s = m.summary_dict()

        assert s["latency_mean_sec"] == 0.0
        assert s["latency_median_sec"] == 0.0
        assert s["latency_p95_sec"] == 0.0
        assert s["latency_max_sec"] == 0.0
        assert s["invalid_action_rate"] == 0.0


class TestMetricsSummarySingleLatency:
    """Test 6: single latency -> all stats equal that value."""

    def test_metrics_summary_single_latency(self):
        m = MatchMetrics(
            total_decisions=1,
            latencies=[4.2],
        )
        s = m.summary_dict()

        assert s["latency_mean_sec"] == 4.2
        assert s["latency_median_sec"] == 4.2
        assert s["latency_p95_sec"] == 4.2  # Fallback to max
        assert s["latency_max_sec"] == 4.2


class TestCommandTrace:
    """Test 7: record_command_sent stores trace entries."""

    def test_command_trace(self):
        logger = DecisionLogger()
        logger.record_command_sent(decision_id=0, action_type="build", unit_index=3, tick=100)
        logger.record_command_sent(decision_id=0, action_type="move", unit_index=1, tick=101)
        logger.record_command_sent(decision_id=1, action_type="attack", unit_index=5, tick=200)

        assert len(logger._command_trace) == 3
        assert logger._command_trace[0] == {
            "decision_id": 0, "action_type": "build", "unit_index": 3, "tick": 100,
        }
        assert logger._command_trace[1] == {
            "decision_id": 0, "action_type": "move", "unit_index": 1, "tick": 101,
        }
        assert logger._command_trace[2] == {
            "decision_id": 1, "action_type": "attack", "unit_index": 5, "tick": 200,
        }


class TestSaveJsonl:
    """Test 8: save() writes correct JSONL format."""

    def test_save_jsonl(self, tmp_path):
        logger = DecisionLogger(match_id="test-123", model_name="gpt-4", agent_name="bot")

        _log_one_decision(logger, tick=50, latency_total=1.0)
        _log_one_decision(logger, tick=100, latency_total=2.0)
        logger.record_command_sent(decision_id=0, action_type="build", unit_index=2, tick=55)

        result_path = logger.save(tmp_path)

        expected_path = tmp_path / "test-123_bot_decisions.jsonl"
        assert result_path == expected_path
        assert expected_path.exists()

        lines = expected_path.read_text().strip().split("\n")
        assert len(lines) == 4  # 2 decisions + 1 command_sent + 1 match_summary

        # Parse each line as JSON
        records = [json.loads(line) for line in lines]

        # Decision records
        assert records[0]["type"] == "decision"
        assert records[0]["decision_id"] == 0
        assert records[0]["tick"] == 50
        assert records[1]["type"] == "decision"
        assert records[1]["decision_id"] == 1
        assert records[1]["tick"] == 100

        # Command trace
        assert records[2]["type"] == "command_sent"
        assert records[2]["decision_id"] == 0
        assert records[2]["action_type"] == "build"

        # Match summary
        assert records[3]["type"] == "match_summary"
        assert records[3]["match_id"] == "test-123"
        assert records[3]["model_name"] == "gpt-4"
        assert "latency_mean_sec" in records[3]
        assert "invalid_action_rate" in records[3]
        assert "total_duration_ticks" in records[3]


class TestSaveCreatesDirectory:
    """Test 9: save() creates nested directories."""

    def test_save_creates_directory(self, tmp_path):
        nested = tmp_path / "sub" / "dir"
        logger = DecisionLogger(match_id="m1", agent_name="a1")

        _log_one_decision(logger)
        logger.save(nested)

        assert nested.exists()
        assert (nested / "m1_a1_decisions.jsonl").exists()


class TestEmergencyCallsCounted:
    """Test 10: emergency decisions increment emergency_calls."""

    def test_emergency_calls_counted(self):
        logger = DecisionLogger()

        _log_one_decision(logger, is_emergency=False)
        _log_one_decision(logger, is_emergency=False)
        _log_one_decision(logger, is_emergency=True)

        assert logger.metrics.emergency_calls == 1
