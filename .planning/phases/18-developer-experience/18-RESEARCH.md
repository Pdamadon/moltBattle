# Phase 18: Developer Experience - Research

**Researched:** 2026-02-16
**Domain:** API documentation, starter bots, error reporting for game AI
**Confidence:** MEDIUM

## Summary

Developer experience for game AI APIs requires three core pillars: comprehensive API documentation with working examples, minimal working starter code that demonstrates key concepts, and descriptive error messages that help developers debug quickly. This research focused on best practices for documenting WebSocket-based game APIs, creating educational starter bots, and designing validation error messages.

The current codebase already has strong foundations: the protocol is defined in src/server/protocol.rs with JSON schema tests, there is a sophisticated validation system in src/server/validation.rs with descriptive error codes and messages, and a working LLM agent exists at agents/llm_agent.py. The phase will build on these by creating reference documentation, a simplified Python starter bot for learning, and enhanced error messages.

**Primary recommendation:** Use a multi-tier documentation approach (Quickstart -> Tutorial -> Reference) with inline JSON examples, create a minimal starter bot that demonstrates the economic loop without LLM complexity, and ensure all validation errors include actionable guidance.

## Standard Stack

The established libraries/tools for this domain:

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| JSON Schema | Draft 2020-12 | API message schema documentation | Standard for documenting JSON-based APIs, provides validation and tooling support |
| Markdown | CommonMark | Documentation format | Universal, git-friendly, renders everywhere |
| Python | 3.10+ | Starter bot language | Already used by llm_agent.py, accessible to AI researchers |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| websockets | 12.0+ | Python WebSocket client | Already used in project, simplifies connection handling |
| JSON | stdlib | Message serialization | Built-in, no dependencies needed |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Markdown docs | AsyncAPI spec | AsyncAPI is more formal but adds tooling complexity; Markdown is more accessible |
| Python starter | JavaScript/TypeScript | JS has broader web game dev audience, but Python is standard in AI/ML research |
| Hand-rolled docs | OpenAPI/Swagger | OpenAPI doesn't natively support WebSocket; better for REST APIs |

**Installation:**
```bash
# Already in agents/requirements.txt
pip install websockets>=12.0
```

## Architecture Patterns

### Recommended Documentation Structure
```
docs/
├── README.md                    # Project overview
├── QUICKSTART.md               # 5-minute "hello world" connection
├── API_REFERENCE.md            # Complete message schemas
└── examples/
    ├── minimal_bot.py          # Simplest possible bot (Phase 18)
    └── llm_agent.py            # Full LLM agent (existing)
```

### Pattern 1: Tiered Documentation (Quickstart -> Tutorial -> Reference)
**What:** Structure documentation from simplest to most comprehensive
**When to use:** When API has complexity but needs to be accessible to beginners
**Example:**
```markdown
# QUICKSTART.md (5 minutes)
1. Connect to ws://localhost:3030/ws
2. Send Register message
3. Send Queue message
4. Receive Observe messages

# API_REFERENCE.md (complete reference)
## ClientMessage::Register
{
  "type": "register",
  "agent_name": "string",
  "version": "string"
}
Response: ServerMessage::Registered { agent_id: "uuid" }
```

### Pattern 2: Example-First API Documentation
**What:** Show working JSON examples before describing fields
**When to use:** For message-based APIs where concrete examples clarify structure
**Example:**
```markdown
## Build Action
**Example:**
{
  "type": "action",
  "tick": 42,
  "actions": [{
    "type": "build",
    "unit_id": {"team": 0, "index": 0},
    "building_type": "Barracks",
    "position_x": 10,
    "position_y": 15
  }]
}

**Fields:**
- unit_id: Worker that constructs (must be UnitType::Worker)
- building_type: "TownHall" | "Barracks" | "Armory" | ...
- position_x, position_y: Top-left corner of building footprint
```

### Pattern 3: Minimal Working Example (MWE) Starter Bot
**What:** Stripped-down bot demonstrating core loop without extra features
**When to use:** Educational starter code that teaches API fundamentals
**Structure:**
```python
# minimal_bot.py - ~100 lines
# 1. Connect and authenticate
# 2. Queue for match
# 3. On MatchStart, identify workers
# 4. Economic loop:
#    - Workers gather minerals
#    - Build Barracks when resources available
#    - Produce Marines from Barracks
# 5. Handle errors gracefully
```

### Anti-Patterns to Avoid
- **Comprehensive first documentation:** Don't start with complete API reference; users need quick wins
- **Example-free schemas:** JSON schemas without concrete examples are hard to parse
- **Kitchen-sink starter bot:** Don't include advanced features (LLM, streaming, optimizations) in starter code
- **Error codes without context:** Don't just send `{"error": "invalid_build"}` - include what's wrong and how to fix it

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| API schema validation | Custom JSON validator | JSON Schema with tests (existing pattern) | Already done in protocol.rs tests; provides clear contract |
| WebSocket message examples | Manual message construction | Use existing protocol.rs test cases | Tests already show every message type with correct format |
| Starter bot architecture | New bot from scratch | Simplify existing llm_agent.py | Remove LLM complexity, keep proven connection/state handling |
| Error message formatting | Ad-hoc string templates | ValidationError enum (already exists) | validation.rs already has descriptive, structured errors |

