use crate::server::protocol::{ClientMessage, ServerMessage};
use crate::server::validation::validate_message_size;
use crate::server::websocket::{AgentInfo, AppState, MatchRequest};
use std::sync::Arc;
use tokio::sync::mpsc;

/// Session states for agent connection lifecycle
#[derive(Debug, Clone, PartialEq)]
pub enum SessionState {
    /// Initial state, only accepts Register
    Unregistered,
    /// Registered, can Queue
    Registered { agent_id: String, agent_name: String },
    /// Waiting for match
    Queued { agent_id: String },
    /// In active match
    Playing {
        agent_id: String,
        match_id: String,
        team: u8,
    },
}

/// Per-connection session state machine
pub struct AgentSession {
    state: SessionState,
    tx: mpsc::Sender<ServerMessage>,
    app_state: Arc<AppState>,
}

impl AgentSession {
    /// Create new session in Unregistered state
    pub fn new(tx: mpsc::Sender<ServerMessage>, app_state: Arc<AppState>) -> Self {
        Self {
            state: SessionState::Unregistered,
            tx,
            app_state,
        }
    }

    /// Handle incoming message from agent
    pub async fn handle_message(&mut self, text: &str) {
        // Validate message size before parsing
        if let Err(validation_error) = validate_message_size(text) {
            let error_msg = validation_error.to_error_message();
            let _ = self.tx.send(error_msg).await;
            return;
        }

        // Parse JSON into ClientMessage
        let msg: ClientMessage = match serde_json::from_str(text) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!("Failed to parse ClientMessage: {}", e);
                let _ = self
                    .tx
                    .send(ServerMessage::Error {
                        code: "parse_error".to_string(),
                        message: format!("Invalid JSON: {}", e),
                        tick: None,
                    })
                    .await;
                return;
            }
        };

        // Process message based on current state
        match (&self.state, &msg) {
            // Unregistered + Register
            (SessionState::Unregistered, ClientMessage::Register { agent_name, version }) => {
                self.handle_register(agent_name, version).await;
            }

            // Registered + Queue
            (
                SessionState::Registered { agent_id, .. },
                ClientMessage::Queue {},
            ) => {
                self.handle_queue(agent_id.clone()).await;
            }

            // Playing + Action
            (
                SessionState::Playing { .. },
                ClientMessage::Action { tick, actions },
            ) => {
                tracing::debug!("Handling Action message in Playing state");
                self.handle_action(*tick, actions).await;
            }

            // Queued + Action (transition to Playing)
            (
                SessionState::Queued { .. },
                ClientMessage::Action { tick, actions },
            ) => {
                tracing::debug!("Handling Action message in Queued state");
                self.handle_action(*tick, actions).await;
            }

            // Playing + Surrender
            (
                SessionState::Playing { agent_id, match_id, team },
                ClientMessage::Surrender {},
            ) => {
                tracing::info!("Agent {} (team {}) surrendered in match {}", agent_id, team, match_id);
                // Signal surrender to orchestrator via surrender channel
                let assignments = self.app_state.match_assignments.lock().await;
                if let Some(assignment) = assignments.get(agent_id) {
                    let surrender_tx = assignment.surrender_tx.clone();
                    let team = *team;
                    drop(assignments);
                    if surrender_tx.send(team).await.is_err() {
                        tracing::error!("Failed to send surrender signal - channel closed");
                    }
                } else {
                    drop(assignments);
                    tracing::warn!("Agent {} not assigned to any match for surrender", agent_id);
                }
            }

            // Registered + Challenge
            (
                SessionState::Registered { agent_id, .. },
                ClientMessage::Challenge { target_agent_id },
            ) => {
                self.handle_challenge(agent_id.clone(), target_agent_id.clone()).await;
            }

            // Registered + ChallengeAccept
            (
                SessionState::Registered { agent_id, .. },
                ClientMessage::ChallengeAccept { challenge_id },
            ) => {
                self.handle_challenge_accept(agent_id.clone(), challenge_id.clone()).await;
            }

            // Registered + ChallengeDecline
            (
                SessionState::Registered { agent_id, .. },
                ClientMessage::ChallengeDecline { challenge_id },
            ) => {
                self.handle_challenge_decline(agent_id.clone(), challenge_id.clone()).await;
            }

            // Any + Disconnect
            (_, ClientMessage::Disconnect { reason }) => {
                tracing::info!("Agent disconnecting: {}", reason);
                self.cleanup().await;
            }

            // Invalid state transition
            _ => {
                self.handle_invalid_transition(&msg).await;
            }
        }
    }

    /// Handle Register message
    async fn handle_register(&mut self, agent_name: &str, version: &str) {
        // Validate agent name
        if agent_name.is_empty() || agent_name.len() > 64 {
            let _ = self
                .tx
                .send(ServerMessage::Error {
                    code: "invalid_name".to_string(),
                    message: "Agent name must be 1-64 characters".to_string(),
                    tick: None,
                })
                .await;
            return;
        }

        // Validate alphanumeric + underscores only
        if !agent_name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_')
        {
            let _ = self
                .tx
                .send(ServerMessage::Error {
                    code: "invalid_name".to_string(),
                    message: "Agent name must contain only alphanumeric characters and underscores"
                        .to_string(),
                    tick: None,
                })
                .await;
            return;
        }

        // Generate UUID v4
        let agent_id = uuid::Uuid::new_v4().to_string();

        // Update state
        self.state = SessionState::Registered {
            agent_id: agent_id.clone(),
            agent_name: agent_name.to_string(),
        };

        // Add to registry
        let agent_info = AgentInfo {
            agent_id: agent_id.clone(),
            agent_name: agent_name.to_string(),
            version: version.to_string(),
            session_tx: self.tx.clone(),
        };

        self.app_state
            .agent_registry
            .lock()
            .await
            .insert(agent_id.clone(), agent_info);

        tracing::info!("Agent registered: {} ({})", agent_name, agent_id);

        // Persist agent to database
        if let Err(e) = crate::server::competitive::db::ensure_agent_exists(
            &self.app_state.db_pool,
            &agent_id,
            agent_name,
        ).await {
            tracing::error!("Failed to persist agent to database: {}", e);
        }

        // Send confirmation
        let _ = self
            .tx
            .send(ServerMessage::Registered {
                agent_id: agent_id.clone(),
            })
            .await;
    }

    /// Handle Queue message
    async fn handle_queue(&mut self, agent_id: String) {
        // Add to queue
        let mut queue = self.app_state.match_queue.lock().await;
        queue.push(agent_id.clone());
        let position = queue.len() as u32;

        // Update state
        self.state = SessionState::Queued {
            agent_id: agent_id.clone(),
        };

        tracing::info!("Agent {} queued at position {}", agent_id, position);

        // Send confirmation
        let _ = self.tx.send(ServerMessage::Queued { position }).await;

        // Check if we can pair agents for a match
        if queue.len() >= 2 {
            let agent_a = queue.remove(0);
            let agent_b = queue.remove(0);
            drop(queue);

            tracing::info!("Pairing agents for match: {} vs {}", agent_a, agent_b);

            // Send lifecycle messages to both agents
            let registry = self.app_state.agent_registry.lock().await;
            let agent_a_tx = registry.get(&agent_a).map(|info| info.session_tx.clone());
            let agent_b_tx = registry.get(&agent_b).map(|info| info.session_tx.clone());
            drop(registry);

            // Generate temporary match_id for lifecycle messages (orchestrator will create real one)
            let match_id = uuid::Uuid::new_v4().to_string();

            // Send lobby state
            if let Some(ref tx) = agent_a_tx {
                let _ = tx.send(ServerMessage::MatchLifecycle {
                    match_id: match_id.clone(),
                    state: "lobby".to_string(),
                }).await;
            }
            if let Some(ref tx) = agent_b_tx {
                let _ = tx.send(ServerMessage::MatchLifecycle {
                    match_id: match_id.clone(),
                    state: "lobby".to_string(),
                }).await;
            }

            // Send countdown state
            if let Some(ref tx) = agent_a_tx {
                let _ = tx.send(ServerMessage::MatchLifecycle {
                    match_id: match_id.clone(),
                    state: "countdown".to_string(),
                }).await;
            }
            if let Some(ref tx) = agent_b_tx {
                let _ = tx.send(ServerMessage::MatchLifecycle {
                    match_id: match_id.clone(),
                    state: "countdown".to_string(),
                }).await;
            }

            // Send match request to orchestrator
            let _ = self
                .app_state
                .match_tx
                .send(MatchRequest { agent_a, agent_b })
                .await;

            // Transition to Playing state will happen when orchestrator registers match assignment
            // For now, we stay in Queued state until MatchStart is received
        } else {
            drop(queue);
        }
    }

    /// Handle Action message
    async fn handle_action(&mut self, _tick: u64, actions: &[crate::server::protocol::UnitAction]) {
        // Get agent_id from current state
        let agent_id = match &self.state {
            SessionState::Queued { agent_id } => agent_id.clone(),
            SessionState::Playing { agent_id, .. } => agent_id.clone(),
            _ => {
                tracing::warn!("Received Action in invalid state (not Queued or Playing)");
                return;
            }
        };

        // Look up match assignment
        let assignments = self.app_state.match_assignments.lock().await;
        tracing::debug!("Looking up match assignment for agent {}, found: {}", agent_id, assignments.contains_key(&agent_id));
        if let Some(assignment) = assignments.get(&agent_id) {
            let team = assignment.team;
            let match_id = assignment.match_id.clone();
            let command_tx = assignment.command_tx.clone();
            drop(assignments);

            // Transition to Playing state if currently Queued
            if matches!(self.state, SessionState::Queued { .. }) {
                self.state = SessionState::Playing {
                    agent_id: agent_id.clone(),
                    match_id: match_id.clone(),
                    team,
                };
                tracing::debug!("Agent {} transitioned to Playing state (team {})", agent_id, team);
            }

            // Forward actions to orchestrator
            tracing::debug!("Forwarding {} actions from team {} to orchestrator", actions.len(), team);
            let send_result = command_tx.send((team, actions.to_vec())).await;
            if send_result.is_err() {
                tracing::error!("Failed to send actions to orchestrator - channel closed");
            }
        } else {
            tracing::warn!("Agent {} not assigned to any match", agent_id);
        }
    }

    /// Handle invalid state transition
    async fn handle_invalid_transition(&mut self, msg: &ClientMessage) {
        let state_name = match &self.state {
            SessionState::Unregistered => "Unregistered",
            SessionState::Registered { .. } => "Registered",
            SessionState::Queued { .. } => "Queued",
            SessionState::Playing { .. } => "Playing",
        };

        let (action_name, expected_actions) = match msg {
            ClientMessage::Register { .. } => ("register", "none (already registered)"),
            ClientMessage::Queue {} => ("queue", "register"),
            ClientMessage::Action { .. } => ("action", "be in Playing state"),
            ClientMessage::Surrender {} => ("surrender", "be in Playing state"),
            ClientMessage::Challenge { .. } => ("challenge", "be in Registered state"),
            ClientMessage::ChallengeAccept { .. } => ("challenge_accept", "be in Registered state"),
            ClientMessage::ChallengeDecline { .. } => ("challenge_decline", "be in Registered state"),
            ClientMessage::Disconnect { .. } => {
                return; // This should never happen
            }
        };

        let message = format!(
            "Cannot {} in {} state. Expected: {}",
            action_name, state_name, expected_actions
        );

        tracing::warn!("{}", message);

        let _ = self
            .tx
            .send(ServerMessage::Error {
                code: "invalid_state".to_string(),
                message,
                tick: None,
            })
            .await;
    }

    /// Handle Challenge message
    async fn handle_challenge(&mut self, agent_id: String, target_agent_id: String) {
        // Validate target exists
        let registry = self.app_state.agent_registry.lock().await;
        let target_info = registry.get(&target_agent_id).cloned();
        drop(registry);

        let Some(target_info) = target_info else {
            let _ = self.tx.send(ServerMessage::Error {
                code: "invalid_target".to_string(),
                message: "Target agent not found".to_string(),
                tick: None,
            }).await;
            return;
        };

        // Validate target is Registered (not in queue or playing)
        let queue = self.app_state.match_queue.lock().await;
        if queue.contains(&target_agent_id) {
            drop(queue);
            let _ = self.tx.send(ServerMessage::Error {
                code: "target_queued".to_string(),
                message: "Target agent is already queued".to_string(),
                tick: None,
            }).await;
            return;
        }
        drop(queue);

        let assignments = self.app_state.match_assignments.lock().await;
        if assignments.contains_key(&target_agent_id) {
            drop(assignments);
            let _ = self.tx.send(ServerMessage::Error {
                code: "target_playing".to_string(),
                message: "Target agent is already in a match".to_string(),
                tick: None,
            }).await;
            return;
        }
        drop(assignments);

        // Rate limit: check challenger doesn't have >3 pending challenges
        let challenges = self.app_state.challenges.lock().await;
        let challenger_count = challenges.values()
            .filter(|c| c.challenger_id == agent_id)
            .count();
        drop(challenges);

        if challenger_count >= 3 {
            let _ = self.tx.send(ServerMessage::Error {
                code: "rate_limited".to_string(),
                message: "Too many pending challenges".to_string(),
                tick: None,
            }).await;
            return;
        }

        // Generate challenge ID
        let challenge_id = uuid::Uuid::new_v4().to_string();

        // Get challenger name
        let registry = self.app_state.agent_registry.lock().await;
        let challenger_name = registry.get(&agent_id).map(|info| info.agent_name.clone()).unwrap_or_default();
        drop(registry);

        // Insert pending challenge
        let pending = crate::server::websocket::PendingChallenge {
            challenger_id: agent_id.clone(),
            challenger_name: challenger_name.clone(),
            target_id: target_agent_id.clone(),
            target_name: target_info.agent_name.clone(),
            created_at: std::time::Instant::now(),
        };

        let mut challenges = self.app_state.challenges.lock().await;
        challenges.insert(challenge_id.clone(), pending);
        drop(challenges);

        // Send ChallengeReceived to target
        let _ = target_info.session_tx.send(ServerMessage::ChallengeReceived {
            challenge_id: challenge_id.clone(),
            challenger_name,
        }).await;

        // Send ChallengeSent to challenger
        let _ = self.tx.send(ServerMessage::ChallengeSent {
            challenge_id,
            target_name: target_info.agent_name,
        }).await;

        tracing::info!("Challenge sent from {} to {}", agent_id, target_agent_id);
    }

    /// Handle ChallengeAccept message
    async fn handle_challenge_accept(&mut self, agent_id: String, challenge_id: String) {
        // Look up challenge
        let mut challenges = self.app_state.challenges.lock().await;
        let challenge = challenges.get(&challenge_id).cloned();

        let Some(challenge) = challenge else {
            drop(challenges);
            let _ = self.tx.send(ServerMessage::Error {
                code: "challenge_not_found".to_string(),
                message: "Challenge not found".to_string(),
                tick: None,
            }).await;
            return;
        };

        // Validate accepting agent is the target
        if challenge.target_id != agent_id {
            drop(challenges);
            let _ = self.tx.send(ServerMessage::Error {
                code: "not_challenge_target".to_string(),
                message: "You are not the target of this challenge".to_string(),
                tick: None,
            }).await;
            return;
        }

        // Validate challenge hasn't expired
        if crate::server::competitive::matchmaking::is_challenge_expired(challenge.created_at) {
            challenges.remove(&challenge_id);
            drop(challenges);
            let _ = self.tx.send(ServerMessage::Error {
                code: "challenge_expired".to_string(),
                message: "Challenge has expired".to_string(),
                tick: None,
            }).await;
            return;
        }

        // Remove challenge from map
        challenges.remove(&challenge_id);
        drop(challenges);

        // Get both agent session_tx for lifecycle messages
        let registry = self.app_state.agent_registry.lock().await;
        let challenger_tx = registry.get(&challenge.challenger_id).map(|info| info.session_tx.clone());
        let target_tx = registry.get(&challenge.target_id).map(|info| info.session_tx.clone());
        drop(registry);

        // Generate match_id (will be regenerated by orchestrator, but we use this for messages)
        let match_id = uuid::Uuid::new_v4().to_string();

        // Send lifecycle messages: lobby
        if let Some(ref tx) = challenger_tx {
            let _ = tx.send(ServerMessage::MatchLifecycle {
                match_id: match_id.clone(),
                state: "lobby".to_string(),
            }).await;
        }
        if let Some(ref tx) = target_tx {
            let _ = tx.send(ServerMessage::MatchLifecycle {
                match_id: match_id.clone(),
                state: "lobby".to_string(),
            }).await;
        }

        // Send lifecycle messages: countdown
        if let Some(ref tx) = challenger_tx {
            let _ = tx.send(ServerMessage::MatchLifecycle {
                match_id: match_id.clone(),
                state: "countdown".to_string(),
            }).await;
        }
        if let Some(ref tx) = target_tx {
            let _ = tx.send(ServerMessage::MatchLifecycle {
                match_id: match_id.clone(),
                state: "countdown".to_string(),
            }).await;
        }

        // Create MatchRequest and send to orchestrator
        let _ = self.app_state.match_tx.send(MatchRequest {
            agent_a: challenge.challenger_id.clone(),
            agent_b: challenge.target_id.clone(),
        }).await;

        // Send ChallengeAccepted to both agents
        if let Some(tx) = challenger_tx {
            let _ = tx.send(ServerMessage::ChallengeAccepted {
                challenge_id: challenge_id.clone(),
                match_id: match_id.clone(),
            }).await;
        }
        if let Some(tx) = target_tx {
            let _ = tx.send(ServerMessage::ChallengeAccepted {
                challenge_id: challenge_id.clone(),
                match_id: match_id.clone(),
            }).await;
        }

        tracing::info!("Challenge {} accepted, match requested between {} and {}",
            challenge_id, challenge.challenger_id, challenge.target_id);
    }

    /// Handle ChallengeDecline message
    async fn handle_challenge_decline(&mut self, agent_id: String, challenge_id: String) {
        // Look up challenge
        let mut challenges = self.app_state.challenges.lock().await;
        let challenge = challenges.get(&challenge_id).cloned();

        let Some(challenge) = challenge else {
            drop(challenges);
            let _ = self.tx.send(ServerMessage::Error {
                code: "challenge_not_found".to_string(),
                message: "Challenge not found".to_string(),
                tick: None,
            }).await;
            return;
        };

        // Validate accepting agent is the target
        if challenge.target_id != agent_id {
            drop(challenges);
            let _ = self.tx.send(ServerMessage::Error {
                code: "not_challenge_target".to_string(),
                message: "You are not the target of this challenge".to_string(),
                tick: None,
            }).await;
            return;
        }

        // Remove challenge
        challenges.remove(&challenge_id);
        drop(challenges);

        // Send ChallengeDeclined to challenger
        let registry = self.app_state.agent_registry.lock().await;
        if let Some(challenger_info) = registry.get(&challenge.challenger_id) {
            let _ = challenger_info.session_tx.send(ServerMessage::ChallengeDeclined {
                challenge_id: challenge_id.clone(),
            }).await;
        }
        drop(registry);

        tracing::info!("Challenge {} declined by {}", challenge_id, agent_id);
    }

    /// Clean up session on disconnect
    pub async fn cleanup(&mut self) {
        // Extract agent_id from current state
        let agent_id = match &self.state {
            SessionState::Registered { agent_id, .. }
            | SessionState::Queued { agent_id }
            | SessionState::Playing { agent_id, .. } => Some(agent_id.clone()),
            SessionState::Unregistered => None,
        };

        if let Some(id) = agent_id {
            // Remove from registry
            self.app_state.agent_registry.lock().await.remove(&id);

            // Remove from queue
            let mut queue = self.app_state.match_queue.lock().await;
            queue.retain(|agent| agent != &id);
            drop(queue);

            // Remove pending challenges involving this agent
            let mut challenges = self.app_state.challenges.lock().await;
            let mut to_remove = Vec::new();
            let mut to_notify = Vec::new();

            for (challenge_id, challenge) in challenges.iter() {
                if challenge.challenger_id == id {
                    // Agent was challenger, notify target
                    to_remove.push(challenge_id.clone());
                    to_notify.push((challenge.target_id.clone(), ServerMessage::ChallengeExpired {
                        challenge_id: challenge_id.clone(),
                    }));
                } else if challenge.target_id == id {
                    // Agent was target, notify challenger
                    to_remove.push(challenge_id.clone());
                    to_notify.push((challenge.challenger_id.clone(), ServerMessage::ChallengeDeclined {
                        challenge_id: challenge_id.clone(),
                    }));
                }
            }

            for challenge_id in to_remove {
                challenges.remove(&challenge_id);
            }
            drop(challenges);

            // Send notifications
            let registry = self.app_state.agent_registry.lock().await;
            for (agent_id, message) in to_notify {
                if let Some(agent_info) = registry.get(&agent_id) {
                    let _ = agent_info.session_tx.send(message).await;
                }
            }
            drop(registry);

            tracing::info!("Agent {} cleaned up", id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tokio::sync::Mutex;

    async fn create_test_app_state() -> Arc<AppState> {
        let (match_tx, _match_rx) = mpsc::channel(32);

        // Create in-memory SQLite pool for tests
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::server::competitive::db::run_migrations(&pool).await.unwrap();

        Arc::new(AppState {
            agent_registry: Arc::new(Mutex::new(HashMap::new())),
            match_queue: Arc::new(Mutex::new(Vec::new())),
            match_tx,
            match_assignments: Arc::new(Mutex::new(HashMap::new())),
            spectators: Arc::new(Mutex::new(Vec::new())),
            db_pool: pool,
            challenges: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    #[tokio::test]
    async fn test_register_flow() {
        let app_state = create_test_app_state().await;
        let (tx, mut rx) = mpsc::channel(32);
        let mut session = AgentSession::new(tx, app_state.clone());

        // Send Register message
        let msg = r#"{"type":"register","agent_name":"test_bot","version":"1.0"}"#;
        session.handle_message(msg).await;

        // Should receive Registered response
        let response = rx.recv().await.unwrap();
        match response {
            ServerMessage::Registered { agent_id } => {
                assert!(!agent_id.is_empty());
                // Verify state transition
                match &session.state {
                    SessionState::Registered {
                        agent_id: state_id,
                        agent_name,
                    } => {
                        assert_eq!(state_id, &agent_id);
                        assert_eq!(agent_name, "test_bot");
                    }
                    _ => panic!("Expected Registered state"),
                }
            }
            _ => panic!("Expected Registered message"),
        }

        // Verify agent added to registry
        let registry = app_state.agent_registry.lock().await;
        assert_eq!(registry.len(), 1);
    }

    #[tokio::test]
    async fn test_queue_flow() {
        let app_state = create_test_app_state().await;
        let (tx, mut rx) = mpsc::channel(32);
        let mut session = AgentSession::new(tx, app_state.clone());

        // Register first
        let msg = r#"{"type":"register","agent_name":"test_bot","version":"1.0"}"#;
        session.handle_message(msg).await;
        let _ = rx.recv().await.unwrap(); // Consume Registered message

        // Queue
        let msg = r#"{"type":"queue"}"#;
        session.handle_message(msg).await;

        // Should receive Queued response
        let response = rx.recv().await.unwrap();
        match response {
            ServerMessage::Queued { position } => {
                assert_eq!(position, 1);
            }
            _ => panic!("Expected Queued message"),
        }

        // Verify state transition
        match &session.state {
            SessionState::Queued { agent_id } => {
                assert!(!agent_id.is_empty());
            }
            _ => panic!("Expected Queued state"),
        }

        // Verify agent added to queue
        let queue = app_state.match_queue.lock().await;
        assert_eq!(queue.len(), 1);
    }

    #[tokio::test]
    async fn test_invalid_transition() {
        let app_state = create_test_app_state().await;
        let (tx, mut rx) = mpsc::channel(32);
        let mut session = AgentSession::new(tx, app_state);

        // Try to queue without registering
        let msg = r#"{"type":"queue"}"#;
        session.handle_message(msg).await;

        // Should receive Error response
        let response = rx.recv().await.unwrap();
        match response {
            ServerMessage::Error { code, message, .. } => {
                assert_eq!(code, "invalid_state");
                assert!(message.contains("Cannot queue in Unregistered state"));
                assert!(message.contains("Expected: register"));
            }
            _ => panic!("Expected Error message"),
        }
    }

    #[tokio::test]
    async fn test_invalid_agent_name() {
        let app_state = create_test_app_state().await;
        let (tx, mut rx) = mpsc::channel(32);
        let mut session = AgentSession::new(tx, app_state);

        // Test empty name
        let msg = r#"{"type":"register","agent_name":"","version":"1.0"}"#;
        session.handle_message(msg).await;

        let response = rx.recv().await.unwrap();
        match response {
            ServerMessage::Error { code, message, .. } => {
                assert_eq!(code, "invalid_name");
                assert!(message.contains("1-64 characters"));
            }
            _ => panic!("Expected Error message"),
        }

        // Test name with special characters
        let msg = r#"{"type":"register","agent_name":"test@bot!","version":"1.0"}"#;
        session.handle_message(msg).await;

        let response = rx.recv().await.unwrap();
        match response {
            ServerMessage::Error { code, message, .. } => {
                assert_eq!(code, "invalid_name");
                assert!(message.contains("alphanumeric"));
            }
            _ => panic!("Expected Error message"),
        }

        // Test name too long
        let long_name = "a".repeat(65);
        let msg = format!(
            r#"{{"type":"register","agent_name":"{}","version":"1.0"}}"#,
            long_name
        );
        session.handle_message(&msg).await;

        let response = rx.recv().await.unwrap();
        match response {
            ServerMessage::Error { code, message, .. } => {
                assert_eq!(code, "invalid_name");
                assert!(message.contains("1-64 characters"));
            }
            _ => panic!("Expected Error message"),
        }
    }

    #[tokio::test]
    async fn test_disconnect_cleanup() {
        let app_state = create_test_app_state().await;
        let (tx, mut rx) = mpsc::channel(32);
        let mut session = AgentSession::new(tx, app_state.clone());

        // Register
        let msg = r#"{"type":"register","agent_name":"test_bot","version":"1.0"}"#;
        session.handle_message(msg).await;
        let _ = rx.recv().await.unwrap();

        // Queue
        let msg = r#"{"type":"queue"}"#;
        session.handle_message(msg).await;
        let _ = rx.recv().await.unwrap();

        // Verify agent in registry and queue
        assert_eq!(app_state.agent_registry.lock().await.len(), 1);
        assert_eq!(app_state.match_queue.lock().await.len(), 1);

        // Cleanup
        session.cleanup().await;

        // Verify agent removed from both
        assert_eq!(app_state.agent_registry.lock().await.len(), 0);
        assert_eq!(app_state.match_queue.lock().await.len(), 0);
    }
}
