use crate::server::protocol::{ServerMessage, UnitAction};
use crate::server::session::AgentSession;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::{mpsc, Mutex};

/// Match request sent to orchestrator
#[derive(Debug)]
pub struct MatchRequest {
    pub agent_a: String,
    pub agent_b: String,
}

/// Pending challenge information
#[derive(Debug, Clone)]
pub struct PendingChallenge {
    pub challenger_id: String,
    pub challenger_name: String,
    pub target_id: String,
    pub target_name: String,
    pub created_at: std::time::Instant,
}

/// Information about a connected agent
#[derive(Debug, Clone)]
pub struct AgentInfo {
    pub agent_id: String,
    pub agent_name: String,
    pub version: String,
    pub session_tx: mpsc::Sender<ServerMessage>,
}

/// Information about an agent's match assignment
#[derive(Debug, Clone)]
pub struct MatchAssignment {
    pub match_id: String,
    pub team: u8,
    pub command_tx: mpsc::Sender<(u8, Vec<UnitAction>)>,
    pub surrender_tx: mpsc::Sender<u8>,
}

/// Shared server state
#[derive(Clone)]
pub struct AppState {
    /// Tracks connected agents by agent_id (UUID)
    pub agent_registry: Arc<Mutex<HashMap<String, AgentInfo>>>,
    /// Agent IDs waiting for match
    pub match_queue: Arc<Mutex<Vec<String>>>,
    /// Channel to orchestrator for match creation (will be wired in Plan 03)
    pub match_tx: mpsc::Sender<MatchRequest>,
    /// Tracks match assignments by agent_id (for command routing)
    pub match_assignments: Arc<Mutex<HashMap<String, MatchAssignment>>>,
    /// Tracks connected spectators
    pub spectators: Arc<Mutex<Vec<crate::server::spectator::SpectatorInfo>>>,
    /// SQLite database pool for competitive infrastructure
    pub db_pool: sqlx::SqlitePool,
    /// Pending challenges by challenge_id
    pub challenges: Arc<Mutex<HashMap<String, PendingChallenge>>>,
}

/// WebSocket upgrade handler
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> Response {
    tracing::info!("WebSocket connection request received");
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

/// Handle WebSocket connection with split socket pattern
pub async fn handle_socket(socket: WebSocket, app_state: Arc<AppState>) {
    let remote_addr = "unknown"; // axum WebSocket doesn't expose remote addr easily
    tracing::info!("WebSocket connection established from {}", remote_addr);

    // Split socket into sender and receiver for concurrent operations
    let (sender, receiver) = socket.split();

    // Create channel for server->agent messages
    let (tx, rx) = mpsc::channel::<ServerMessage>(32);

    // Spawn send task
    let send_handle = tokio::spawn(send_task(sender, rx));

    // Spawn receive task
    let recv_handle = tokio::spawn(receive_task(receiver, tx.clone(), app_state));

    // Wait for either task to complete, then abort the other
    tokio::select! {
        _ = send_handle => {
            tracing::info!("Send task completed, aborting receive task");
        }
        _ = recv_handle => {
            tracing::info!("Receive task completed, aborting send task");
        }
    }

    tracing::info!("WebSocket connection closed");
}

/// Task that forwards ServerMessages from channel to WebSocket
async fn send_task(
    mut sender: futures_util::stream::SplitSink<WebSocket, Message>,
    mut rx: mpsc::Receiver<ServerMessage>,
) {
    while let Some(msg) = rx.recv().await {
        let json = match serde_json::to_string(&msg) {
            Ok(j) => j,
            Err(e) => {
                tracing::error!("Failed to serialize ServerMessage: {}", e);
                continue;
            }
        };

        if sender.send(Message::Text(json.into())).await.is_err() {
            tracing::debug!("Failed to send message to WebSocket, connection likely closed");
            break;
        }
    }

    tracing::debug!("Send task exiting");
}

/// Task that receives WebSocket messages and processes through AgentSession
async fn receive_task(
    mut receiver: futures_util::stream::SplitStream<WebSocket>,
    tx: mpsc::Sender<ServerMessage>,
    app_state: Arc<AppState>,
) {
    // Create session for this connection
    let mut session = AgentSession::new(tx, app_state.clone());

    while let Some(msg_result) = receiver.next().await {
        match msg_result {
            Ok(Message::Text(text)) => {
                tracing::debug!("Received message: {}", text);
                session.handle_message(&text).await;
            }
            Ok(Message::Close(_)) => {
                tracing::info!("Client sent Close frame");
                break;
            }
            Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => {
                // Axum handles ping/pong automatically
                continue;
            }
            Ok(Message::Binary(_)) => {
                tracing::warn!("Received binary message, ignoring (only text supported)");
                continue;
            }
            Err(e) => {
                tracing::error!("WebSocket error: {}", e);
                break;
            }
        }
    }

    // Clean up session on disconnect
    session.cleanup().await;
    tracing::debug!("Receive task exiting");
}
