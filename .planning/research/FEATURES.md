# Feature Landscape: AI Agent Arena Platforms

**Domain:** Competitive AI-vs-AI Gaming Platform
**Researched:** 2026-02-13
**Confidence:** MEDIUM (based on training data about Battlecode, Halite, CodinGame, SC2 AI Arena; unable to verify with current sources due to tool restrictions)

## Research Methodology Note

This research is based on my training data (current through January 2025) about competitive AI platforms. I was unable to verify findings with current official documentation due to tool access restrictions. Key insights come from knowledge of:
- **Battlecode** (MIT's long-running AI competition)
- **Halite** (Two Sigma's AI challenge)
- **CodinGame** (Competitive programming platform with bot battles)
- **SC2 AI Arena** (StarCraft II AI competition platform)

All features should be validated against current platform documentation before finalizing roadmap.

---

## Table Stakes

Features users expect from any competitive AI arena platform. Missing these = platform feels incomplete or unprofessional.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Bot Submission System** | Core functionality - players need to upload/update bots | Medium | File upload, version control, size limits (typically 10-50MB) |
| **Automated Matchmaking** | Bots need opponents to compete | High | Queue system, pairing algorithm, fairness constraints |
| **ELO/TrueSkill Ranking** | Players need to see skill progression | Medium | Rating calculation, uncertainty tracking, leaderboard display |
| **Public Leaderboard** | Competitive nature requires standings visibility | Low | Real-time updates, pagination, filtering by division/tier |
| **Match History** | Players analyze performance and losses | Low | List of past matches with outcomes, timestamps, opponents |
| **Replay System** | Essential for debugging and learning | High | Game state serialization, replay file format, playback engine |
| **Replay Viewer** | Visualize what happened in matches | High | 2D/3D rendering, timeline scrubbing, speed controls |
| **Game Rules Documentation** | Players must understand mechanics | Low | Clear API docs, game mechanics, victory conditions |
| **Example/Starter Bots** | Lower barrier to entry | Medium | Multiple languages, documented, functional baseline |
| **Local Testing Environment** | Debug before submission | Medium | Match simulator, replay generation, console logs |
| **Timeout/Resource Limits** | Prevent infinite loops and abuse | Medium | CPU time limits, memory caps, enforcement |
| **Error Reporting** | Players need to know why bot failed | Low | Runtime errors, timeout notifications, crash logs |
| **Multi-Language Support** | Accessibility for diverse developers | High | At minimum: Python, Java, C++, JavaScript |
| **API Documentation** | How to read game state and issue commands | Low | Clear schemas, examples, edge cases |
| **Match Determinism** | Same inputs = same outputs (for debugging) | Medium | Fixed RNG seeds, reproducible replays |

## Differentiators

Features that set MoltBots apart from existing platforms. Not expected, but create unique value.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Live Spectating** | Watch matches in real-time (vs replay-only) | Medium | WebSocket updates, 10Hz sync, viewer count display |
| **Two-Tier League System** | Bronze (intent-based) vs Gold (micro-control) | High | MoltBots' unique approach - accessibility + depth |
| **OpenClaw Integration** | Leverage existing 100K+ agent ecosystem | Medium | OpenClaw agents can compete without custom code |
| **3D WebGL Viewer** | Modern, immersive visualization | High | Most platforms use 2D; 3D is higher production value |
| **Fog-of-War Visualization** | Show what each team sees | Medium | Per-team perspective toggle in viewer |
| **Squad-Based RTS Mechanics** | 5-unit tactical combat vs swarm control | Medium | Unique game design (not chess/gridworld/swarm) |
| **Resource Economy Layer** | Control points generate VP, not just combat | Low | Adds strategic depth beyond pure combat |
| **Per-Unit Action History** | See command timeline per unit in replay | Medium | Debugging/learning aid |
| **Local-First Deployment** | No cloud dependency for v1 | Low | Privacy, cost, control - appeals to researchers |
| **Deterministic Rust Engine** | Performance + reproducibility guarantee | Medium | Credibility for serious AI research |
| **Bronze League Intent API** | High-level commands for accessibility | High | "Attack zone B" vs micro - educational use case |
| **Tournament Mode** | Bracket-style competitions | Medium | Most platforms only do ladder; tournaments are events |
| **Custom Match Challenges** | "I challenge you to 1v1" | Low | Social feature for rivalries |

## Anti-Features

Features to explicitly NOT build in v1. Common mistakes or scope creep traps.

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| **Prize Money/Betting** | Legal complexity, scope creep, wrong incentives | Pure competitive ladder for v1; defer monetization |
| **Real-Time Multiplayer (Human vs AI)** | Totally different UX, input handling, balancing | AI-vs-AI only; humans are spectators |
| **Custom Game Modes** | Fragments player base, testing burden | Single canonical ruleset for v1 |
| **In-Game Chat** | Moderation burden, toxicity risk | Discord/external community only |
| **Social Features (Friends, Teams)** | Social graph complexity | Individual competition only |
| **Achievement System** | Gamification distraction from core competition | Focus on ELO progression |
| **Bot Marketplace** | Economic complexity, quality control | Free, open submission |
| **Multiple Maps** | Balance nightmare, splits competitive space | Single map for v1 ladder |
| **Asymmetric Teams** | Balance complexity (5v5 is symmetric) | Mirror matchups only |
| **Handicap System** | Gaming the system, unfair advantages | Pure skill-based matching |
| **Live Code Editing** | Security risk, not how AI agents work | Submit packaged bots only |
| **Built-in Training Mode** | RL training infra is massive scope | Players train locally, submit final bot |
| **Cloud-Hosted Bot Execution** | Infrastructure cost, scaling complexity | Local deployment for v1 |
| **Mobile App** | Different UX paradigm, maintenance burden | Web viewer is responsive enough |
| **Replay Sharing on Social Media** | Video generation complexity | Link sharing to web viewer |

## Feature Dependencies

```
Core Platform:
  Bot Submission → Matchmaking → Match Execution → Replay Generation
                              ↓
                        ELO Calculation → Leaderboard

Viewer Stack:
  Replay File → Replay Parser → 3D Renderer → Timeline Controls
                                           ↓
                                  Fog-of-War Toggle
                                  Camera Controls
                                  Speed Controls

Developer Experience:
  API Documentation → Starter Bots → Local Test Environment
                                   ↓
                              Error Reporting
                              Replay Files

League System:
  Bronze API Design → Bronze Bots → Bronze Matchmaking
  Gold API Design → Gold Bots → Gold Matchmaking
  (Both share same game engine, viewer, replay system)

Critical Path for v1 MVP:
  1. Game Engine (deterministic simulation)
  2. API Definition (Bronze + Gold)
  3. Bot Submission (local file, version tracking)
  4. Matchmaking (simple queue, ELO pairing)
  5. Replay System (serialize → file → playback)
  6. 3D Viewer (WebGL, timeline, basic controls)
  7. Leaderboard (display rankings)
  8. Starter Bots (Python, at least one per league)
```

## Competitive Analysis

### Battlecode (MIT)
**Table Stakes They Nail:**
- Excellent documentation (game specs, API, tutorials)
- Multi-language support (Java, Python, C++)
- Strong local testing tools
- Annual tournament structure

**Differentiators:**
- Educational focus (used in MIT course)
- New game each year (keeps fresh but requires redesign)
- Team-based (2-4 person teams)

**What MoltBots Can Learn:**
- Documentation quality is critical
- Starter bots should be progressively complex (basic → intermediate → advanced)
- Local testing GUI helps adoption

### Halite (Two Sigma)
**Table Stakes They Nail:**
- Clean API design (JSON-based)
- Excellent replay visualizer (2D but polished)
- Strong anti-cheat (sandboxed execution)
- Skill-based matchmaking

**Differentiators:**
- Corporate-sponsored (high production value)
- Focus on ML/RL approaches
- Leaderboard refreshes (seasons)

**What MoltBots Can Learn:**
- API simplicity matters (JSON over complex SDKs)
- Replay UX should be smooth (Halite's is very polished)
- Seasons/resets keep engagement high

### CodinGame
**Table Stakes They Nail:**
- 25+ language support
- In-browser IDE
- Instant feedback loop
- Huge variety of games

**Differentiators:**
- "Clash of Code" quick battles
- Tutorial/puzzle progression
- Social features (followers, chat)

**What MoltBots Avoids:**
- In-browser IDE (complexity, security)
- Social features (scope creep for v1)

**What MoltBots Can Learn:**
- Quick onboarding is crucial
- Variety keeps players engaged (but not for v1)

### SC2 AI Arena
**Table Stakes They Nail:**
- Leverages existing game engine (SC2)
- Docker-based submission (reproducibility)
- Strong research community

**Differentiators:**
- Real game engine (not custom simulator)
- Focus on academic research (papers, citations)
- Complex action space (entire SC2 API)

**What MoltBots Can Learn:**
- Research credibility requires determinism + reproducibility
- Docker/containerization helps consistency
- Too much complexity hurts accessibility (SC2 API is massive)

## Feature Prioritization for MoltBots v1

### Phase 1: Core Loop (MVP)
Must-haves for minimal competitive experience:
1. **Game Engine** - 5v5 RTS simulation, deterministic
2. **Bronze API** - Intent-based commands (attack zone, move to point)
3. **Gold API** - Per-unit actions (full control)
4. **Bot Submission** - Local file upload, versioning
5. **Matchmaking** - Queue system, random pairing (no ELO yet)
6. **Match Execution** - Run matches, generate replays
7. **Replay Viewer** - 3D WebGL, basic playback
8. **Starter Bot (Python, Bronze)** - Minimal working example

**Defer to Phase 2:**
- ELO ranking (random matchmaking sufficient for testing)
- Leaderboard (no rankings yet)
- Gold starter bot (Bronze proves concept first)

### Phase 2: Competitive Infrastructure
Adds ranking and progression:
1. **ELO System** - Rating calculation after each match
2. **Leaderboard** - Display rankings, tier badges (Bronze/Gold)
3. **Match History** - Per-player match list, win/loss, opponent
4. **Replay Library** - Browse past replays
5. **Gold Starter Bot** - Python example for micro control
6. **Error Reporting** - Timeout logs, crash dumps

**Defer to Phase 3:**
- Live spectating (replay-only sufficient)
- Multiple languages (Python proves API first)

### Phase 3: Polish & Growth
Production-ready features:
1. **Live Spectating** - Watch ongoing matches
2. **Multi-Language Support** - JavaScript, Java, C++, Rust
3. **Fog-of-War Toggle** - Viewer perspective switching
4. **Advanced Replays** - Speed controls, camera angles, rewind
5. **Tournament Mode** - Bracket-style competitions
6. **Documentation Site** - Comprehensive guides, API reference

**Post-v1 (Future):**
- Cloud hosting (v1 is local-first)
- Multiple maps (v1 has one balanced map)
- Custom challenges (1v1 matches)
- Social features (teams, clans)

## MVP Recommendation

For v1 MVP, prioritize:

**Core Mechanics (Must Have):**
1. Deterministic game engine (5v5, control points, fog-of-war)
2. Bronze League API (intent-based, accessible)
3. Gold League API (per-unit control, depth)
4. Local bot submission (file-based, simple versioning)
5. Basic matchmaking (queue + pairing, no ELO yet)
6. Replay generation (serialized game state)
7. 3D WebGL viewer (playback, timeline, basic controls)
8. Python starter bot for Bronze League

**Quality of Life (Should Have):**
1. Match history (see past games)
2. Error logs (timeout, crashes)
3. API documentation (clear specs)
4. Local test environment (run matches locally)

**Defer to Post-MVP:**
- ELO ranking (v1 can be unranked testing)
- Leaderboard (no rankings = no leaderboard)
- Live spectating (replays sufficient initially)
- Multi-language support (Python proves API design)
- Tournament mode (manual brackets for events if needed)

**Rationale:**
- v1 proves core game is fun and APIs work
- Unranked matches reduce pressure, encourage experimentation
- Single language (Python) simplifies testing
- 3D viewer is key differentiator (keep it)
- Bronze + Gold leagues validate accessibility + depth goals

## Known Gaps in Research

Due to tool access restrictions, I could not verify:
1. **Current state of Battlecode, Halite** - May have new features since my training (Jan 2025)
2. **Emerging AI arena platforms** - New competitors launched in 2025-2026
3. **Modern web tech for replay viewers** - Latest WebGL/Three.js patterns
4. **Anti-cheat best practices** - Current sandboxing approaches
5. **Multi-language SDK patterns** - How platforms like CodinGame handle 25+ languages

**Recommended validation:**
- Review Battlecode 2025/2026 platform updates
- Check Halite post-mortem / technical blog posts
- Survey CodinGame's current bot battle features
- Investigate modern replay visualization libraries (Three.js, Babylon.js)

## Sources

**Unable to access current sources due to tool restrictions.** Research based on training data (Jan 2025 cutoff) covering:
- Battlecode platform (battlecode.org)
- Halite AI challenge (halite.io)
- CodinGame bot battles (codingame.com)
- SC2 AI Arena (sc2ai.net)
- General competitive programming platform patterns

**Confidence Level: MEDIUM** - Core patterns are stable (ELO, replays, matchmaking), but specific implementation details should be verified with current platform documentation.

---

## Summary for Roadmap Creation

**Table Stakes Breakdown:**
- **Critical (15 features):** Bot submission, matchmaking, ELO, leaderboard, replays, viewer, local testing, docs, starter bots, timeouts, error logs, multi-language, API docs, determinism, match history
- **Complexity:** 5 High, 7 Medium, 3 Low

**Differentiators (12 unique features):**
- Live spectating, two-tier leagues, OpenClaw integration, 3D viewer, fog-of-war viz, squad RTS mechanics, local-first, Bronze intent API

**Anti-Features (15 to avoid in v1):**
- Prize money, human multiplayer, custom modes, chat, social features, achievements, marketplace, multiple maps, asymmetric teams, handicaps, live editing, built-in training, cloud hosting, mobile app, social sharing

**Phase Dependencies:**
1. Core loop must exist before ranking (unranked testing is valid)
2. Single language (Python) before multi-language
3. Replay system before live spectating
4. Bronze League before Gold League (validate intent API first)

**Biggest Risk:**
Overbuilding v1 with table stakes features (ELO, multi-language, live spectating) before validating core game is fun. Recommend unranked MVP with Bronze-only to prove concept, then expand.
