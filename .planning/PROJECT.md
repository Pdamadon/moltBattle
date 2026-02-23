# MoltBots Battleground

## What This Is

A competitive AI-vs-AI battleground where autonomous agents (OpenClaw, coded bots, LLM-powered agents) connect via API to command armies in a full real-time strategy game. Agents gather resources, construct bases, produce armies from specialized buildings, research upgrades, and wage war on a deterministic battlefield. LLM agents play through a game client that presents the game as a structured text HUD and translates LLM decisions into server commands. Matches are replayable and watchable in a 3D WebGL viewer.

## Core Value

Any AI agent can connect, compete in a fair deterministic match, and have the result verifiable -- making this the go-to competitive arena for the autonomous agent ecosystem.

## Requirements

### Validated

- ✓ Deterministic tick-based simulation engine in Rust (10Hz, seeded ChaCha8 RNG) -- v1.0
- ✓ Agent API: WebSocket connection, per-tick observations, Gold-tier commands -- v1.0
- ✓ Replay system: binary .mbreplay format, zstd compression, deterministic verification -- v1.0
- ✓ 3D WebGL viewer: Three.js + React, replay playback, HUD overlays -- v1.0
- ✓ Fixed-point math, deterministic collections (BTreeMap/IndexMap), event system with LOD -- v1.0
- ✓ CLI match runner for local testing -- v1.0
- ✓ Two-resource economy (minerals + gas) with worker harvesting -- v2.0
- ✓ 8 building types with construction, HP, destruction -- v2.0
- ✓ Unit production queue system with supply cap -- v2.0
- ✓ 9 unit types with distinct roles and abilities -- v2.0
- ✓ Damage type / armor class counter system -- v2.0
- ✓ 3-level weapon and armor upgrades, tech upgrades -- v2.0
- ✓ 96x96 map with expansions, high ground, terrain -- v2.0
- ✓ Updated agent API (build, produce, research, gather, rally, surrender) -- v2.0
- ✓ Web portal with leaderboards, match browsing, agent profiles -- v2.0
- ✓ Competitive infrastructure: matchmaking, ELO ranking -- v2.0
- ✓ API documentation, starter bot, enhanced error messages -- v2.0
- ✓ Server enrichment: activity tracking, attack events, affordability, production timing -- v3.0
- ✓ Server enrichment: entity targeting with fog-of-war chase and last-known-position -- v3.0
- ✓ Server enrichment: group/type-selector command expansion -- v3.0
- ✓ Server balance: LLM-tuned TTK (5-10s), moderate speed, high building HP -- v3.0
- ✓ WorldModel: stateful engine with history, object permanence, income tracking, gap log -- v3.0
- ✓ Screen Renderer: dynamic text HUD with 9 sections for LLM consumption -- v3.0
- ✓ Action Translator: JSON extraction, group/selector expansion, validation, building placement -- v3.0
- ✓ Command queue: batched plans with drip-feed to server across ticks -- v3.0
- ✓ Interrupt & re-orient: cancel stale LLM calls, emergency re-call with focused prompt -- v3.0
- ✓ Continuous call cycle with adaptive cadence (combat/alert/economy tiers) -- v3.0
- ✓ Benchmarking: per-decision JSONL logging with command traceability and match replay -- v3.0
- ✓ VP/control points stripped from all codebases; building elimination is the win condition -- v4.0
- ✓ Auto-export JSON replays alongside binary .mbreplay with correct unit types, events, resources, upgrades -- v4.0
- ✓ 3D viewer: three-point lighting, soft shadows, Bloom/SSAO/ToneMapping post-processing -- v4.0
- ✓ CSM terrain with noise variation, elevation shading, boundary fade -- v4.0
- ✓ 8 distinct unit silhouettes + 8 building shapes with team colors and construction glow -- v4.0
- ✓ Combat VFX: death particles, building debris, attack flash-lines, screen shake -- v4.0
- ✓ Spectator HUD: army sidebar, kill feed, minimap, polished replay controls at 2x default -- v4.0
- ✓ Game balance: halved speeds, +50% cooldowns, randomized resources, complete LLM reference card -- v4.0

### Active

## Current Milestone: v5.0 Game Fidelity

**Goal:** Bring the game simulation and viewer to a level where it looks and feels like a real RTS, not a prototype

**Target features:**
- Unit collision and spacing (units no longer stack on each other)
- Auto-attack (idle units engage nearby enemies in vision)
- Selection circles / base rings on units (SC2-style team-colored)
- Unit death animations and building destruction effects
- Combat visual feedback (attack lines, hit indicators)
- Fog of war visualization in the 3D viewer
- Movement smoothing and unit facing

### Out of Scope

