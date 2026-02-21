---
phase: 34-game-balance-map-agent-prompt
plan: 03
subsystem: agent
tags: [llm, prompt-engineering, system-prompt, game-balance, world-model]

# Dependency graph
requires:
  - phase: 34-01
    provides: "Updated balance values (halved speeds, increased cooldowns, new build times)"
provides:
  - "Complete game reference card in LLM system prompt with all 8 unit types, damage multipliers, buildings, abilities, upgrades"
  - "Correct win condition text (building elimination, draw on timeout)"
  - "Clean WorldModel without vestigial VP/CP code"
affects: [future-agent-improvements, llm-tuning]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Compact table format for LLM reference cards (pipe-delimited markdown tables)"

key-files:
  created: []
  modified:
    - "agents/llm_agent.py"
    - "agents/world_model.py"

key-decisions:
  - "Tank speed displayed as 0.13 (rounded from 0.125) for prompt readability"
  - "Prompt organized: map -> win condition -> units -> damage -> counters -> tech -> buildings -> abilities -> upgrades -> macro rule -> commands -> build order"
  - "ControlPointState class fully deleted (no backward compat needed)"

patterns-established:
  - "Game reference card pattern: compact markdown tables with abbreviation legend"

# Metrics
duration: 5min
completed: 2026-02-20
---

# Phase 34 Plan 03: Agent Prompt Reference Card Summary

**Complete LLM system prompt rewrite with 8-unit reference card, damage multiplier matrix, building/ability/upgrade tables, and correct building-elimination win condition; VP/CP vestigial code removed from WorldModel**

## Performance

- **Duration:** 5 min
- **Started:** 2026-02-21T03:11:50Z
- **Completed:** 2026-02-21T03:16:26Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Complete unit reference table with all 8 types: HP, speed, damage, range, cooldown, vision, cost, supply, armor class, damage type
- Damage type/armor class counter matrix (Normal/Concussive/Explosive/Fire/Piercing vs Light/Armored/Structure)
- Tech tree, building reference (8 buildings with costs/build times/prereqs), 7 abilities with research costs, 3-tier upgrades
- Correct win condition: "Destroy ALL enemy buildings to win instantly. Time limit (24000 ticks = 40 min) = DRAW with no winner."
- Removed all VP/control-point vestigial code from WorldModel (class, attributes, ingestion, triggers, gap log tracking)
- Zero ControlPointState references remaining in entire Python codebase

## Task Commits

Each task was committed atomically:

1. **Task 1: Rewrite build_system_prompt with complete reference card** - `0e979c2` (feat)
2. **Task 2: Remove vestigial VP/CP code from WorldModel** - `73fb416` (fix)

Additional auto-fix commit:
3. **VP logging cleanup in match_end handler** - `eed1c0e` (fix)

## Files Created/Modified
- `agents/llm_agent.py` - Complete game reference card in build_system_prompt(), removed ControlPointState import, removed VP logging from match_end
- `agents/world_model.py` - Deleted ControlPointState class, removed self.control_points/self.vp/self._prev_cp_owners_gap attributes, removed CP ingestion/trigger/gap-log code

## Decisions Made
- Tank speed displayed as 0.13 (rounded from actual 0.125) for prompt readability -- LLM reference card, not engine code
- Prompt sections ordered for LLM comprehension: game context first, then reference tables, then strategic guidance, then commands
- ControlPointState fully deleted rather than deprecated -- no consumers remain anywhere in codebase

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Removed vestigial VP logging from match_end handler**
- **Found during:** Task 2 verification scan
- **Issue:** `final_vp` variable and VP format string in match_end log message referenced dead VP concept
- **Fix:** Removed final_vp variable and VP from log format; changed winner format to %s to handle None (draw)
- **Files modified:** agents/llm_agent.py
- **Verification:** `grep -c "final_vp\|VP" agents/llm_agent.py` returns 0
- **Committed in:** eed1c0e

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Essential cleanup of vestigial VP reference. No scope creep.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- LLM agent now has complete game knowledge for informed tactical decisions
- WorldModel is clean of all vestigial VP/control-point code
- Phase 34 complete (all 3 plans executed)

---
*Phase: 34-game-balance-map-agent-prompt*
*Completed: 2026-02-20*
