"""DecisionLogger -- records every LLM decision and match-level metrics.

This module provides the core decision-logging infrastructure for
benchmarking and replay analysis:
  - DecisionRecord: per-decision data (timing, actions, reasoning)
  - MatchMetrics: aggregate statistics across a match
  - DecisionLogger: orchestrates recording and JSONL serialization

Dependencies: BNCH-01 (decision logging), BNCH-02 (match metrics),
BNCH-03 (command traceability), BNCH-04 (replay decision history).

Self-contained module -- stdlib only, testable in isolation.
"""

from __future__ import annotations

import json
import logging
import statistics
import time
from dataclasses import asdict, dataclass, field
from pathlib import Path

logger = logging.getLogger(__name__)


@dataclass
class DecisionRecord:
    """One LLM decision -- everything needed for post-match analysis."""

    decision_id: int  # Monotonically increasing per match
    tick: int  # Game tick when LLM was called
    timestamp: float  # time.monotonic() at call start
    is_emergency: bool  # True if interrupt/emergency re-call
    urgency: str  # "combat" / "alert" / "economy"
    reasoning: str  # Extracted reasoning text (empty for streaming)
    actions_issued: list[dict]  # Validated actions that were queued
    actions_failed: list[dict]  # Actions that failed validation
    latency_total_sec: float  # Total time for LLM call
    latency_first_action_sec: float | None  # Time to first valid action (streaming)
    prompt_length: int  # Character count of observation/prompt
    response_length: int  # Character count of raw LLM response


@dataclass
class MatchMetrics:
    """Aggregate statistics accumulated across a match."""

    total_decisions: int = 0
    total_commands_issued: int = 0
    total_commands_failed: int = 0
    latencies: list[float] = field(default_factory=list)
    emergency_calls: int = 0

    def summary_dict(self) -> dict:
        """Compute summary statistics for the match.

        Returns a dict with latency_mean_sec, latency_median_sec,
        latency_p95_sec, latency_max_sec, and invalid_action_rate.
        """
        if not self.latencies:
            latency_mean = 0.0
            latency_median = 0.0
            latency_p95 = 0.0
            latency_max = 0.0
        else:
            latency_mean = statistics.mean(self.latencies)
            latency_median = statistics.median(self.latencies)
            latency_max = max(self.latencies)
            # statistics.quantiles requires at least 2 data points
            if len(self.latencies) >= 2:
                latency_p95 = statistics.quantiles(self.latencies, n=20)[-1]
            else:
                latency_p95 = latency_max

        total_actions = self.total_commands_issued + self.total_commands_failed
        invalid_action_rate = (
            self.total_commands_failed / total_actions if total_actions > 0 else 0.0
        )

        return {
            "total_decisions": self.total_decisions,
            "total_commands_issued": self.total_commands_issued,
            "total_commands_failed": self.total_commands_failed,
            "emergency_calls": self.emergency_calls,
            "latency_mean_sec": latency_mean,
            "latency_median_sec": latency_median,
            "latency_p95_sec": latency_p95,
            "latency_max_sec": latency_max,
            "invalid_action_rate": invalid_action_rate,
        }


