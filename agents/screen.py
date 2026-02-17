"""Screen Renderer -- transforms WorldModel state into LLM-readable text screen.

This is Layer 2 of the three-layer LLM game client architecture:
  Layer 1: WorldModel (state tracking)  -- agents/world_model.py
  Layer 2: Screen Renderer (LLM-readable output)  <-- this file
  Layer 3: Action Translator (command expansion)  -- Phase 23

The Screen Renderer produces a structured text "screen" that the LLM sees
every time it is called. It consumes gap log and failed commands (consume-
and-reset pattern) so each screen shows exactly what happened since the
last LLM call.
"""

from __future__ import annotations

try:
    from agents.world_model import (
        WorldModel, BuildingState, ProductionQueueState,
    )
except ImportError:
    from world_model import (
        WorldModel, BuildingState, ProductionQueueState,
    )


# Production building types that can produce units
PRODUCTION_BUILDING_TYPES = {"TownHall", "Barracks", "Armory", "TechLab"}


class ScreenRenderer:
    """Transforms WorldModel state into LLM-readable text screen (Layer 2)."""

    def render(self, world: WorldModel, tracker) -> str:
        """Produce the full screen text for the LLM.

        Consumes gap log and failed commands (consume-and-reset).
        Must be called exactly once per LLM call.
        """
        # Consume accumulated data (resets for next cycle).
        # These are stored for use by future render sections (Plans 22-02/22-03).
        gap_entries = world.consume_gap_log()
        failed_cmds = world.consume_failed_commands()

        sections = []
        sections.append(self._render_header(world))
        sections.append(self._render_resources(world))
        # Placeholder sections for gap log, units, enemies, fog, can_afford,
        # and failed commands will be added by Plans 22-02 and 22-03.
        sections.append(self._render_my_buildings(world))
        return "\n\n".join(s for s in sections if s)

    # ------------------------------------------------------------------
    # Header (SCRN-08)
    # ------------------------------------------------------------------

    def _render_header(self, world: WorldModel) -> str:
        """Render the screen header with tick, elapsed time, and time since last look."""
        elapsed_sec = world.tick / 10.0
        minutes = int(elapsed_sec) // 60
        seconds = int(elapsed_sec) % 60

        if world.last_decision_tick == 0:
            since_last = "first look"
        else:
            since_last_sec = (world.tick - world.last_decision_tick) / 10.0
            since_last = f"{since_last_sec:.1f}s since last look"

        return f"=== MOLTBOTS (Tick {world.tick} | {minutes:02d}:{seconds:02d} elapsed | {since_last}) ==="

    # ------------------------------------------------------------------
    # Resources (SCRN-01)
    # ------------------------------------------------------------------

    def _render_resources(self, world: WorldModel) -> str:
        """Render the resource line with income rates."""
        m_rate = (
            f"+{world.minerals_per_sec:.0f}"
            if world.minerals_per_sec >= 0
            else f"{world.minerals_per_sec:.0f}"
        )
        g_rate = (
            f"+{world.gas_per_sec:.0f}"
            if world.gas_per_sec >= 0
            else f"{world.gas_per_sec:.0f}"
        )
        return (
            f"RESOURCES: Minerals {world.minerals} ({m_rate}/sec) "
            f"| Gas {world.gas} ({g_rate}/sec) "
            f"| Supply {world.supply_used}/{world.supply_cap}"
        )

    # ------------------------------------------------------------------
    # My Buildings (SCRN-07)
    # ------------------------------------------------------------------

    def _render_my_buildings(self, world: WorldModel) -> str:
        """Render the player's buildings with production progress and time remaining."""
        my_buildings = [b for b in world.buildings if b.team == world.my_team]
        if not my_buildings:
            return ""

        # Build a lookup from building_id to its production queue
        pq_by_building: dict[int, ProductionQueueState] = {}
        for pq in world.production_queues:
            if pq.queue:
                pq_by_building[pq.building_id] = pq

        lines = ["YOUR BUILDINGS:"]
        for b in my_buildings:
            base = f"  {b.building_type}[{b.building_id}] at ({b.x},{b.y})"

            if b.is_constructing:
                # Building under construction
                lines.append(f"{base} -- constructing ({b.construction_progress}%)")
            elif b.building_type in PRODUCTION_BUILDING_TYPES:
                # Production building -- check for active queue
                pq = pq_by_building.get(b.building_id)
                if pq and pq.queue:
                    unit_type = pq.queue[0]
                    progress = pq.current_progress
                    if pq.ticks_remaining is not None:
                        time_left = round(pq.ticks_remaining / 10)
                        lines.append(
                            f"{base} -- producing {unit_type} ({progress}%, ~{time_left}s left)"
                        )
                    else:
                        lines.append(
                            f"{base} -- producing {unit_type} ({progress}%)"
                        )
                else:
                    # Production building with no active queue and not constructing
                    lines.append(f"{base} -- idle")
            else:
                # Non-production building, complete
                if b.hp < b.max_hp:
                    lines.append(f"{base} -- {b.hp}/{b.max_hp} HP")
                else:
                    lines.append(base)

        return "\n".join(lines)
