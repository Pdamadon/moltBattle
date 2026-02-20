use crate::cli::dummy_agent::{run_dummy_agent, MatchResult};
use crate::server::competitive;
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

    // If replay_out requested, create a temp directory for the orchestrator to write into
    let replay_temp_dir = if replay_out.is_some() {
        let dir = std::env::temp_dir().join(format!("moltbots-replay-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Some(dir)
    } else {
        None
    };

    // Create in-memory database pool for local match (no persistence needed)
    let db_pool = sqlx::SqlitePool::connect("sqlite::memory:")
        .await
        .expect("Failed to create in-memory database pool");
    competitive::db::run_migrations(&db_pool)
        .await
        .expect("Failed to run database migrations");

    // Create match request channel
    let (match_tx, match_rx) = mpsc::channel::<MatchRequest>(32);

    // Create shared application state
    let app_state = Arc::new(AppState {
        agent_registry: Arc::new(Mutex::new(HashMap::new())),
        match_queue: Arc::new(Mutex::new(Vec::new())),
        match_tx,
        match_assignments: Arc::new(Mutex::new(HashMap::new())),
        spectators: Arc::new(Mutex::new(Vec::new())),
        db_pool,
        challenges: Arc::new(Mutex::new(HashMap::new())),
    });

    // Spawn orchestrator loop with no tick delay (fast mode for local matches)
    // Use fast defaults: 10ms timeout and 3 forfeit threshold for dummy agents
    tokio::spawn(run_orchestrator_loop_with_delay(match_rx, app_state.clone(), None, replay_temp_dir.clone(), 10, 3));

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

    // Give the orchestrator a moment to finish writing the replay file
    if replay_temp_dir.is_some() {
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
    }

    // Abort server (it will run forever otherwise)
    server_handle.abort();

    // If replay_out requested, find the .mbreplay file and move it to the target path
    if let (Some(temp_dir), Some(out_path)) = (replay_temp_dir, replay_out) {
        // Find the .mbreplay file in the temp directory
        let mut found = None;
        if let Ok(entries) = std::fs::read_dir(&temp_dir) {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|e| e.to_str()) == Some("mbreplay") {
                    found = Some(entry.path());
                    break;
                }
            }
        }

        if let Some(replay_path) = found {
            // Create parent directory if needed
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&replay_path, &out_path)?;
            tracing::info!("Replay saved to {}", out_path.display());
            println!("Replay saved to: {}", out_path.display());
        } else {
            tracing::warn!("No replay file found in temp directory");
        }

        // Clean up temp directory
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    Ok(match_result)
}

/// Print match summary to stdout
fn print_match_summary(result: &MatchResult) {
    let winner_str = match result.winner {
        Some(0) => "Team 0 (agent_alpha)".to_string(),
        Some(1) => "Team 1 (agent_beta)".to_string(),
        _ => "Draw".to_string(),
    };

    println!();
    println!("=== MoltBots Match Complete ===");
    println!("Winner: {}", winner_str);
    println!(
        "Buildings: Team 0: {} | Team 1: {}",
        result.building_counts[0], result.building_counts[1]
    );
    println!(
        "Units: Team 0: {} | Team 1: {}",
        result.unit_counts[0], result.unit_counts[1]
    );
    println!("Duration: {} ticks ({:.1}s)", result.duration_ticks, result.duration_ticks as f64 / 10.0);
    println!("===============================");
    println!();
}
