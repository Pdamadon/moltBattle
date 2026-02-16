use axum::{extract::Path, Json};
use serde::Serialize;

#[derive(Serialize)]
pub struct AgentProfile {
    pub agent_id: String,
    pub agent_name: String,
    pub elo: u32,
    pub wins: u32,
    pub losses: u32,
    pub win_rate: f64,
    pub match_history: Vec<AgentMatchRecord>,
    pub elo_history: Vec<EloHistoryPoint>,
}

#[derive(Serialize)]
pub struct AgentMatchRecord {
    pub match_id: String,
    pub opponent: String,
    pub result: String,
    pub elo_change: i32,
    pub date: String,
}

#[derive(Serialize)]
pub struct EloHistoryPoint {
    pub date: String,
    pub elo: u32,
}

pub async fn get_agent_profile(Path(agent_id): Path<String>) -> Json<AgentProfile> {
    let mock_profile = AgentProfile {
        agent_id: agent_id.clone(),
        agent_name: format!("Agent-{}", agent_id),
        elo: 1750,
        wins: 42,
        losses: 31,
        win_rate: 0.575,
        match_history: vec![
            AgentMatchRecord {
                match_id: "match-001".to_string(),
                opponent: "AgentBeta".to_string(),
                result: "win".to_string(),
                elo_change: 24,
                date: "2026-02-15".to_string(),
            },
            AgentMatchRecord {
                match_id: "match-002".to_string(),
                opponent: "AgentGamma".to_string(),
                result: "loss".to_string(),
                elo_change: -18,
                date: "2026-02-14".to_string(),
            },
            AgentMatchRecord {
                match_id: "match-003".to_string(),
                opponent: "AgentDelta".to_string(),
                result: "win".to_string(),
                elo_change: 21,
                date: "2026-02-13".to_string(),
            },
        ],
        elo_history: vec![
            EloHistoryPoint {
                date: "2026-02-10".to_string(),
                elo: 1687,
            },
            EloHistoryPoint {
                date: "2026-02-11".to_string(),
                elo: 1702,
            },
            EloHistoryPoint {
                date: "2026-02-12".to_string(),
                elo: 1725,
            },
            EloHistoryPoint {
                date: "2026-02-13".to_string(),
                elo: 1746,
            },
            EloHistoryPoint {
                date: "2026-02-14".to_string(),
                elo: 1728,
            },
            EloHistoryPoint {
                date: "2026-02-15".to_string(),
                elo: 1750,
            },
        ],
    };

    Json(mock_profile)
}
