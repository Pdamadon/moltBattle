use crate::cli::dummy_agent::{run_dummy_agent, MatchResult};
use crate::server::orchestrator::run_orchestrator_loop_with_delay;
use crate::server::websocket::{ws_handler, AppState, MatchRequest};
use axum::{routing::get, Router};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

/// Run a local match between two dummy agents
pub async fn run_local_match(
    port: u16,
    replay_out: Option<PathBuf>,
) -> Result<MatchResult, Box<dyn std::error::Error + Send + Sync>> {
    tracing::info!("Starting local match on port {}", port);

    // Note: replay_out is accepted but not yet implemented for local matches
    // Local matches use the orchestrator loop which auto-names replay files by match_id
    // TODO: Add direct MatchOrchestrator creation for local matches to support custom replay path
    if replay_out.is_some() {
        tracing::warn!("--replay-out flag is not yet supported for local matches (coming in future plan)");
    }

    // Create match request channel
    let (match_tx, match_rx) = mpsc::channel::<MatchRequest>(32);

    // Create shared application state
    let app_state = Arc::new(AppState {
        agent_registry: Arc::new(Mutex::new(HashMap::new())),
        match_queue: Arc::new(Mutex::new(Vec::new())),
        match_tx,
        match_assignments: Arc::new(Mutex::new(HashMap::new())),
        spectators: Arc::new(Mutex::new(Vec::new())),
    });

    // Spawn orchestrator loop with no tick delay (fast mode for local matches)
    tokio::spawn(run_orchestrator_loop_with_delay(match_rx, app_state.clone(), None, None));

    // Build router with WebSocket route
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .with_state(app_state);

    // Bind to localhost
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    // Start server in background task
    let server_handle = tokio::spawn(async move {
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .expect("Failed to bind to address");

        axum::serve(listener, app)
            .await
            .expect("Server error");
    });

    // Wait for server to be ready
    tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;

    // Spawn two dummy agents
    let server_url = format!("ws://127.0.0.1:{}/ws", port);
    let url1 = server_url.clone();
    let url2 = server_url.clone();

    let agent1 = tokio::spawn(async move {
        run_dummy_agent(&url1, "agent_alpha").await
    });

    let agent2 = tokio::spawn(async move {
        run_dummy_agent(&url2, "agent_beta").await
    });

    // Wait for both agents to complete
    let (result1, result2) = tokio::join!(agent1, agent2);

    // Get match result (both agents should report the same result)
    let match_result = result1??;

    // Verify result2 is OK too
    let _ = result2??;

    // Print match summary
    print_match_summary(&match_result);

    // Abort server (it will run forever otherwise)
    server_handle.abort();

    Ok(match_result)
}

/// Print match summary to stdout
fn print_match_summary(result: &MatchResult) {
    let winning_agent = if result.winner == 0 {
        "agent_alpha"
    } else {
        "agent_beta"
    };

    println!();
    println!("=== MoltBots Match Complete ===");
    println!("Winner: Team {} ({})", result.winner, winning_agent);
    println!(
        "Final VP: Team 0: {} | Team 1: {}",
        result.final_vp[0], result.final_vp[1]
    );
    println!("Duration: {} ticks ({:.1}s)", result.duration_ticks, result.duration_ticks as f64 / 10.0);
    println!("===============================");
    println!();
}