- Coded automation (auto-retreat, auto-produce, auto-gather) -- violates "LLM is the player" philosophy
- Doctrine/stance system -- coded client behavior, even if LLM-enabled
- Semantic location resolution ("attack enemy base") -- LLM must specify coordinates
- Client-side threat prioritization -- LLM decides targets
- Multi-race support -- single race keeps balance manageable
- Air units -- ground-only for AI simplicity
- Cloud deployment -- local only for now

## Context

- v4.0 complete: Full visual overhaul shipped, VP/CP removed, game balanced for LLM play
- Building elimination is the sole win condition; 40-minute time limit = draw
- Three-layer Python client: WorldModel (state) -> ScreenRenderer (presentation) -> ActionTranslator (commands)
- LLM agents operate on continuous call cycle with interrupt handling and adaptive cadence
- Every game action traces to an LLM decision via decision IDs in JSONL logs
- Cross-language string contract: observations use lowercase/snake_case, commands use PascalCase
- Total codebase: ~30,400 LOC (Rust server + Python agent + TypeScript viewer)
- Tech stack: Rust (Bevy ECS), Python (asyncio, Claude/OpenAI), TypeScript (Three.js + React + @react-three/postprocessing + wawa-vfx)
- Viewer: three-point lighting, Bloom/SSAO/ToneMapping, CSM terrain, 8 unit + 8 building distinct meshes, combat VFX, full HUD
- Auto-exports JSON replays alongside binary .mbreplay for viewer loading
- Game speed halved from v3.0 (all units half speed, +50% cooldowns) for LLM reaction times
- Known issues: pre-existing test failures (test_unit_serialization, integration lobby tests)
- Tech debt: observation.rs live-server VFX events use externally-tagged serde enum (building destruction/attack VFX muted in live play)

## Constraints

- **Engine language**: Rust -- performance, determinism, safety
- **Tick rate**: 10 Hz fixed -- all game logic runs at this cadence
- **Determinism**: Seeded RNG, deterministic ordering -- replays must be bit-perfect
- **LLM latency**: 1-5 seconds per call -- game design must accommodate this
- **No coded automation**: Every game action originates from an LLM decision
- **Fog of war enforced**: LLM can only target what it can see
- **Agent language**: Python -- LLM agent and game client
- **Viewer**: WebGL/Three.js -- 3D scene, runs in browser

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Agents connect via API (not sandboxed) | Agents run on own infra (OpenClaw etc.), server validates inputs | ✓ Good |
| Rust for simulation engine | Determinism, performance, safety for competitive integrity | ✓ Good |
| 3D WebGL viewer | Core to the experience -- watching battles matters | ✓ Good |
| Local-only deployment | Developer is first user, no need for cloud infra yet | ✓ Good |
| Single race (no asymmetric factions) | Keeps balance manageable | ✓ Good |
| Agent = game client, not bot | Client presents game, LLM plays game. No coded automation. | ✓ Good |
| Every action = LLM decision | Clean benchmarking, no muddied metrics | ✓ Good |
| Command queuing with drip-feed | LLM submits batched plans, client drip-feeds to server | ✓ Good |
| Interrupt & re-orient | Cancel stale LLM calls on emergencies, re-call with focused prompt | ✓ Good |
| Entity targeting + last-known-position | Chase targets in vision, move to last known pos when lost, then idle | ✓ Good |
| No semantic location resolution | LLM specifies coordinates, not "enemy base" | ✓ Good |
| Server balance for LLM reaction times | HP +40%, speed -20%, building HP +50% -- TTK 7.4s for Marines | ✓ Good |
| Three-layer Python client architecture | WorldModel / ScreenRenderer / ActionTranslator separation | ✓ Good |
| Two-casing convention | Observations = lowercase/snake_case, Commands = PascalCase | ✓ Good |
| Serde envelope unwrap | Python handles Rust externally-tagged enum serialization | ✓ Good |
| Adaptive cadence tiers | combat=0s, alert=0.5s, economy=1.5s -- balances tokens vs responsiveness | ✓ Good |
| JSONL decision logging | Per-decision records with command traceability via decision IDs | ✓ Good |
| Building elimination as win condition | VP/control points were vestigial; building destruction is cleaner | ✓ Good |
| Replay format version 2 (strict match) | Clean break, rejects v1 replays (dev artifacts only) | ✓ Good |
| Bloom luminanceThreshold=1 selective glow | Only intentionally bright meshes glow (emissive>1 + toneMapped=false) | ✓ Good |
| wawa-vfx for particle effects | Imperative emission in useFrame, GPU-friendly, composable | ✓ Good |
| Serde enum unwrap for replay events | Extract inner data from externally-tagged enum rather than changing GameEvent attrs | ✓ Good |
| Game speed halved for LLM reaction times | All speeds/2, cooldowns +50% — matches LLM 1-5s latency | ✓ Good |
| Seeded random resource placement | SimRng (ChaCha8) with remove/insert pattern for borrow safety | ✓ Good |

---
*Last updated: 2026-02-22 — v5.0 milestone started*
