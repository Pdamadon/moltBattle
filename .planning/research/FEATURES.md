# Feature Landscape: RTS Economy & Production for AI Agents

**Domain:** AI-first RTS game expansion (economy, building, production)
**Researched:** 2026-02-14
**Context:** Adding RTS mechanics to existing tactical AI-vs-AI battleground

---

## Table Stakes

Features users expect from RTS economy/production systems. Missing these = incomplete RTS experience.

| Feature | Why Expected | Complexity | Notes | Dependencies |
|---------|--------------|------------|-------|--------------|
| **Worker auto-harvest** | AI agents need "set and forget" resource gathering without constant micro | Low | Workers pathfind to mineral/gas, harvest when adjacent, auto-return when full. SC2 model. | Existing pathfinding, worker units |
| **Mineral saturation model** | Predictable income scaling. Industry standard: 2-3 workers per patch for optimal efficiency | Medium | SC2: 2 workers/patch optimal, 3 workers/patch saturated. Diminishing returns beyond that. Clear economic targets for AI. | Worker assignment system |
| **Gas geyser + Refinery** | Two-resource economy standard (minerals = common, gas = advanced). Requires building on geyser. | Medium | AoE/SC model: build structure on top of geyser, then assign workers. Infinite but slow. Gas bottlenecks tech. | Building placement, worker routing |
| **Production queue (depth 5)** | Queue multiple units so buildings stay productive without constant babysitting | Low | SC2 model: queue up to 5 units, auto-produce sequentially. Deep enough for AI planning cycles, not infinite spam. | Building production state machine |
| **Supply cap system** | Strategic limit on army size. Forces choice between economy and army. | Medium | SC2 supply model: max 100, buildings provide +10. Production blocked when capped. Creates strategic tension. | Supply tracking, build blocking |
| **Building placement validation** | Server validates footprint, terrain passability, no-overlap | Medium | SC2/AoE model: validate placement server-side. Reject invalid commands (don't silently fail). Return error to agent. | Collision detection, pathability validation |
| **Construction channeling** | Worker builds over time, vulnerable during construction. Building starts at low HP. | Medium | SC2 model: worker channels at site, building scales HP from 10% to 100% during build time. Attackable mid-construction. | Worker state machine, building HP scaling |
| **Tech prerequisites** | Linear tech tree (Barracks → Armory → Tech Lab). Clear progression. | Low | Standard RTS model. Can't build Armory without Barracks. Enforced server-side. Simple dependency graph. | Building unlock system |
| **Flat armor reduction** | Armor subtracts from damage (after type multipliers). Min damage = 1. | Low | SC1/WC3 model: `damage = max(1, base * multiplier - armor)`. Simple math, clear impact. AI can reason about it. | Combat calculation update |
| **3-level upgrades** | Weapon +1/+2/+3, Armor +1/+2/+3. Industry standard depth. | Medium | SC2 model: must research in order, global effect, cumulative bonuses. Not overwhelming (unlike AoE2's 10+ upgrades per unit type). | Upgrade research system, global modifiers |
| **Building destruction = loss** | Destroying Town Hall cripples economy. Destroying production stops reinforcements. | Low | Standard RTS. Buildings have HP, attackable. 0 HP = destroyed permanently. No rebuild refund. Stakes for base defense. | Building HP system (exists for units) |
| **Cancel with partial refund** | Cancel production/construction = 75% resource refund. Allows pivoting strategy. | Low | SC2 model: 75% minerals/gas refunded, worker freed (if constructing), building/unit destroyed. | Transaction rollback system |
| **Rally points** | Set spawn location for produced units. Prevents manual move after every unit. | Low | SC2/WC3 model: click building, set rally point. All units spawn and auto-move there. Essential for AI. | Unit spawn routing |
| **Fog of war on buildings** | Can't see enemy production unless scouted. Scouting reveals tech choices. | Low | Existing fog system, extend to buildings. Buildings provide vision radius. Unscouted buildings hidden from observations. | Existing fog-of-war system |

---

## Differentiators

Features that set MoltBots apart or add depth beyond basic RTS. Not expected, but valuable for AI agents.

| Feature | Value Proposition | Complexity | Notes | Dependency |
|---------|-------------------|------------|-------|------------|
| **No micro-harvesting** | Workers auto-gather when adjacent (no "right-click spam"). AI agents avoid APM micro-tax. | Low | Simplification vs SC2 (which requires repeated gather commands). Worker AI: if adjacent to mineral, start harvesting. If full, return to Town Hall. Loop. | Worker state machine |
| **Finite minerals** | Mineral patches deplete (1500 per patch). Forces expansion, creates map control tension. | Medium | SC2 model. Depletion timer starts map control race. AI must track remaining minerals, plan expansions. Clear economic pressure. | Resource depletion tracking |
| **Building HP scales during construction** | Attacking enemy expansions mid-build is viable harassment. Rewards scouting. | Low | Buildings start at 10% HP, scale linearly to 100% over build time. Punishes greedy unscouted expansions. | Building HP interpolation |
| **One upgrade per building at a time** | Can't spam all upgrades simultaneously. Forces prioritization. | Low | SC2 model: Armory can research Weapons 1 OR Armor 1, not both. Queue depth = 1 for upgrades. Strategic choices. | Upgrade queue constraint |
| **Qualitative abilities via tech upgrades** | Stim Pack, Siege Mode, Cloak unlock new unit behaviors (not just stat boosts). | High | Grey Goo / C&C model: upgrades change unit function. Stim = +attack speed, Siege = new attack mode. Visible impact vs invisible +1 damage. | Ability unlock system, ability implementations |
| **Hard counters via damage types** | Fire vs Light = 150%, Concussive vs Armored = 150%. Composition matters more than numbers. | Medium | C&C model: hard counters reward scouting and counter-production. Firebats delete marine balls. Marauders delete tanks. AI must scout and adapt. | Damage type multiplier table |
| **High ground advantage** | +1 range, 30% miss chance attacking uphill. Positional strategy layer. | Medium | SC2 model. Ramps create defensible chokes. High ground units see further. Adds tactical depth without pixel-perfect micro. | Elevation system, vision/combat modifiers |
| **Watchtowers** | Cheap vision structures (50m, radius 10). AI-friendly scouting alternative to Scout micro. | Low | Static vision, no micro needed. Plant watchtower at expansion, gain permanent vision. AI can afford to spend 50m for vision. | Building vision system (table stakes) |
| **Supply from buildings destroyed** | Losing Supply Depots reduces supply cap, forces unit death if over-cap. | Medium | WC3 model: supply cap decreases immediately. Units over cap take damage until supply normalizes. Punishes supply-sniping. High risk/reward. | Supply cap enforcement, over-cap damage |
| **Gas is infinite but slow** | Gas never depletes but harvests slow (4 gas/trip). Late-game gas economy is patience, not expansion count. | Low | Different from SC2 (finite gas). Simplifies AI planning (don't track gas depletion), but gas still bottlenecks advanced units. | Resource harvesting rate config |
| **Splash damage with friendly fire** | Tank siege mode, Firebat cone hit allies too. Positioning matters. | High | SC1 Siege Tank model. Adds positional complexity. AI must space units or avoid splashing own army. Increases skill ceiling. | AOE damage system, friendly fire calculation |

---

## Anti-Features

Features to explicitly NOT build. Common RTS mistakes or AI-hostile mechanics.

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| **Auto-reseed mechanics (AoE2 farms)** | Farms auto-replant but cost wood. Creates hidden resource drain AI agents struggle to predict. Adds invisible economic complexity. | Use infinite gas geysors (slow harvest) instead of depletable farms. Mineral patches deplete but workers auto-switch to other patches. No hidden costs. |
| **Complex worker transfer logic** | AoE2: farms exhaust, workers idle until reassigned. SC2: mineral patches deplete, workers need manual reassignment. Micro-intensive. | When mineral patch depletes, worker auto-switches to nearest available patch OR idles if none (clear signal to agent: "expand now"). |
| **Percentage-based upgrades** | "+10% damage" is hard for AI to reason about. Unclear ROI vs flat "+1 damage". | Flat bonuses only: Weapons +1/+2/+3 damage (not +5%/+10%/+15%). Clear linear scaling. |
| **Tech tree branches** | "Research A OR B, mutually exclusive" forces complex decision trees. Hard to reverse if wrong. | Linear prerequisites (Barracks → Armory → Tech Lab). All upgrades can eventually be researched (order matters, not exclusion). |
| **Manual worker micro** | SC2 requires "select worker, right-click mineral" per worker. High APM tax for AI agents issuing JSON commands. | Auto-harvest when adjacent. Workers pathfind to assigned resource, loop harvest automatically. Agent command: "assign worker to mineral patch 3" = set-and-forget. |
| **Percentage miss chance** | "30% miss" creates RNG variance. AI agents struggle with probabilistic outcomes in decision-making. | Use deterministic mechanics where possible. Exception: high ground 30% miss is acceptable (clear positional advantage, not unit RNG). |
| **Over-complex counter systems** | WarCraft 3: 7 armor types, 6 attack types, 42-cell multiplier table. Overwhelming for AI planning. | 3 armor types (Light, Armored, Structure), 5 damage types (Normal, Concussive, Explosive, Fire, Piercing). 15-cell table. Learnable. |
| **Micro-dependent abilities** | StarCraft Blink (teleport) requires pixel-perfect timing and positioning. Marines kiting Zerglings requires frame-perfect stutter-step. | Abilities that are effective when triggered, not when perfectly timed. Stim = activate before fight. Siege Mode = deploy at position. Smoke = area denial. |
| **Production queue depth > 5** | Infinite queues (SC2 allows 999+) let agents dump all minerals into one building, reducing strategic choice. | Max queue depth = 5. Forces building multiple production structures for scaling. More strategic (spread production) vs "queue 50 marines, AFK". |
| **Upkeep tax** | WC3 reduces income when army exceeds thresholds. Hidden penalty, confusing for AI. | Supply cap = hard limit (100). Clear, predictable. No hidden income penalties. |
| **Unit veterancy / leveling** | Units gain XP, level up, become stronger. Adds state complexity (each unit has unique stats). Snowball mechanic. | All units of same type have identical stats (modulo global upgrades). Predictable. Fresh unit = veteran unit. |
| **Building on creep / power fields** | SC2 Zerg can only build on creep. Protoss buildings need pylon power radius. Adds placement complexity. | Buildings can be placed anywhere on passable terrain (with footprint validation). Simpler for AI pathfinding and planning. |
| **Resource trading / markets** | AoE2 markets let you trade wood for gold. AI must predict exchange rates, optimize trade routes. | Two resources (minerals, gas). No conversion. Gather what you need. Clear resource costs. |
| **Separate building/unit upgrade tracks** | AoE2: infantry upgrades at Blacksmith, buildings at University, siege at Siege Workshop. Fragmented. | All unit upgrades at Armory. Tech upgrades at Tech Lab. Clear centralization. |
| **Air units** | Adds third dimension (ground, air, anti-air). Doubles complexity for AI threat assessment. | Ground-only. Simplifies targeting, pathfinding, threat evaluation. |

---

## Feature Dependencies Graph

```
Core Systems (must exist first):
├─ Worker unit (harvest, build, move, attack)
├─ Pathfinding (existing)
├─ Fog of war (existing)
└─ Combat system (existing, needs damage type extension)

Economy Layer:
├─ Mineral patches (map objects, finite resources)
├─ Gas geysers (map objects, infinite resources)
├─ Worker auto-harvest (state: move → harvest → return → repeat)
├─ Worker saturation tracking (per mineral patch)
├─ Resource depletion (mineral patches decrease over time)
└─ Refinery building (built on gas geyser, enables gas harvesting)

Building Layer:
├─ Building placement validation (footprint, passability)
├─ Construction channeling (worker state, building HP scaling)
├─ Building HP system (extend existing unit HP)
├─ Building vision radius (extend fog-of-war)
├─ Building destruction (HP = 0 → destroyed, no refund)
└─ Tech prerequisites (dependency graph: Barracks → Armory → Tech Lab)

Production Layer:
├─ Production queue (per building, max depth 5)
├─ Supply cap system (used/cap tracking, block production when full)
├─ Unit spawn + rally points (spawn adjacent, auto-move to rally)
├─ Cancel production (refund 75%, remove from queue)
└─ Worker production (Town Hall produces workers)

Upgrade Layer:
├─ Upgrade research (per building, queue depth 1)
├─ Global upgrade tracking (Weapons 1/2/3, Armor 1/2/3)
├─ Tech unlock upgrades (Stim, Siege, Cloak enable abilities)
└─ Upgrade prerequisites (Weapons 1 → 2 → 3 linear)

Combat Extension Layer:
├─ Armor types (Light, Armored, Structure per unit/building)
├─ Damage types (Normal, Concussive, Explosive, Fire, Piercing per attack)
├─ Damage multiplier table (15 cells: 5 damage × 3 armor)
├─ Flat armor reduction (subtract armor after multiplier)
├─ Splash damage (Tank siege, Firebat cone, Disruptor nova)
└─ Friendly fire (splash damage hits allies)

Ability Layer (depends on upgrades):
├─ Stim Pack (Marine: +attack speed, -10 HP)
├─ Siege Mode (Tank: toggle mobile/siege, change range/damage)
├─ Cloak (Scout: invisibility, breaks on attack)
└─ Detector Ping (Scout: reveal cloaked in radius)
```

---

## MVP Recommendation

For MVP (minimum viable RTS expansion), prioritize this sequence:

### Phase 1: Core Economy (Week 1-2)
1. Worker auto-harvest (move to mineral, harvest when adjacent, return when full)
2. Mineral patches (finite: 1500 per patch, 6 patches per base)
3. Gas geysers + Refinery building (infinite gas, 3 workers optimal)
4. Supply system (cap = 100, Town Hall +10, Supply Depot +10, block production when full)
5. Town Hall (resource drop-off, worker production, supply provider)

**Why first:** Economy is the foundation. Without resources, nothing else functions. AI agents need working economy before they can build armies.

### Phase 2: Production Buildings (Week 3)
6. Barracks (produces Marine, Marauder)
7. Building placement validation (footprint check, passability check, no overlap)
8. Construction channeling (worker channels, building HP scales 10% → 100%)
9. Production queue (depth 5, sequential auto-production)
10. Rally points (produced units auto-move to rally position)

**Why second:** Production buildings convert economy into army. This completes the core RTS loop: gather → build → produce → attack.

### Phase 3: Combat Depth (Week 4)
11. Armor types (Light, Armored, Structure)
12. Damage types + multiplier table (5 damage × 3 armor = 15 cells)
13. Flat armor reduction formula
14. Marine, Marauder, Tank units (existing units adapted to new armor/damage system)

**Why third:** Counter-system creates strategic composition choices. AI must scout, identify opponent composition, counter-produce.

### Defer to Post-MVP:
- **Armory + Tech Lab**: Advanced buildings can wait. Barracks-only reduces complexity for MVP.
- **Upgrades**: Skip Weapons/Armor/Tech upgrades initially. Flat unit stats are sufficient for core loop validation.
- **Advanced units**: Firebat, Disruptor, Sniper, Scout add variety but aren't core to economy → production → composition loop.
- **Abilities**: Stim, Siege Mode, Cloak are differentiators but not table stakes. Core units work without them.
- **High ground**: Positional advantage adds depth but isn't core to economy testing.
- **Splash damage**: Tank siege mode, Firebat cone can wait. Single-target combat validates counter system.

**MVP Success Criteria:**
- AI agent can gather minerals and gas
- AI agent can build Barracks, produce Marines and Marauders
- AI agent can expand to natural (build Town Hall at expansion)
- AI agent can scout and counter-produce (see Marines → make Marauders with Concussive damage)
- Games are decided by economy management + army composition (not just unit micro)

---

## AI-Specific Design Patterns

Based on microRTS, SC2LE, and RTS AI research:

### Pattern 1: Discrete Decision Points Over Continuous Micro
**What works:** Buildings have fixed build times. Workers auto-harvest. Rally points auto-move units.
**Why:** AI agents issue commands at fixed intervals (1-2 seconds for LLMs). Continuous micro (kiting, stutter-step) is APM-gated and favors coded bots over LLMs.

### Pattern 2: Saturation Targets as Economic Benchmarks
**What works:** 2 workers/mineral patch = optimal. 3 workers/gas geyser = optimal. Clear saturation targets.
**Why:** AI agents can set economic goals: "saturate main base (16 workers), then build army". No guesswork, no diminishing returns calculus.

### Pattern 3: Hard Counters Over Soft Stat Advantages
**What works:** Fire vs Light = 150% (Firebats delete Marines). Concussive vs Armored = 150% (Marauders delete Tanks).
**Why:** Clear scouting payoff. "Enemy has Firebats → build Marauders" is a simple decision tree. Soft counters (+5% damage) are invisible to AI reasoning.

### Pattern 4: Queue Depth = Planning Horizon
**What works:** Production queue depth 5 = ~1 minute of production (5 Marines × 12s = 60s).
**Why:** AI planning cycles are ~30-60 seconds (for LLMs). Queue depth matches planning horizon. Agent thinks: "queue 5 Marines, revisit in 1 minute."

### Pattern 5: Qualitative Upgrades Over Quantitative
**What works:** Stim Pack unlocks new ability (not +5% attack speed). Siege Mode changes unit function (not +10% range).
**Why:** Qualitative changes are detectable in observations: "Stim available: true". Quantitative changes (+1 damage) are invisible until combat logs reveal them. AI struggles to value invisible bonuses.

### Pattern 6: Expansion Forcing via Depletion
**What works:** Mineral patches deplete at ~10-12 minutes. Forces expansion or economic collapse.
**Why:** Creates urgency. AI agents must track mineral depletion ("main base: 40% remaining → start natural expansion"). Clear timing window for map control.

### Pattern 7: Supply as Anti-Snowball Limiter
**What works:** Supply cap = 100. Max army size is bounded.
**Why:** Prevents runaway economic advantage from translating to infinite army. Losing player can still contest with 100 supply. Cap is attackable (snipe Supply Depots).

---

## Complexity Assessment

| Category | Low | Medium | High |
|----------|-----|--------|------|
| **Table Stakes** | Worker auto-harvest, rally points, cancel refund, tech prerequisites, flat armor | Saturation tracking, gas + refinery, production queue, supply cap, building placement, 3-level upgrades | — |
| **Differentiators** | No micro-harvesting, building HP scaling, upgrade queue constraint, watchtowers, infinite gas | Finite minerals, hard counters, high ground advantage, supply destruction | Qualitative abilities, splash + friendly fire |
| **Anti-Features** | All anti-features are avoided because they add complexity without strategic value | — | — |

**Total MVP Complexity Budget:** 60% Low, 35% Medium, 5% High (splash damage deferred to post-MVP reduces High bucket).

---

## Sources

### Primary (HIGH confidence)
- [GitHub - Farama-Foundation/MicroRTS](https://github.com/Farama-Foundation/MicroRTS) - AI-focused simplified RTS, design principles for agent-playable mechanics
- [GitHub - google-deepmind/pysc2](https://github.com/google-deepmind/pysc2) - StarCraft II Learning Environment, economy/production patterns for AI agents
- [Mining Minerals - Liquipedia](https://liquipedia.net/starcraft2/Mining_Minerals) - SC2 worker saturation model (2-3 workers/patch optimal, diminishing returns)
- [Game Developer: Research and Upgrades in RTS](https://www.gamedeveloper.com/design/some-thoughts-about-research-and-upgrades-in-rts-games) - Upgrade depth vs complexity tradeoffs
- [Wayward Strategy: Upgrades and Research](https://waywardstrategy.com/2020/06/08/the-tapestry-of-rts-design-upgrades-and-research/) - Qualitative vs quantitative upgrade design

### Secondary (MEDIUM confidence)
- [Game Developer: Hard Counters in RTS](https://www.gamedeveloper.com/design/in-defense-of-hard-counters-in-real-time-strategy-games) - Counter system design philosophy
- [ZetaGlest: Armor Types](https://zetaglest.github.io/attack_and_armor_types.html) - Example damage multiplier table
- [Maguro: Supply & Limits](https://www.maguro.one/2021/01/supply-limits.html) - Supply cap strategic functions
- [AoE2 Farm Auto-Reseed Discussion](https://github.com/SiegeEngineers/aoc-farm-auto-reseed) - Auto-reseed complexity issues (anti-pattern)
- [StarCraft II ArXiv Paper](https://arxiv.org/abs/1708.04782) - SC2LE environment for RL agents

### Tertiary (LOW confidence - WebSearch only)
- Various GameDev.net and Unity forums on RTS production queues, armor types - Community discussions, not authoritative but cross-validated with official sources

---

## Confidence Assessment

| Area | Confidence | Reason |
|------|------------|--------|
| Worker harvesting patterns | HIGH | SC2 saturation model documented in Liquipedia (official wiki), validated by microRTS simplification choices |
| Building placement | MEDIUM | Standard RTS pattern (SC2, AoE), no single authoritative source but consistent across games |
| Production queues | HIGH | SC2 queue depth = 5 documented, microRTS uses similar simplified queuing |
| Upgrade systems | HIGH | Multiple authoritative sources (Game Developer articles by RTS designers) on flat vs percentage, depth vs complexity |
| Counter systems | MEDIUM | Hard counter philosophy from Game Developer article, damage tables from ZetaGlest (open-source RTS), cross-validated with C&C/SC patterns |
| Supply mechanics | HIGH | SC2 supply cap (200) and strategic functions documented in Liquipedia + Maguro analysis |
| AI-specific patterns | MEDIUM | Inferred from microRTS design (simplified for AI), SC2LE environment (discrete actions), no single "best practices for AI RTS" doc |

---

## Open Questions for Implementation

1. **Worker reassignment on depletion**: When mineral patch depletes, auto-switch to nearest patch OR idle worker (signal to agent)? Recommend: idle + event log ("mineral_depleted", patch_id) so agent gets explicit signal.

2. **Supply over-cap damage**: If Supply Depot destroyed, supply cap drops. If army is 45/40, do units take damage until 5 die? Or just block production? Recommend: block production only (less punishing, clearer for AI).

3. **Building footprint overlap with units**: Can units path through buildings under construction? Recommend: yes (passable until complete), prevents worker trapping.

4. **Refinery on depleted gas**: Gas is infinite, but what if Refinery is destroyed and rebuilt? Recommend: geyser persists, rebuild on same tile works.

5. **Rally point on impassable terrain**: What if agent sets rally point on cliff? Recommend: server validates rally point passability, reject invalid commands with error.

6. **Cancel during construction HP scaling**: If building is 50% built (750 HP / 1500 HP max), agent cancels. Do they get 75% refund of full cost or partial cost? Recommend: 75% of full cost (simpler), worker freed immediately.

These questions should be resolved during implementation with bias toward "clearer for AI agents" (explicit signals, validated commands, predictable behavior).
