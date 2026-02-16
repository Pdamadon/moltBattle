-- SQLite configuration for optimal concurrency
PRAGMA journal_mode=WAL;
PRAGMA busy_timeout=5000;

-- Agents table: tracks registered agents and their ELO ratings
CREATE TABLE IF NOT EXISTS agents (
    agent_id TEXT PRIMARY KEY,
    agent_name TEXT NOT NULL UNIQUE,
    elo INTEGER NOT NULL DEFAULT 1500,
    wins INTEGER NOT NULL DEFAULT 0,
    losses INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Matches table: historical match results with ELO changes
CREATE TABLE IF NOT EXISTS matches (
    match_id TEXT PRIMARY KEY,
    agent_a_id TEXT NOT NULL,
    agent_b_id TEXT NOT NULL,
    winner_team INTEGER NOT NULL,
    win_reason TEXT NOT NULL,
    agent_a_elo_before INTEGER,
    agent_b_elo_before INTEGER,
    agent_a_elo_change INTEGER,
    agent_b_elo_change INTEGER,
    started_at TEXT,
    completed_at TEXT,
    replay_path TEXT,
    FOREIGN KEY (agent_a_id) REFERENCES agents(agent_id),
    FOREIGN KEY (agent_b_id) REFERENCES agents(agent_id)
);

-- Indexes for efficient queries
CREATE INDEX IF NOT EXISTS idx_agents_elo ON agents(elo DESC);
CREATE INDEX IF NOT EXISTS idx_agents_name ON agents(agent_name);
CREATE INDEX IF NOT EXISTS idx_matches_agent_a ON matches(agent_a_id, completed_at DESC);
CREATE INDEX IF NOT EXISTS idx_matches_agent_b ON matches(agent_b_id, completed_at DESC);
CREATE INDEX IF NOT EXISTS idx_matches_completed ON matches(completed_at DESC);
