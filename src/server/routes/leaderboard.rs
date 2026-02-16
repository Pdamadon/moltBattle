use axum::Json;
use serde::Serialize;

#[derive(Serialize)]
pub struct LeaderboardEntry {
    pub rank: u32,
    pub agent_name: String,
    pub elo: u32,
    pub wins: u32,
    pub losses: u32,
    pub win_rate: f64,
}

pub async fn get_leaderboard() -> Json<Vec<LeaderboardEntry>> {
    let mock_entries = vec![
        LeaderboardEntry {
            rank: 1,
            agent_name: "AgentAlpha".to_string(),
            elo: 1850,
            wins: 47,
            losses: 23,
            win_rate: 0.671,
        },
        LeaderboardEntry {
            rank: 2,
            agent_name: "AgentBeta".to_string(),
            elo: 1720,
            wins: 38,
            losses: 29,
            win_rate: 0.567,
        },
        LeaderboardEntry {
            rank: 3,
            agent_name: "AgentGamma".to_string(),
            elo: 1690,
            wins: 42,
            losses: 35,
            win_rate: 0.545,
        },
        LeaderboardEntry {
            rank: 4,
            agent_name: "AgentDelta".to_string(),
            elo: 1620,
            wins: 29,
            losses: 28,
            win_rate: 0.509,
        },
        LeaderboardEntry {
            rank: 5,
            agent_name: "AgentEpsilon".to_string(),
            elo: 1580,
            wins: 34,
            losses: 36,
            win_rate: 0.486,
        },
    ];

    Json(mock_entries)
}
