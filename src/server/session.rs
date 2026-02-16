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

            // TODO: If Playing, notify orchestrator of disconnect (Plan 03)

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
