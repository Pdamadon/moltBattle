use axum::{routing::get, Router};
use clap::{Parser, Subcommand};
use moltbots_sim::cli::runner::run_local_match;
use moltbots_sim::server::orchestrator::run_orchestrator_loop;
use moltbots_sim::server::spectator::spectator_ws_handler;
use moltbots_sim::server::websocket::{ws_handler, AppState, MatchRequest};
use std::{collections::HashMap, net::SocketAddr, sync::Arc};
use tokio::sync::{mpsc, Mutex};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "moltbots")]
#[command(about = "MoltBots - Agent-based strategy game")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Start the MoltBots server
    Serve {
        #[arg(long, default_value_t = 3030)]
        port: u16,
    },
    /// Run a local match between two dummy agents
    Match {
        #[arg(long, default_value_t = 3031)]
        port: u16,
        /// Optional path to save replay file
        #[arg(long)]
        replay_out: Option<std::path::PathBuf>,
    },
    /// Export replay file to JSON format
    ReplayExport {
        /// Path to .mbreplay file
        path: std::path::PathBuf,
    },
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
    let cli = Cli::parse();

    match cli.command {
        Commands::Serve { port } => {
            run_server(port).await;
        }
        Commands::Match { port, replay_out } => {
            run_match(port, replay_out).await;
        }
        Commands::ReplayExport { path } => {
            export_replay(path).await;
        }
    }
}

async fn run_server(port: u16) {
    tracing::info!("Initializing MoltBots server...");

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

    // Spawn orchestrator loop
    tokio::spawn(run_orchestrator_loop(match_rx, app_state.clone()));

    // Build router with WebSocket routes
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .route("/spectate", get(spectator_ws_handler))
        .with_state(app_state);

    // Bind to address
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("MoltBots server listening on port {}", port);

    // Start server
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind to address");

    axum::serve(listener, app)
        .await
        .expect("Server error");
}

async fn run_match(port: u16, replay_out: Option<std::path::PathBuf>) {
    match run_local_match(port, replay_out).await {
        Ok(_result) => {
            // Result already printed by run_local_match
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("Match failed: {}", e);
            std::process::exit(1);
        }
    }
}

async fn export_replay(path: std::path::PathBuf) {
    use moltbots_sim::cli::export::export_replay_to_json;

    match export_replay_to_json(&path) {
        Ok(_) => {
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("Failed to export replay: {}", e);
            std::process::exit(1);
        }
    }
}