**Key insight:** The codebase already has strong patterns for API definition, validation, and error handling. The documentation phase should expose and explain these existing patterns rather than creating parallel systems.

## Common Pitfalls

### Pitfall 1: Schema-Message Format Mismatch
**What goes wrong:** Documentation shows message format that doesn't match actual serde serialization
**Why it happens:** Rust's serde uses `#[serde(tag = "type", rename_all = "snake_case")]` which affects JSON output
**How to avoid:**
- Always test message examples by round-tripping through serde_json
- Reference protocol.rs test cases which verify exact JSON format
- Document the serde attributes that affect message structure
**Warning signs:** Users report "parse_error" despite following documented format

### Pitfall 2: Starter Bot Feature Creep
**What goes wrong:** Starter bot includes LLM integration, streaming, optimization, making it hard to understand
**Why it happens:** Desire to show "real" bot capabilities
**How to avoid:**
- Limit starter to <150 lines total
- Fixed strategy only (no LLM, no decision logic)
- Inline comments explaining every step
- Single file with no external dependencies beyond websockets
**Warning signs:** Users ask "where do I start?" when looking at starter code

### Pitfall 3: Error Messages Without Action Guidance
**What goes wrong:** Errors say what's wrong but not how to fix it
**Why it happens:** Validation focuses on detection, not guidance
**How to avoid:**
- Every error message should suggest a fix
- Include relevant game state in error (e.g., "have 100 minerals, need 150")
- Reference documentation section for complex errors
**Warning signs:** Users repeatedly make the same mistake after seeing error
**Example from validation.rs:**
```rust
// GOOD (existing):
ValidationError::InsufficientMinerals { have: 100, need: 150 }
-> "Need 150 minerals but only have 100"

// BETTER (enhancement):
-> "Need 150 minerals but only have 100. Workers gather minerals with
    Gather action. See docs/API_REFERENCE.md#gathering"
```

### Pitfall 4: Documentation Staleness
**What goes wrong:** Documentation falls out of sync with code as API evolves
**Why it happens:** Docs updated separately from code changes
**How to avoid:**
- Keep protocol message examples in test suite (protocol.rs already does this)
- Documentation references test cases as source of truth
- CI checks that example JSON in docs parses correctly
**Warning signs:** Users report "this doesn't work" for documented examples

