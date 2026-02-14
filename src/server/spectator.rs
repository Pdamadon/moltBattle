use crate::server::protocol::ServerMessage;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::mpsc;

use super::websocket::AppState;

/// Spectator request message (sent by client on connection)
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SpectatorRequest {
    #[serde(rename = "type")]
    msg_type: String,
    match_id: String,
    perspective: String, // "full", "team_0", or "team_1"
}

/// Information about a connected spectator
#[derive(Debug, Clone)]
pub struct SpectatorInfo {
    pub spectator_id: String,
    pub match_id: String,
    pub perspective: String,
    pub tx: mpsc::Sender<ServerMessage>,
}

/// WebSocket upgrade handler for spectators
pub async fn spectator_ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> Response {
    tracing::info!("Spectator WebSocket connection request received");
    ws.on_upgrade(|socket| handle_spectator_socket(socket, state))
}

/// Handle spectator WebSocket connection
async fn handle_spectator_socket(socket: WebSocket, app_state: Arc<AppState>) {
    tracing::info!("Spectator WebSocket connection established");

    // Split socket into sender and receiver
    let (sender, mut receiver) = socket.split();

    // Create channel for server->spectator messages
    let (tx, rx) = mpsc::channel::<ServerMessage>(128);

    // Wait for first message to get match_id and perspective
    let spectator_request = match receiver.next().await {
        Some(Ok(Message::Text(text))) => {
            match serde_json::from_str::<SpectatorRequest>(&text) {
                Ok(req) => req,
                Err(e) => {
                    tracing::error!("Failed to parse spectator request: {}", e);
                    return;
                }
            }
        }
        Some(Ok(Message::Close(_))) => {
            tracing::info!("Spectator closed connection immediately");
            return;
        }
        _ => {
            tracing::error!("Expected spectator request message");
            return;
        }
    };

    tracing::info!(
        "Spectator requested match {} with perspective {}",
        spectator_request.match_id,
        spectator_request.perspective
    );

    // Generate unique spectator ID
    let spectator_id = uuid::Uuid::new_v4().to_string();

    // Register spectator in app state
    {
        let mut spectators = app_state.spectators.lock().await;
        spectators.push(SpectatorInfo {
            spectator_id: spectator_id.clone(),
            match_id: spectator_request.match_id.clone(),
            perspective: spectator_request.perspective.clone(),
            tx: tx.clone(),
        });
    }

    // Spawn send task
    let send_handle = tokio::spawn(send_spectator_task(sender, rx));

    // Spawn receive task (just to detect disconnection)
    let recv_handle = tokio::spawn(async move {
        while let Some(msg_result) = receiver.next().await {
            match msg_result {
                Ok(Message::Close(_)) => {
                    tracing::info!("Spectator sent Close frame");
                    break;
                }
                Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => {
                    // Handled automatically
                    continue;
                }
                Err(e) => {
                    tracing::error!("Spectator WebSocket error: {}", e);
                    break;
                }
                _ => {
                    // Ignore other messages from spectator
                }
            }
        }
    });

    // Wait for either task to complete
    tokio::select! {
        _ = send_handle => {
            tracing::info!("Spectator send task completed");
        }
        _ = recv_handle => {
            tracing::info!("Spectator receive task completed");
        }
    }

    // Remove spectator from registry on disconnect
    {
        let mut spectators = app_state.spectators.lock().await;
        spectators.retain(|s| s.spectator_id != spectator_id);
    }

    tracing::info!("Spectator WebSocket connection closed");
}

/// Task that forwards ServerMessages from channel to spectator WebSocket
async fn send_spectator_task(
    mut sender: futures_util::stream::SplitSink<WebSocket, Message>,
    mut rx: mpsc::Receiver<ServerMessage>,
) {
    while let Some(msg) = rx.recv().await {
        let json = match serde_json::to_string(&msg) {
            Ok(j) => j,
            Err(e) => {
                tracing::error!("Failed to serialize ServerMessage for spectator: {}", e);
                continue;
            }
        };

        if sender.send(Message::Text(json.into())).await.is_err() {
            tracing::debug!("Failed to send message to spectator, connection likely closed");
            break;
        }
    }

    tracing::debug!("Spectator send task exiting");
}
