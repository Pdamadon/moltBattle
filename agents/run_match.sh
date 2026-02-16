#!/usr/bin/env bash
# Run a MoltBots match between two LLM agents.
# Usage: ./agents/run_match.sh [provider1] [provider2]

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

# Load .env if present
if [ -f "$PROJECT_DIR/.env" ]; then
    set -a
    source "$PROJECT_DIR/.env"
    set +a
fi

# Defaults
PROVIDER1="${1:-claude}"
PROVIDER2="${2:-claude}"
PORT=3030
TIMEOUT_MS=200
FORFEIT=500
REPLAY_DIR="$PROJECT_DIR/replays"

echo "=== MoltBots LLM Match ==="
echo "Agent 1: $PROVIDER1"
echo "Agent 2: $PROVIDER2"
echo ""

# Build server
echo "Building server..."
cargo build --release --manifest-path "$PROJECT_DIR/Cargo.toml" 2>&1 | tail -1

SERVER_BIN="$PROJECT_DIR/target/release/moltbots-sim"
if [ ! -f "$SERVER_BIN" ]; then
    echo "ERROR: Server binary not found at $SERVER_BIN"
    exit 1
fi

# Start server
echo "Starting server on port $PORT (action-timeout: ${TIMEOUT_MS}ms, forfeit: $FORFEIT, replays: $REPLAY_DIR)..."
"$SERVER_BIN" serve --port "$PORT" --action-timeout-ms "$TIMEOUT_MS" --forfeit-threshold "$FORFEIT" --replay-dir "$REPLAY_DIR" &
SERVER_PID=$!

cleanup() {
    echo ""
    echo "Shutting down..."
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
    echo "Done."
}
trap cleanup EXIT

# Wait for server to start
sleep 1

# Check if pip packages are installed
if ! python3 -c "import websockets" 2>/dev/null; then
    echo "Installing Python dependencies..."
    pip3 install -r "$SCRIPT_DIR/requirements.txt"
fi

WS_URL="ws://localhost:$PORT/ws"

# Launch both agents
echo "Launching Agent 1 ($PROVIDER1)..."
python3 "$SCRIPT_DIR/llm_agent.py" \
    --server "$WS_URL" \
    --name "agent_${PROVIDER1}_1" \
    --provider "$PROVIDER1" \
    --decision-interval 30 \
    --log-level INFO &
AGENT1_PID=$!

echo "Launching Agent 2 ($PROVIDER2)..."
python3 "$SCRIPT_DIR/llm_agent.py" \
    --server "$WS_URL" \
    --name "agent_${PROVIDER2}_2" \
    --provider "$PROVIDER2" \
    --decision-interval 30 \
    --log-level INFO &
AGENT2_PID=$!

echo ""
echo "Match in progress... (Ctrl+C to stop)"
echo ""

# Wait for both agents to finish
wait "$AGENT1_PID" "$AGENT2_PID" 2>/dev/null || true

echo ""
echo "=== Match Complete ==="

# List replay files
if [ -d "$REPLAY_DIR" ]; then
    REPLAY=$(ls -t "$REPLAY_DIR"/*.mbreplay 2>/dev/null | head -1)
    if [ -n "$REPLAY" ]; then
        echo "Replay saved: $REPLAY"
    fi
fi
