use axum::{routing::get, Router};
use clap::Parser;
use moltbots_sim::server::orchestrator::run_orchestrator_loop;
use moltbots_sim::server::websocket::{ws_handler, AppState, MatchRequest};
use std::{collections::HashMap, net::SocketAddr, sync::Arc};
use tokio::sync::{mpsc, Mutex};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "moltbots-server")]
#[command(about = "MoltBots WebSocket server for agent connections")]
struct Args {
    /// Port to listen on
    #[arg(short, long, default_value_t = 3030)]
    port: u16,
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "moltbots_sim=info,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Parse CLI arguments
    let args = Args::parse();

    tracing::info!("Initializing MoltBots server...");

    // Create match request channel
    let (match_tx, match_rx) = mpsc::channel::<MatchRequest>(32);

    // Create shared application state
    let app_state = Arc::new(AppState {
        agent_registry: Arc::new(Mutex::new(HashMap::new())),
        match_queue: Arc::new(Mutex::new(Vec::new())),
        match_tx,
    });

    // Spawn orchestrator loop
    tokio::spawn(run_orchestrator_loop(match_rx, app_state.clone()));

    // Build router with WebSocket route
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .with_state(app_state);

    // Bind to address
    let addr = SocketAddr::from(([0, 0, 0, 0], args.port));
    tracing::info!("MoltBots server listening on port {}", args.port);

    // Start server
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind to address");

    axum::serve(listener, app)
        .await
        .expect("Server error");
}
