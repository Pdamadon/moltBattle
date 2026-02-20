# Phase 30: Lighting, Terrain & Post-Processing - Context

**Gathered:** 2026-02-20
**Status:** Ready for planning

<domain>
## Phase Boundary

Add three-point lighting with shadows, post-processing (Bloom, tone mapping, AO), and terrain visual improvements (texture variation, high ground elevation, boundary fade, resource ground tints) to the 3D viewer. This phase sets the visual atmosphere — entity meshes and combat VFX are separate phases (31, 32).

</domain>

<decisions>
## Implementation Decisions

### Overall Art Direction
- SC2 observer clean — bright, readable, spectator-first
- Muted/desaturated palette — team colors pop against neutral background
- Neutral ground (gray/tan) — doesn't compete with units
- Readability first with polish — should look good in screenshots but never sacrifice clarity

### Lighting Style
- High noon / bright daylight — strong directional light from above, everything well-lit
- Subtle shadows — soft, small shadows under units/buildings, just enough to ground them
- Slightly warm light temperature — faint warm tint, feels natural without being golden
- Moderate fill light — shadow sides visible but dimmer, depth without losing detail

### Bloom & Post-Processing
- Subtle bloom overall — barely noticeable, softens bright edges, you'd notice if removed
- Glow targets: resource nodes (minerals/gas shimmer) and combat effects (projectiles, explosions, abilities)
- Subtle ambient occlusion — faint darkening in crevices and building-ground contacts

### Terrain Readability
- Texture variation on ground (no grid lines) — slight noise/variation in ground color, natural feel
- High ground: actual elevation change — physically raised tiles, shadows from edges add natural contrast
- Map boundaries: edge fade to void — ground fades to dark/transparent at edges, clean and minimal
- Resource locations: subtle ground tint around mineral patches and gas geysers

### Claude's Discretion
- Tone mapping algorithm choice (ACES filmic vs neutral — pick what looks best with these lighting/palette decisions)
- Exact shadow map resolution and bias settings
- Bloom luminance threshold tuning
- Terrain texture noise parameters
- AO radius and intensity values
- Ground color palette specifics (exact gray/tan values)

</decisions>

<specifics>
## Specific Ideas

- SC2 observer mode is the reference — clean, bright, everything identifiable at a glance
- "Muted" means the terrain and background don't compete with gameplay elements, not that it looks dull
- Resource ground tints help identify expansion locations even when zoomed out or resources aren't directly visible

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 30-lighting-terrain-post-processing*
*Context gathered: 2026-02-20*
