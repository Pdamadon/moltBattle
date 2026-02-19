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

# Cost lookup table for CAN AFFORD display (SCRN-04)
# Maps unit/building names to human-readable cost strings.
COST_TABLE = {
    "Worker": "50m",
    "Marine": "50m",
    "Scout": "50m+25g",
    "Marauder": "100m+25g",
    "Firebat": "75m+50g",
    "Tank": "150m+50g",
    "Disruptor": "100m+100g",
    "Sniper": "75m+75g",
    "TownHall": "400m",
    "Barracks": "150m",
    "Armory": "200m+50g",
    "TechLab": "200m+100g",
    "Refinery": "75m",
    "SupplyDepot": "100m",
    "Turret": "100m",
    "Watchtower": "75m",
}


class ScreenRenderer:
    """Transforms WorldModel state into LLM-readable text screen (Layer 2)."""

    def render_emergency(self, world: WorldModel, tracker, interrupt_reason: str) -> str:
        """Produce a focused emergency prompt for interrupt scenarios.

        Includes ONLY: header, resources, interrupt alert, army units, and
        visible enemies.  Omits gap log, fog memory, workers, can-afford,
        and failed commands to keep the prompt ~40% of a full screen.

        Does NOT consume gap_log or failed_commands -- those are consumed
        only by render() on the next full call.
        """
        sections: list[str] = []
        sections.append(self._render_header(world))
        sections.append(self._render_resources(world))

        # Prominent interrupt alert
        sections.append(f"!!! INTERRUPT: {interrupt_reason} !!!")

        # Army units only (no workers)
        army_section = self._render_army_only(world, tracker)
        if army_section:
            sections.append(army_section)

        # Visible enemies (same as full render)
        enemies_section = self._render_enemies(world)
        if enemies_section:
            sections.append(enemies_section)

        return "\n\n".join(s for s in sections if s)

    def _render_army_only(self, world: WorldModel, tracker) -> str:
        """Render only army units (non-Worker) for emergency prompts."""
        army = [
            u for u in world.units
            if u.unit_id.get("team") == world.my_team and u.alive and u.unit_type != "worker"
        ]
        if not army:
            return "YOUR ARMY:\n  (none)"

        lines = [f"YOUR ARMY ({len(army)}):"]
        army_sorted = sorted(army, key=lambda u: u.unit_id.get("index", 0))
        for u in army_sorted:
            idx = u.unit_id.get("index", "?")
            pos = f"({u.x},{u.y})"
            activity_desc = self._army_activity_desc(u)
            base = f"  [{idx}] {u.unit_type} at {pos} -- {activity_desc}"
            if u.hp < u.max_hp:
                base += f" ({u.hp}/{u.max_hp} HP)"
            lines.append(base)
        return "\n".join(lines)

    def render(self, world: WorldModel, tracker) -> str:
        """Produce the full screen text for the LLM.

        Consumes gap log and failed commands (consume-and-reset).
        Must be called exactly once per LLM call.
        """
        # Consume accumulated data (resets for next cycle).
        gap_entries = world.consume_gap_log()
        failed_cmds = world.consume_failed_commands()

        sections = []
        sections.append(self._render_header(world))
        sections.append(self._render_resources(world))

        if gap_entries:
            rendered_gap = self._render_gap_log(world, gap_entries)
            if rendered_gap:
                sections.append(rendered_gap)

        sections.append(self._render_my_units(world, tracker))
        sections.append(self._render_my_buildings(world))
        sections.append(self._render_can_afford(world))
        sections.append(self._render_enemies(world))
        sections.append(self._render_fog_memory(world))

        if failed_cmds:
            sections.append(self._render_failed_commands(failed_cmds))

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
    # Gap Log (SCRN-02)
    # ------------------------------------------------------------------

    # Priority for sorting within the same tick: combat first, then events,
    # then production, then vision changes, then control points.
    _TYPE_PRIORITY = {
        "unit_died": 0, "building_destroyed": 0,
        "event": 1,
        "unit_spawned": 2, "building_completed": 2, "building_started": 2,
        "unit_fogged": 3, "unit_returned": 3,
        "cp_changed": 4,
        "command_failed": 9,
    }

    # Server event types that duplicate state transitions -- skip these.
    _SKIP_EVENT_TYPES = {
        "unit_died", "unit_produced", "building_complete",
        "building_destroyed", "objective_captured", "objective_neutralized",
    }

    def _render_gap_log(self, world: WorldModel, gap_entries: list) -> str:
        """Render the gap log section showing what happened since last LLM call.

        Deduplicates server events that overlap with state transitions.
        Sorts entries chronologically by tick, then by type priority.
        Returns empty string if no renderable entries remain.
        """
        lines: list[str] = []

        # Sort entries: by tick ascending, then by type priority
        sorted_entries = sorted(
            gap_entries,
            key=lambda e: (e.tick, self._TYPE_PRIORITY.get(e.entry_type, 5)),
        )

        for entry in sorted_entries:
            desc = self._format_gap_entry(world, entry)
            if desc:
                lines.append(f"  - {desc}")

        if not lines:
            return ""

        return "WHAT HAPPENED SINCE LAST LOOK:\n" + "\n".join(lines)

    def _format_gap_entry(self, world: WorldModel, entry) -> str:
        """Format a single gap log entry into a human-readable description.

        Returns empty string for entries that should be skipped (duplicates,
        command_failed handled elsewhere).
        """
        et = entry.entry_type
        data = entry.data

        # Skip command_failed -- handled by _render_failed_commands()
        if et == "command_failed":
            return ""

        # Server events: only render non-duplicate event types
        if et == "event":
            return self._format_server_event(data)

        # State transitions: always render
        if et == "unit_spawned":
            return self._format_unit_spawned(world, data)
        if et == "unit_died":
            return self._format_unit_died(world, data)
        if et == "unit_fogged":
            return self._format_unit_fogged(world, data)
        if et == "unit_returned":
            return self._format_unit_returned(world, data)
        if et == "building_started":
            return self._format_building_started(world, data)
        if et == "building_completed":
            return self._format_building_completed(data)
        if et == "building_destroyed":
            return self._format_building_destroyed(data)
        if et == "cp_changed":
            return self._format_cp_changed(data)

        return ""

    def _format_server_event(self, data: dict) -> str:
        """Format a server event, skipping those that duplicate state transitions."""
        event_type = data.get("event_type", "")
        if event_type in self._SKIP_EVENT_TYPES:
            return ""

        # Unwrap serde externally-tagged enum envelope.
        # data["data"] is {"VariantName": {actual_fields...}} from serde.
        raw_data = data.get("data", {})
        # Try to unwrap the single-key envelope; fall back to raw_data itself
        if isinstance(raw_data, dict) and len(raw_data) == 1:
            event_data = next(iter(raw_data.values()))
            if not isinstance(event_data, dict):
                event_data = raw_data
        else:
            event_data = raw_data

        if event_type == "unit_under_attack":
            uid = event_data.get("unit_id", {})
            index = uid.get("index", "?")
            # Look up unit type from observation data if possible
            return f"Unit[{index}] is under attack!"

        if event_type == "building_under_attack":
            bid = event_data.get("building_id", "?")
            return f"Building[{bid}] is under attack!"

        if event_type == "target_lost":
            uid = event_data.get("unit_id", {})
            index = uid.get("index", "?")
            return f"Unit[{index}] lost its target, now idle"

        if event_type == "upgrade_complete":
            upgrade_type = event_data.get("upgrade_type", "upgrade")
            return f"{upgrade_type} research complete"

        if event_type == "worker_reassigned":
            uid = event_data.get("unit_id", {})
            index = uid.get("index", "?")
            return f"Worker[{index}] reassigned"

        if event_type == "mineral_patch_depleted":
            return "Mineral patch depleted"

        # Unknown event type -- skip to avoid noise
        return ""

    def _format_unit_spawned(self, world: WorldModel, data: dict) -> str:
        """Format a unit_spawned state transition."""
        team = data.get("team", "")
        key = data.get("key", "")
        unit = self._lookup_unit_by_key(world, key)

        if team == "mine":
            if unit:
                return f"New {unit.unit_type} spawned"
            return f"New unit spawned (key: {key})"
        else:
            if unit:
                return f"Enemy {unit.unit_type} appeared at ({unit.x},{unit.y})"
            return f"Enemy unit appeared (key: {key})"

    def _format_unit_died(self, world: WorldModel, data: dict) -> str:
        """Format a unit_died state transition."""
        team = data.get("team", "")
        key = data.get("key", "")
        unit = self._lookup_unit_by_key(world, key, include_dead=True)

        if team == "mine":
            if unit:
                return f"Your {unit.unit_type} died (key: {key})"
            return f"Your unit died (key: {key})"
        else:
            if unit:
                return f"Enemy {unit.unit_type} died"
            return "Enemy unit died"

    def _format_unit_fogged(self, world: WorldModel, data: dict) -> str:
        """Format a unit_fogged state transition."""
        key = data.get("key", "")
        # Check fog memory for last position
        fog_entry = world.fog_memory.get(key)
        if fog_entry:
            d = fog_entry.data
            return (
                f"Enemy {d.get('unit_type', 'unit')} left vision "
                f"(last at ({d.get('x', '?')},{d.get('y', '?')}))"
            )
        return "Enemy unit left vision"

    def _format_unit_returned(self, world: WorldModel, data: dict) -> str:
        """Format a unit_returned state transition."""
        key = data.get("key", "")
        unit = self._lookup_unit_by_key(world, key)
        if unit:
            return f"Enemy {unit.unit_type} re-sighted at ({unit.x},{unit.y})"
        return "Enemy unit re-sighted"

    def _format_building_started(self, world: WorldModel, data: dict) -> str:
        """Format a building_started state transition."""
        btype = data.get("building_type", "building")
        team = data.get("team")
        if team == world.my_team:
            return f"Building started: {btype}"
        return f"Enemy building started: {btype}"

    def _format_building_completed(self, data: dict) -> str:
        """Format a building_completed state transition."""
        btype = data.get("building_type", "building")
        key = data.get("key", "")
        bid = key.split(":")[1] if ":" in key else "?"
        return f"Building complete: {btype}[{bid}]"

    def _format_building_destroyed(self, data: dict) -> str:
        """Format a building_destroyed state transition."""
        btype = data.get("building_type", "building")
        return f"Building destroyed: {btype}"

    def _format_cp_changed(self, data: dict) -> str:
        """Format a cp_changed state transition."""
        cp_id = data.get("cp_id", "?")
        from_team = data.get("from")
        to_team = data.get("to")
        from_str = f"Team {from_team}" if from_team is not None else "Neutral"
        to_str = f"Team {to_team}" if to_team is not None else "Neutral"
        return f"Control point {cp_id}: changed from {from_str} to {to_str}"

    @staticmethod
    def _lookup_unit_by_key(world: WorldModel, key: str, include_dead: bool = False):
        """Look up a unit in world.units by its gap-log key 'u:{team}:{index}'.

        Returns the UnitState or None.
        """
        parts = key.split(":")
        if len(parts) != 3 or parts[0] != "u":
            return None
        try:
            team = int(parts[1])
            index = int(parts[2])
        except (ValueError, IndexError):
            return None
        for u in world.units:
            if u.unit_id.get("team") == team and u.unit_id.get("index") == index:
                if include_dead or u.alive:
                    return u
        return None

    # ------------------------------------------------------------------
    # My Units (SCRN-03)
    # ------------------------------------------------------------------

    def _render_my_units(self, world: WorldModel, tracker) -> str:
        """Render the player's units grouped by role (Workers vs Army) and activity.

        Workers are grouped by activity with compact index notation.
        Army units are listed individually with type, position, and activity.
        """
        my_units = [
            u for u in world.units
            if u.unit_id.get("team") == world.my_team and u.alive
        ]
        if not my_units:
            return "YOUR UNITS:\n  (none)"

        workers = [u for u in my_units if u.unit_type == "worker"]
        army = [u for u in my_units if u.unit_type != "worker"]

        lines = [f"YOUR UNITS:"]

        # --- Workers section ---
        if workers:
            lines.append(f"  Workers ({len(workers)}):")
            # Group workers by activity label
            activity_groups: dict[str, list] = {}
            for u in workers:
                label = self._worker_activity_label(u)
                activity_groups.setdefault(label, []).append(u)

            # Build sub-group strings
            sub_parts = []
            for label, units in activity_groups.items():
                indices = sorted(u.unit_id.get("index", 0) for u in units)
                idx_str = self._format_indices(indices)
                sub_parts.append(f"{idx_str} {label}")

            # Join with pipe separator if they fit on one line, else separate lines
            combined = " | ".join(sub_parts)
            if len(sub_parts) <= 3 and len(combined) < 80:
                lines.append(f"    {combined}")
            else:
                for part in sub_parts:
                    lines.append(f"    {part}")

        # --- Army section ---
        if army:
            lines.append(f"  Army ({len(army)}):")
            # Sort army units by index for consistent output
            army_sorted = sorted(army, key=lambda u: u.unit_id.get("index", 0))
            for u in army_sorted:
                idx = u.unit_id.get("index", "?")
                pos = f"({u.x},{u.y})"
                activity_desc = self._army_activity_desc(u)
                base = f"    [{idx}] {u.unit_type} at {pos} -- {activity_desc}"
                if u.hp < u.max_hp:
                    base += f" ({u.hp}/{u.max_hp} HP)"
                lines.append(base)

        return "\n".join(lines)

    @staticmethod
    def _worker_activity_label(u) -> str:
        """Derive a human-readable activity label for a worker unit."""
        activity = u.activity.lower() if u.activity else ""
        if activity == "harvesting":
            # Try to distinguish minerals vs gas from activity_target
            if u.activity_target and isinstance(u.activity_target, dict):
                rt = u.activity_target.get("resource_type", "")
                if rt:
                    return f"harvesting {rt}"
            return "harvesting minerals"
        if activity == "constructing":
            return "constructing"
        if activity == "moving":
            return "moving"
        if activity == "idle" or not activity:
            return "idle"
        return activity

    @staticmethod
    def _army_activity_desc(u) -> str:
        """Derive a human-readable activity description for an army unit."""
        activity = u.activity.lower() if u.activity else ""
        if activity == "attacking":
            return "attacking"
        if activity == "moving":
            if u.activity_target and isinstance(u.activity_target, dict):
                tx = u.activity_target.get("x")
                ty = u.activity_target.get("y")
                if tx is not None and ty is not None:
                    return f"moving to ({tx},{ty})"
            return "moving"
        if activity == "idle" or not activity:
            return "idle"
        return activity

    @staticmethod
    def _format_indices(indices: list[int]) -> str:
        """Format a sorted list of unit indices into compact notation.

        Examples:
            [0,1,2,3,5] -> '[0-3,5]'
            [6,7,9]     -> '[6,7,9]'
            [3]         -> '[3]'
        """
        if not indices:
            return "[]"
        indices = sorted(indices)
        ranges: list[str] = []
        start = end = indices[0]
        for i in indices[1:]:
            if i == end + 1:
                end = i
            else:
                ranges.append(f"{start}-{end}" if end > start else str(start))
                start = end = i
        ranges.append(f"{start}-{end}" if end > start else str(start))
        return f"[{','.join(ranges)}]"

    # ------------------------------------------------------------------
    # Can Afford (SCRN-04)
    # ------------------------------------------------------------------

    def _render_can_afford(self, world: WorldModel) -> str:
        """Render the can-afford section listing items the player can build/produce now.

        Returns empty string if nothing is affordable (section omitted).
        """
        if not world.can_afford:
            return ""

        items = []
        for name in world.can_afford:
            cost = COST_TABLE.get(name)
            if cost:
                items.append(f"{name} ({cost})")
            else:
                items.append(name)

        return "CAN AFFORD: " + ", ".join(items)

    # ------------------------------------------------------------------
    # Visible Enemies (SCRN-05)
    # ------------------------------------------------------------------

    def _render_enemies(self, world: WorldModel) -> str:
        """Render visible enemy units and buildings with HP, position, and activity.

        Returns empty string if no enemies are visible (section omitted).
        """
        enemy_units = [
            u for u in world.units
            if u.unit_id.get("team") != world.my_team and u.alive
        ]
        enemy_buildings = [
            b for b in world.buildings
            if b.team != world.my_team
        ]

        if not enemy_units and not enemy_buildings:
            return ""

        lines = ["VISIBLE ENEMIES:"]

        # Enemy units
        for u in enemy_units:
            idx = u.unit_id.get("index", "?")
            pos = f"({u.x},{u.y})"
            hp_str = f"{u.hp}/{u.max_hp} HP"
            line = f"  {u.unit_type}[{idx}] at {pos} -- {hp_str}"
            activity = u.activity.lower() if u.activity else ""
            if activity and activity != "idle":
                line += f", {activity}"
            lines.append(line)

        # Enemy buildings
        for b in enemy_buildings:
            pos = f"({b.x},{b.y})"
            hp_str = f"{b.hp}/{b.max_hp} HP"
            line = f"  {b.building_type}[{b.building_id}] at {pos} -- {hp_str}"
            if b.is_constructing:
                line += f", constructing {b.construction_progress}%"
            lines.append(line)

        return "\n".join(lines)

    # ------------------------------------------------------------------
    # Fog-of-War Memory (SCRN-06)
    # ------------------------------------------------------------------

    def _render_fog_memory(self, world: WorldModel) -> str:
        """Render fog-of-war memory showing remembered enemy positions with staleness.

        Returns empty string if no fog entries exist (section omitted).
        """
        entries = world.get_fog_entries()
        if not entries:
            return ""

        lines = ["ENEMY MEMORY (fog of war):"]

        for key, entry in entries:
            staleness_sec = (world.tick - entry.last_seen_tick) / 10.0
            if staleness_sec < 60:
                age_str = f"~{staleness_sec:.0f}s ago"
            else:
                age_str = f"~{staleness_sec / 60:.1f}min ago"

            d = entry.data
            if entry.entity_type == "unit":
                utype = d.get("unit_type", "?")
                lines.append(
                    f"  {utype} at ({d.get('x', '?')},{d.get('y', '?')}) -- last seen {age_str}"
                )
            else:
                btype = d.get("building_type", "?")
                # Parse building_id from key format "b:{building_id}"
                bid = key.split(":")[1] if ":" in key else "?"
                lines.append(
                    f"  {btype}[{bid}] at ({d.get('x', '?')},{d.get('y', '?')}) -- last seen {age_str}"
                )

        return "\n".join(lines)

    # ------------------------------------------------------------------
    # Failed Commands (SCRN-09)
    # ------------------------------------------------------------------

    def _render_failed_commands(self, failed_cmds: list) -> str:
        """Render the failed commands section.

        Shows each failed command with a human-readable summary and the reason.
        Returns empty string if no failures exist.
        """
        if not failed_cmds:
            return ""

        lines = ["FAILED COMMANDS (last batch):"]
        for cmd in failed_cmds:
            summary = self._summarize_command(cmd.command)
            lines.append(f"  - {summary}: \"{cmd.reason}\"")

        return "\n".join(lines)

    @staticmethod
    def _summarize_command(command: dict) -> str:
        """Create a human-readable summary of a command dict."""
        action = command.get("type", "unknown")

        if action == "produce":
            unit_type = command.get("unit_type", "?")
            building_id = command.get("building_id", "?")
            return f"produce {unit_type} at building {building_id}"

        if action == "build":
            building_type = command.get("building_type", "?")
            px = command.get("position_x", "?")
            py = command.get("position_y", "?")
            return f"build {building_type} at ({px},{py})"

        if action == "move":
            index = command.get("index", "?")
            tx = command.get("target_x", "?")
            ty = command.get("target_y", "?")
            return f"move unit[{index}] to ({tx},{ty})"

        if action == "attack":
            index = command.get("index", "?")
            return f"attack with unit[{index}]"

        if action == "attack_building":
            index = command.get("index", "?")
            building_id = command.get("building_id", "?")
            return f"attack building {building_id} with unit[{index}]"

        if action == "gather":
            index = command.get("index", "?")
            resource_type = command.get("resource_type", "?")
            return f"gather {resource_type} with unit[{index}]"

        if action == "research":
            upgrade_type = command.get("upgrade_type", "?")
            building_id = command.get("building_id", "?")
            return f"research {upgrade_type} at building {building_id}"

        # Unknown action type -- show type and first few keys
        keys = [k for k in command if k != "type"][:3]
        return f"{action} ({', '.join(keys)})" if keys else action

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