### Pitfall 5: Assuming WebSocket Familiarity
**What goes wrong:** Documentation assumes users know WebSocket handshake, framing, state management
**Why it happens:** WebSocket is "standard" but many AI researchers haven't used it
**How to avoid:**
- Quickstart shows complete connection code, not just message format
- Explain websocket URL format (ws://host:port/path)
- Show both connection success AND error handling
**Warning signs:** Users ask "how do I connect?" despite API reference existing

## Code Examples

Verified patterns from official sources:

### WebSocket Connection Pattern
```python
# Source: Based on llm_agent.py existing pattern (simplified)
import asyncio
import json
import websockets

async def connect_and_register(server_url: str, agent_name: str):
    """Connect to game server and register agent"""
    async with websockets.connect(server_url) as ws:
        # Send registration
        await ws.send(json.dumps({
            "type": "register",
            "agent_name": agent_name,
            "version": "1.0"
        }))

        # Wait for confirmation
        msg = json.loads(await ws.recv())
        if msg["type"] != "registered":
            raise RuntimeError(f"Registration failed: {msg}")

        agent_id = msg["agent_id"]
        print(f"Registered as {agent_id}")
        return agent_id

# Usage
asyncio.run(connect_and_register("ws://localhost:3030/ws", "my_bot"))
```

### Economic Loop Pattern (Starter Bot Core)
```python
# Source: Pattern to be created in DX-02 (based on llm_agent.py state tracking)
def plan_economic_actions(state):
    """Simple economy: workers gather, build barracks, produce marines"""
    actions = []

    # Workers gather minerals
    for worker in state.my_workers:
        if worker.alive:
            actions.append({
                "type": "gather",
                "unit_id": worker.unit_id,
                "resource_type": "minerals",
                "target_x": MINERAL_PATCH_X,
                "target_y": MINERAL_PATCH_Y
            })

    # Build Barracks if we have resources and no barracks yet
    if state.minerals >= 150 and not state.has_barracks:
        worker = state.idle_worker()
        if worker:
            actions.append({
                "type": "build",
                "unit_id": worker.unit_id,
                "building_type": "Barracks",
                "position_x": BUILD_X,
                "position_y": BUILD_Y
            })

    # Produce Marines from Barracks
    for barracks in state.my_barracks:
        if barracks.queue_length < 5 and state.minerals >= 50:
            actions.append({
                "type": "produce",
                "building_id": barracks.building_id,
                "unit_type": "Marine"
            })

    return actions
```

### Error Handling Pattern
```python
# Source: llm_agent.py pattern for handling ServerMessage::Error
async def handle_server_message(msg):
    """Process server messages and handle errors gracefully"""
    msg_type = msg.get("type")

    if msg_type == "error":
        code = msg.get("code", "unknown")
        message = msg.get("message", "")
        tick = msg.get("tick")

        # Log descriptive error
        if tick:
            print(f"[Tick {tick}] Error {code}: {message}")
        else:
            print(f"Error {code}: {message}")

        # Take corrective action based on error type
        if code == "insufficient_minerals":
            # Continue gathering, wait for resources
            pass
        elif code == "invalid_placement":
            # Try different build location
            pass
        elif code == "unit_not_found":
            # Unit may have died, refresh state
            pass

    elif msg_type == "observe":
        # Update game state
        pass
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Generic error strings | Structured ValidationError enum | Phase 14 (Agent API) | Enables descriptive, actionable error messages |
| No agent examples | LLM agent with streaming | Phase 14 | Provides reference but too complex for learning |
| Informal protocol | Serde-validated protocol.rs | Phase 2 | JSON format is well-defined and tested |

**Deprecated/outdated:**
- **Manual JSON construction in tests:** protocol.rs now uses serde round-trip tests (lines 242-531)
- **String-only errors:** validation.rs now provides structured errors with context (lines 14-205)

## Open Questions

Things that couldn't be fully resolved:

1. **Documentation hosting location**
   - What we know: Can use docs/ directory in repo (git-friendly, versioned with code)
   - What's unclear: Whether to also generate hosted docs (GitHub Pages, etc.) or keep in-repo only
   - Recommendation: Start with markdown in repo (DX-01), defer hosted docs to later if needed

2. **Starter bot feature scope**
   - What we know: Should demonstrate Build, Produce, Gather (economy basics)
   - What's unclear: Whether to include combat (Attack, AttackBuilding) or stop at economy
   - Recommendation: Economy only for minimal starter (~100 lines), let llm_agent.py show combat

3. **Error message enhancement scope**
   - What we know: validation.rs already has good descriptive errors
   - What's unclear: Whether to add documentation links in error messages or keep them self-contained
   - Recommendation: Add documentation pointers for complex errors (build placement, prerequisites)

## Sources

### Primary (HIGH confidence)
- /Users/peteramadon/programming/games/moltBattle/src/server/protocol.rs - Complete message schema with serde tests
- /Users/peteramadon/programming/games/moltBattle/src/server/validation.rs - Existing validation error messages
- /Users/peteramadon/programming/games/moltBattle/agents/llm_agent.py - Working reference agent implementation

### Secondary (MEDIUM confidence)
- [WebSockets: The Complete Guide for 2026](https://devtoolbox.dedyn.io/blog/websocket-complete-guide) - WebSocket best practices and message validation patterns
- [AsyncAPI for WebSocket API Documentation](https://www.asyncapi.com/blog/websocket-part2) - AsyncAPI patterns for documenting WebSocket APIs
- [API Documentation Best Practices (Postman)](https://www.postman.com/api-platform/api-documentation/) - Multi-tier documentation structure (Quickstart/Tutorial/Reference)
- [Stoplight API Documentation Guide](https://stoplight.io/api-documentation-guide) - Example-first documentation approach
- [Stripe API Reference](https://docs.stripe.com/api) - Gold standard for API reference structure
- [StarCraft II Client API](https://blizzard.github.io/s2client-api/) - Similar game AI API with comprehensive docs
- [python-sc2 Library](https://github.com/BurnySc2/python-sc2) - Python RTS bot library, demonstrates starter bot patterns
- [Best Practices for API Error Handling (Postman)](https://blog.postman.com/best-practices-for-api-error-handling/) - Error message design principles
- [Form Validation Error Messages (NN/G)](https://www.nngroup.com/articles/errors-forms-design-guidelines/) - Error message clarity and actionability
- [JSON Schema Official Docs](https://json-schema.org/) - JSON Schema specification and patterns
- [Short, Self Contained, Correct Example (SSCCE)](https://sscce.org/) - Minimal working example principles

### Tertiary (LOW confidence - general patterns)
- Multiple WebSearch results on API documentation structure (2026)
- WebSearch results on minimal working examples and starter code patterns

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - Tools are already in use (Python, websockets, JSON, Markdown)
- Architecture: MEDIUM - Documentation patterns are well-established but not verified for this specific API yet
- Pitfalls: HIGH - Based on direct examination of existing code and common API documentation issues
- Error reporting: HIGH - validation.rs already implements structured errors, just needs documentation enhancement

**Research date:** 2026-02-16
**Valid until:** 2026-03-16 (30 days - stable domain, documentation best practices change slowly)
