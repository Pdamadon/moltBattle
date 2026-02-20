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

### Active

#### Current Milestone: v4.0 — Viewer & Cleanup

**Goal:** Remove legacy VP/control point mechanics, modernize the 3D viewer with full visual polish, and auto-export JSON replays for seamless viewer loading.

**Target features:**
- Remove VP/control points from server (building elimination is the win condition)
- Update viewer to show building counts instead of VP
- Auto-export JSON replays alongside binary replays
- Full visual overhaul of 3D viewer (shadows, animations, particle effects, detailed terrain, polished HUD)

### Out of Scope

- Coded automation (auto-retreat, auto-produce, auto-gather) -- violates "LLM is the player" philosophy
- Doctrine/stance system -- coded client behavior, even if LLM-enabled
- Semantic location resolution ("attack enemy base") -- LLM must specify coordinates
- Client-side threat prioritization -- LLM decides targets
- Multi-race support -- single race keeps balance manageable
- Air units -- ground-only for AI simplicity
- Cloud deployment -- local only for now

## Context

- v3.0 complete: Python agent is now a proper game client for LLM players
- VP/control point system is vestigial — building elimination replaced it as win condition
- Uncommitted changes on disk: VP threshold removal in game_state.rs, buildings-only elimination in tick.rs
- Three-layer architecture: WorldModel (state) -> ScreenRenderer (presentation) -> ActionTranslator (commands)
- LLM agents operate on continuous call cycle with interrupt handling and adaptive cadence
- Every game action traces to an LLM decision via decision IDs in JSONL logs
- Cross-language string contract: observations use lowercase/snake_case, commands use PascalCase
- Total codebase: ~27,400 LOC (Rust server + Python agent + TypeScript viewer)
- Tech stack: Rust (Bevy ECS), Python (asyncio, Claude/OpenAI), TypeScript (Three.js + React)
- Known issues: pre-existing test failure in replay::snapshot::tests::test_unit_serialization (unrelated to v3.0)
- Legacy code: validate_action/parse_llm_response methods retained but unused (cleanup candidate)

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
| Building elimination as win condition | VP/control points were vestigial; building destruction is cleaner | — Pending |

---
*Last updated: 2026-02-20 after v4.0 milestone started*
