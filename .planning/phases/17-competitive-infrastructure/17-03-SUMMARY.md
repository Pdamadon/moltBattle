---
phase: 17-competitive-infrastructure
plan: 03
subsystem: matchmaking
tags: [websocket, challenge-system, lifecycle, queue-pairing, rust]
requires: [17-01-database, 17-02-persistence]
provides: [direct-challenge, match-lifecycle, challenge-expiry]
affects: [18-ai-agents]
decisions:
  - "CHALLENGE_TIMEOUT_SECS=60 (1 minute expiry for stale challenges)"
  - "Rate limit: max 3 pending challenges per agent"
  - "Lifecycle messages sent for both queue-paired and challenge-paired matches"
  - "Cleanup runs every 10 seconds in background task"
  - "Disconnect cleanup sends ChallengeExpired to challenger, ChallengeDeclined to target"
key-files:
  created:
    - src/server/competitive/matchmaking.rs
    - src/server/competitive/lifecycle.rs
  modified:
    - src/server/protocol.rs
    - src/server/session.rs
    - src/server/websocket.rs
    - src/server/orchestrator.rs
    - src/main.rs
tech-stack:
  added: []
  patterns: [challenge-expiry, lifecycle-state-machine, rate-limiting]
metrics:
  duration: 5.4m
  completed: 2026-02-16
---

# Phase 17 Plan 03: Matchmaking Queue and Direct Challenges Summary

**One-liner:** Direct challenge system with 60s expiry, match lifecycle (lobby→countdown→running→complete), queue auto-pairing enhanced with lifecycle messages

## What Was Built

### Protocol Extensions
**Challenge Messages (ClientMessage):**
- `Challenge { target_agent_id }` - Initiate a challenge to another agent
- `ChallengeAccept { challenge_id }` - Accept a received challenge
- `ChallengeDecline { challenge_id }` - Decline a received challenge

**Challenge Responses (ServerMessage):**
- `ChallengeSent { challenge_id, target_name }` - Confirmation to challenger
- `ChallengeReceived { challenge_id, challenger_name }` - Notification to target
- `ChallengeAccepted { challenge_id, match_id }` - Match created (both parties)
- `ChallengeDeclined { challenge_id }` - Challenge declined (to challenger)
- `ChallengeExpired { challenge_id }` - Challenge timed out (to challenger)
- `MatchLifecycle { match_id, state }` - State transition notifications

### Challenge Management System
**PendingChallenge struct (websocket.rs):**
```rust
pub struct PendingChallenge {
    pub challenger_id: String,
    pub challenger_name: String,
    pub target_id: String,
    pub target_name: String,
    pub created_at: std::time::Instant,
}
```

**AppState.challenges HashMap:**
- Tracks pending challenges by challenge_id
- Used for validation, expiry, and cleanup

**Matchmaking module (matchmaking.rs):**
- `CHALLENGE_TIMEOUT_SECS: u64 = 60` - Challenge expiry constant
- `is_challenge_expired(created_at)` - Check if challenge has expired
- `cleanup_expired_challenges(app_state)` - Remove stale challenges and notify

### Challenge Handlers (session.rs)
**handle_challenge:**
- Validates target exists in agent_registry
- Validates target is Registered (not queued or playing)
- Rate limiting: max 3 pending challenges per agent
- Generates challenge_id via UUID
- Inserts PendingChallenge into app_state.challenges
- Sends ChallengeReceived to target, ChallengeSent to challenger

**handle_challenge_accept:**
- Looks up challenge_id in challenges map
- Validates accepting agent is the target
- Validates challenge hasn't expired (uses is_challenge_expired)
- Removes challenge from map
- Sends MatchLifecycle (lobby, countdown) to both agents
- Creates MatchRequest and sends to orchestrator
- Sends ChallengeAccepted to both agents

**handle_challenge_decline:**
- Looks up challenge_id
- Validates accepting agent is target
- Removes challenge from map
- Sends ChallengeDeclined to challenger

### Match Lifecycle State Machine
**MatchLifecycleState enum (lifecycle.rs):**
```rust
pub enum MatchLifecycleState {
    Lobby,
    Countdown { seconds_remaining: u8 },
    Running,
    Complete { winner: u8, reason: String },
}
```

**Lifecycle transitions:**
1. Queue pairing or challenge accept → Lobby
2. Lobby → Countdown (informational, 3 seconds conceptual)
3. Countdown → Running (when orchestrator sends MatchStart)
4. Running → Complete (when match ends)

**Lifecycle message integration:**
- **Queue pairing (handle_queue):** Sends lobby + countdown before MatchRequest
- **Challenge accept:** Sends lobby + countdown before MatchRequest
- **Orchestrator send_match_start:** Sends running before MatchStart
- **Orchestrator send_match_end:** Sends complete after MatchEnd and persistence

