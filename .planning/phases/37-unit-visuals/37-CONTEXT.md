# Phase 37: Unit Visuals - Context

**Gathered:** 2026-02-23
**Status:** Ready for planning

<domain>
## Phase Boundary

Units in the 3D viewer face their movement direction, display team-colored ground circles, and fade out on death. This phase covers VIS-01 through VIS-05. Fog-of-war visual rendering is Phase 38.

</domain>

<decisions>
## Implementation Decisions

### Unit facing & rotation
- Smooth lerp rotation normally, but snap instantly for large direction changes (>90 degrees)
- Same smooth lerp speed for both movement facing and attack target facing (no separate combat speed)
- When velocity is near-zero, unit holds its last facing direction (no default orientation)
- Size-based rotation speed: larger units (tanks) rotate more slowly, smaller units (scouts) rotate faster

### Selection circles
- Ring with subtle outer glow style (hollow ring, not filled disc)
- Circle size varies by unit type to match unit footprint (tanks bigger, scouts smaller)
- Only visible for the viewing team's units (not enemy units)
- Subtle pulse animation when idle (gentle, non-distracting)

### Death fade animation
- Scale-down + topple: unit shrinks while tilting/falling to one side
- Duration: 0.75 seconds (medium)
- Topple direction: away from the attacker (suggests impact force)
- Selection circle disappears instantly on death (only model animates)

### Claude's Discretion
- Death particle burst behavior during fade (continue as-is or intensify — pick what looks best with existing VFX)
- Spawn animation for newly produced units (quick scale-up or just appear — pick what's natural)
- Rapid state transition handling for rotation (latest-wins vs commit-to-current — pick what feels right at 10Hz)
- Exact rotation lerp speeds per unit type
- Easing curve for death topple animation

</decisions>

<specifics>
## Specific Ideas

- Death topple away from attacker creates a sense of impact force — should feel like the unit got hit
- Selection circle glow should fit the procedural geometry art style (not photorealistic)
- Idle pulse on circles should be very subtle — barely noticeable, just enough to add life

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 37-unit-visuals*
*Context gathered: 2026-02-23*
