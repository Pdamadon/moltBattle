# Requirements: v5.0 Game Fidelity

## v5.0 Requirements

### Simulation

- [x] **SIM-01**: Units cannot stack on the same position — a spatial separation system nudges overlapping units apart each tick while preserving determinism
- [x] **SIM-02**: A* pathfinding treats occupied tiles as higher cost so units route around clusters
- [x] **SIM-03**: Idle units (no AttackTarget, no MovementTarget) automatically attack the nearest visible enemy within attack range
- [x] **SIM-04**: Auto-attacking units hold position (fire at targets in range but do not chase)

### Protocol

- [x] **PROTO-01**: UnitSnapshot includes velocity fields (vx, vy) so the viewer can derive unit facing direction
- [x] **PROTO-02**: ObserveMessage includes the team's visibility grid (96x96 flat array) so the viewer can render fog of war overlay

### Visual

- [x] **VIS-01**: Units visually rotate to face their movement direction (derived from velocity data)
- [x] **VIS-02**: Stationary units attacking a target face toward that target
- [x] **VIS-03**: Team-colored selection circles render on the ground under each alive unit
- [x] **VIS-04**: When a unit dies, it plays a 0.5-1.0 second fade-out animation (scale-down + collapse) instead of vanishing instantly
- [x] **VIS-05**: Death particle burst continues during the fade-out animation
- [x] **VIS-06**: When viewing from a team perspective, terrain outside team vision is visually darkened
- [x] **VIS-07**: Enemy units not in team vision are hidden from the 3D scene (viewer respects fog filtering)

## Future Requirements

- D-3: Tank turret independent rotation (requires splitting Tank InstancedMesh — deferred for complexity)
- D-4: Movement dust trail particles (low priority, easy to add later)
- D-5: Cubic/Hermite movement interpolation smoothing (polish item)
- Replay fog support (requires visibility grid in replay format — scope decision)
- Three-tier fog (unexplored/explored/visible) — two-tier (visible/dark) is MVP

## Out of Scope

- Full physics-based steering behaviors / boids — overkill for 10Hz tick, breaks determinism
- Client-side fog-of-war reconstruction — server is authoritative, send the grid
- Ragdoll death physics — incompatible with InstancedMesh rendering
- Complex threat-priority auto-targeting — AI agents should decide targets, not the engine
- Unit walk-cycle skeletal animation — procedural geometry art style is intentional

## Traceability

| REQ-ID | Phase | Status |
|--------|-------|--------|
| SIM-01 | Phase 35 | Complete |
| SIM-02 | Phase 35 | Complete |
| SIM-03 | Phase 35 | Complete |
| SIM-04 | Phase 35 | Complete |
| PROTO-01 | Phase 36 | Complete |
| PROTO-02 | Phase 36 | Complete |
| VIS-01 | Phase 37 | Complete |
| VIS-02 | Phase 37 | Complete |
| VIS-03 | Phase 37 | Complete |
| VIS-04 | Phase 37 | Complete |
| VIS-05 | Phase 37 | Complete |
| VIS-06 | Phase 38 | Complete |
| VIS-07 | Phase 38 | Complete |