### Cleanup on Disconnect
**session.cleanup() enhanced:**
- Iterates challenges to find those involving disconnecting agent
- If agent was challenger: remove challenge, send ChallengeExpired to target
- If agent was target: remove challenge, send ChallengeDeclined to challenger
- Graceful cleanup prevents orphaned challenges

### Background Expiry Task (main.rs)
```rust
tokio::spawn(async move {
    let mut interval = tokio::time::interval(Duration::from_secs(10));
    loop {
        interval.tick().await;
        competitive::matchmaking::cleanup_expired_challenges(&cleanup_state).await;
    }
});
```
- Runs every 10 seconds
- Removes expired challenges (>60s old)
- Sends ChallengeExpired to challengers via session_tx

## Deviations from Plan

None - plan executed exactly as written.

## Decisions Made

| Decision | Rationale | Impact |
|----------|-----------|--------|
| CHALLENGE_TIMEOUT_SECS = 60 | 1 minute is reasonable for human agents, prevents stale challenges | Balances responsiveness with patience |
| Rate limit: 3 pending challenges per agent | Prevents spam, reasonable for tournament scenarios | Prevents abuse, minimal UX impact |
| Lifecycle messages for queue AND challenge matches | Consistency - both match types get same lifecycle flow | Unified agent experience |
| Cleanup runs every 10 seconds | Balances server load with cleanup latency | Acceptable 10s lag for expired notifications |
| Disconnect sends different messages (Expired vs Declined) | Distinguishes challenger leaving (Expired) from target leaving (Declined) | More informative for remaining agent |

## Test Coverage

**Protocol tests (protocol.rs):**
- `test_challenge_message_json` - Challenge JSON roundtrip
- `test_challenge_accept_message_json` - ChallengeAccept JSON roundtrip
- `test_challenge_received_server_message_json` - ChallengeReceived JSON roundtrip

**All existing tests pass:** 303 tests passing (no regressions)

## Next Phase Readiness

**COMP-01 (matchmaking queue) status:** COMPLETE
- FIFO auto-pairing when 2+ agents queued (existing from 17-02)
- Enhanced with lifecycle messages (lobby, countdown)

**COMP-02 (direct challenge) status:** COMPLETE
- Agent A can challenge Agent B via WebSocket
- Agent B receives ChallengeReceived
- Accept creates match, decline notifies challenger
- Expiry after 60 seconds with notification

**COMP-06 (match lifecycle) status:** COMPLETE
- Lifecycle state machine: Lobby → Countdown → Running → Complete
- Messages sent at all transitions
- Works for both queue-paired and challenge-paired matches

**Blockers for Phase 18 (AI Agents):**
- None - matchmaking infrastructure ready for AI agent integration

## Integration Notes

**For AI agents (Phase 18):**
- Use `Challenge { target_agent_id }` to challenge specific opponent
- Listen for `ChallengeReceived` and respond with `ChallengeAccept` or `ChallengeDecline`
- Listen for `MatchLifecycle` messages to track match state
- Lobby state indicates match is forming
- Running state indicates match has started (MatchStart will follow)
- Complete state indicates match has ended

**Queue-based matching:**
- Send `Queue {}` to enter matchmaking
- FIFO pairing still works (existing from 17-02)
- Now includes lifecycle messages (lobby, countdown)

**Challenge expiry handling:**
- Listen for `ChallengeExpired` if you're the challenger
- Listen for `ChallengeDeclined` if target disconnects before responding
- Expired challenges are cleaned up automatically every 10 seconds

## Performance Notes

- Challenge validation is O(1) for registry/assignments lookups
- Rate limiting requires O(n) scan of challenges HashMap (max ~dozen challenges typical)
- Cleanup every 10 seconds scans all pending challenges (expected <10 in practice)
- No performance concerns for typical scale (<100 concurrent agents)

## Files Modified

**Created:**
- `src/server/competitive/matchmaking.rs` - Challenge expiry logic
- `src/server/competitive/lifecycle.rs` - Lifecycle state enum

**Modified:**
- `src/server/protocol.rs` - Challenge protocol messages
- `src/server/session.rs` - Challenge handlers, lifecycle integration
- `src/server/websocket.rs` - PendingChallenge struct, AppState.challenges
- `src/server/orchestrator.rs` - Lifecycle messages in match start/end
- `src/main.rs` - Background cleanup task
- `src/server/competitive/mod.rs` - Added matchmaking + lifecycle modules
- `src/cli/runner.rs` - AppState challenges field initialization

## Commits

- `1c210e1` - feat(17-03): add challenge protocol and matchmaking infrastructure
- `684c385` - feat(17-03): implement challenge handlers and lifecycle state machine