class DecisionLogger:
    """Records LLM decisions and command traces, serialises to JSONL."""

    def __init__(
        self,
        match_id: str = "",
        model_name: str = "",
        agent_name: str = "",
    ):
        self._decisions: list[DecisionRecord] = []
        self._command_trace: list[dict] = []  # {decision_id, tick, action_type, unit_index}
        self._metrics = MatchMetrics()
        self._next_id: int = 0
        self._pending: dict | None = None  # Partial record awaiting end_decision
        self.match_id = match_id
        self.model_name = model_name
        self.agent_name = agent_name

    # ------------------------------------------------------------------
    # Decision lifecycle
    # ------------------------------------------------------------------

    def begin_decision(
        self,
        tick: int,
        is_emergency: bool,
        urgency: str,
        prompt_length: int,
    ) -> int:
        """Start a new decision. Returns the decision_id."""
        did = self._next_id
        self._next_id += 1
        self._pending = {
            "decision_id": did,
            "tick": tick,
            "timestamp": time.monotonic(),
            "is_emergency": is_emergency,
            "urgency": urgency,
            "prompt_length": prompt_length,
        }
        return did

    @property
    def current_decision_id(self) -> int:
        """The most recently begun decision_id."""
        return self._next_id - 1

    def end_decision(
        self,
        reasoning: str,
        actions_issued: list[dict],
        actions_failed: list[dict],
        latency_total: float,
        latency_first_action: float | None,
        response_length: int,
    ) -> None:
        """Complete the pending decision and update metrics."""
        if self._pending is None:
            logger.warning("end_decision called without begin_decision")
            return

        record = DecisionRecord(
            decision_id=self._pending["decision_id"],
            tick=self._pending["tick"],
            timestamp=self._pending["timestamp"],
            is_emergency=self._pending["is_emergency"],
            urgency=self._pending["urgency"],
            reasoning=reasoning,
            actions_issued=actions_issued,
            actions_failed=actions_failed,
            latency_total_sec=latency_total,
            latency_first_action_sec=latency_first_action,
            prompt_length=self._pending["prompt_length"],
            response_length=response_length,
        )
        self._decisions.append(record)

        # Update aggregate metrics
        self._metrics.total_decisions += 1
        self._metrics.latencies.append(latency_total)
        self._metrics.total_commands_issued += len(actions_issued)
        self._metrics.total_commands_failed += len(actions_failed)
        if record.is_emergency:
            self._metrics.emergency_calls += 1

        self._pending = None

    # ------------------------------------------------------------------
    # Command traceability (BNCH-03)
    # ------------------------------------------------------------------

    def record_command_sent(
        self,
        decision_id: int,
        action_type: str,
        unit_index: int,
        tick: int,
    ) -> None:
        """Link a sent command back to its originating decision."""
        self._command_trace.append(
            {
                "decision_id": decision_id,
                "action_type": action_type,
                "unit_index": unit_index,
                "tick": tick,
            }
        )

    # ------------------------------------------------------------------
    # Serialisation
    # ------------------------------------------------------------------

    def save(self, output_dir: str | Path) -> Path:
        """Write JSONL file with decisions, command traces, and summary.

        Returns the path to the written file.
        """
        out = Path(output_dir)
        out.mkdir(parents=True, exist_ok=True)

        filename = f"{self.match_id}_{self.agent_name}_decisions.jsonl"
        filepath = out / filename

        with open(filepath, "w", encoding="utf-8") as f:
            # Decision records
            for rec in self._decisions:
                line = asdict(rec)
                line["type"] = "decision"
                f.write(json.dumps(line) + "\n")

            # Command trace records
            for cmd in self._command_trace:
                line = dict(cmd)
                line["type"] = "command_sent"
                f.write(json.dumps(line) + "\n")

            # Match summary (final line)
            # Compute tick duration from first to last decision
            if self._decisions:
                tick_min = min(d.tick for d in self._decisions)
                tick_max = max(d.tick for d in self._decisions)
                total_ticks = tick_max - tick_min
            else:
                total_ticks = 0

            summary = {
                "type": "match_summary",
                "match_id": self.match_id,
                "model_name": self.model_name,
                "total_duration_ticks": total_ticks,
            }
            summary.update(self._metrics.summary_dict())
            f.write(json.dumps(summary) + "\n")

        logger.info("Saved decision log: %s (%d decisions)", filepath, len(self._decisions))
        return filepath

    # ------------------------------------------------------------------
    # Accessors (for testing / integration)
    # ------------------------------------------------------------------

    @property
    def metrics(self) -> MatchMetrics:
        """Read-only access to accumulated metrics."""
        return self._metrics

    @property
    def decisions(self) -> list[DecisionRecord]:
        """Read-only access to decision records."""
        return list(self._decisions)
