use moltbots_sim::cli::runner::run_local_match;
use moltbots_sim::server::competitive;
use moltbots_sim::server::orchestrator::run_orchestrator_loop_with_delay;
use moltbots_sim::server::protocol::{ClientMessage, ServerMessage};
use moltbots_sim::server::websocket::{ws_handler, AppState, MatchRequest};
use axum::{routing::get, Router};
use futures_util::{SinkExt, StreamExt};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// Helper to start a test server on a specific port
async fn start_test_server(port: u16) -> tokio::task::JoinHandle<()> {
    // Create in-memory database pool for test server
    let db_pool = sqlx::SqlitePool::connect("sqlite::memory:")
        .await
        .expect("Failed to create in-memory database pool");
    competitive::db::run_migrations(&db_pool)
        .await
        .expect("Failed to run database migrations");

    let (match_tx, match_rx) = mpsc::channel::<MatchRequest>(32);

    let app_state = Arc::new(AppState {
        agent_registry: Arc::new(Mutex::new(HashMap::new())),
        match_queue: Arc::new(Mutex::new(Vec::new())),
        match_tx,
        match_assignments: Arc::new(Mutex::new(HashMap::new())),
        spectators: Arc::new(Mutex::new(Vec::new())),
        db_pool,
    });

    // Spawn orchestrator with no tick delay (fast mode for tests)
    tokio::spawn(run_orchestrator_loop_with_delay(match_rx, app_state.clone(), None, None, 10, 3));

    // Build router
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .with_state(app_state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    tokio::spawn(async move {
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .expect("Failed to bind test server");

        axum::serve(listener, app)
            .await
            .expect("Server error");
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn test_agent_connect_and_register() {
    let port = 4000;
    let server_handle = start_test_server(port).await;

    // Wait for server to be ready
    tokio::time::sleep(Duration::from_millis(200)).await;

    // Connect via WebSocket
    let url = format!("ws://127.0.0.1:{}/ws", port);
    let (ws_stream, _) = connect_async(&url).await.expect("Failed to connect");
    let (mut sender, mut receiver) = ws_stream.split();

    // Send Register message
    let register_msg = ClientMessage::Register {
        agent_name: "test_bot".to_string(),
        version: "1.0".to_string(),
    };
    let json = serde_json::to_string(&register_msg).unwrap();
    sender.send(Message::Text(json.into())).await.unwrap();

    // Receive Registered response
    let msg = tokio::time::timeout(Duration::from_secs(5), receiver.next())
        .await
        .expect("Timeout waiting for response")
        .expect("Connection closed")
        .expect("WebSocket error");

    if let Message::Text(text) = msg {
        let server_msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match server_msg {
            ServerMessage::Registered { agent_id } => {
                assert!(!agent_id.is_empty());
                // UUID format check
                assert!(agent_id.contains('-'));
            }
            _ => panic!("Expected Registered message, got {:?}", server_msg),
        }
    } else {
        panic!("Expected text message");
    }

    // Clean up
    server_handle.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_full_match_with_dummy_agents() {
    // Use run_local_match to execute a full match
    let port = 4005;

    let result = tokio::time::timeout(
        Duration::from_secs(60),
        run_local_match(port, None)
    )
    .await
    .expect("Match timed out")
    .expect("Match failed");

    // Verify match completed with a winner
    assert!(result.winner < 2, "Winner should be team 0 or 1");

    // Verify VP values are reasonable
    assert!(result.final_vp[0] < 1000, "VP should be reasonable");
    assert!(result.final_vp[1] < 1000, "VP should be reasonable");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_two_agents_queue_and_match() {
    let port = 4001;
    let server_handle = start_test_server(port).await;

    tokio::time::sleep(Duration::from_millis(200)).await;

    let url = format!("ws://127.0.0.1:{}/ws", port);

    // Connect agent 1
    let (ws1, _) = connect_async(&url).await.expect("Failed to connect agent 1");
    let (mut sender1, mut receiver1) = ws1.split();

    // Connect agent 2
    let (ws2, _) = connect_async(&url).await.expect("Failed to connect agent 2");
    let (mut sender2, mut receiver2) = ws2.split();

    // Register both agents
    for (sender, name) in [(&mut sender1, "agent1"), (&mut sender2, "agent2")] {
        let msg = ClientMessage::Register {
            agent_name: name.to_string(),
            version: "1.0".to_string(),
        };
        let json = serde_json::to_string(&msg).unwrap();
        sender.send(Message::Text(json.into())).await.unwrap();
    }

    // Receive Registered messages
    for receiver in [&mut receiver1, &mut receiver2] {
        let msg = tokio::time::timeout(Duration::from_secs(5), receiver.next())
            .await
            .expect("Timeout")
            .expect("Connection closed")
            .expect("WebSocket error");

        if let Message::Text(text) = msg {
            let server_msg: ServerMessage = serde_json::from_str(&text).unwrap();
            assert!(matches!(server_msg, ServerMessage::Registered { .. }));
        }
    }

    // Queue both agents
    for sender in [&mut sender1, &mut sender2] {
        let msg = ClientMessage::Queue {};
        let json = serde_json::to_string(&msg).unwrap();
        sender.send(Message::Text(json.into())).await.unwrap();
    }

    // Both should receive Queued
    for receiver in [&mut receiver1, &mut receiver2] {
        let msg = tokio::time::timeout(Duration::from_secs(5), receiver.next())
            .await
            .expect("Timeout")
            .expect("Connection closed")
            .expect("WebSocket error");

        if let Message::Text(text) = msg {
            let server_msg: ServerMessage = serde_json::from_str(&text).unwrap();
            assert!(matches!(server_msg, ServerMessage::Queued { .. }));
        }
    }

    // Both should receive MatchStart
    let mut teams = Vec::new();
    for receiver in [&mut receiver1, &mut receiver2] {
        let msg = tokio::time::timeout(Duration::from_secs(5), receiver.next())
            .await
            .expect("Timeout")
            .expect("Connection closed")
            .expect("WebSocket error");

        if let Message::Text(text) = msg {
            let server_msg: ServerMessage = serde_json::from_str(&text).unwrap();
            match server_msg {
                ServerMessage::MatchStart { team, units, .. } => {
                    teams.push(team);
                    assert_eq!(units.len(), 11, "Should have 11 units (5 combat + 6 workers)");
                }
                _ => panic!("Expected MatchStart, got {:?}", server_msg),
            }
        }
    }

    // Verify different teams assigned
    assert_eq!(teams.len(), 2);
    assert!(teams.contains(&0) && teams.contains(&1), "Should have team 0 and team 1");

    // Clean up
    server_handle.abort();
}
