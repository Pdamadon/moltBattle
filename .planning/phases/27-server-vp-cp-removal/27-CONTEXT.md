# Phase 27: Server VP/CP Removal - Context

**Gathered:** 2026-02-20
**Status:** Ready for planning

<domain>
## Phase Boundary

Strip VP, control points, and objective systems from the Rust server. Replace VP in the protocol with building counts. Clean up all dead code found during removal. No backward compatibility with old replays needed.

</domain>

<decisions>
## Implementation Decisions

### Protocol replacement
- Remove `vp` field from Observe entirely (not zero, removed)
- Remove `control_points` field from Observe entirely (not empty array, removed)
- Add `building_counts: [u32; 2]` to Observe (total building count per team)
- MatchEnd gets full summary: winner, reason, building counts, unit counts, resources gathered
- Remove `final_vp` from MatchEnd

### Timeout and win condition
- Time limit increased to 40 minutes (from whatever it was)
- If 40-minute limit is reached, match is a draw (no tiebreaker)
- Remove VP threshold as a win reason entirely
- Primary win condition: building elimination (destroy all enemy buildings)

### Backward compatibility
- No backward compat needed — there are no users, old replays are dev test artifacts
- Clean break: delete VP/CP struct fields, delete enum variants, delete systems
- No #[serde(default)], no legacy structs, no golden fixtures
- Old v1.0-v3.0 replays will not load after this change and that's fine

### Cleanup scope
- Full dead code sweep: VP/CP + legacy Python methods + any dead imports/structs found during removal
- Remove `validate_action` and `parse_llm_response` from llm_agent.py (unused since v3.0)
- Remove objectives.rs entirely (contains only CP capture/VP generation)
- Keep ResourceNode component (mineral patches and gas geysers still use it) — move out of objective.rs if needed
- Remove any stale references found during the sweep

### Uncommitted changes
- Fold existing uncommitted changes (game_state.rs VP threshold removal, tick.rs buildings-only elimination) into this phase

### Claude's Discretion
- Where to relocate ResourceNode if objective.rs is deleted
- System ordering chain reconnection details (death_system → channeling_system gap)
- How to structure the MatchEnd summary (exact field names and types)
- Whether to bump replay format version number

</decisions>

<specifics>
## Specific Ideas

- User's original plan specified exact files to modify — use as a starting checklist
- Research identified that `.after()` chain needs reconnection: `death_system -> capture_system -> vp_generation_system -> channeling_system` becomes `death_system -> channeling_system`

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 27-server-vp-cp-removal*
*Context gathered: 2026-02-20*
