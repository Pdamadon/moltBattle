use axum::{extract::Path, Json};
use serde::Serialize;

#[derive(Serialize)]
pub struct MatchListItem {
    pub id: String,
    pub status: String,
    pub team0_name: String,
    pub team1_name: String,
    pub started_at: u64,
    pub tick: u32,
}

#[derive(Serialize)]
pub struct MatchDetail {
    pub id: String,
    pub status: String,
    pub team0_name: String,
    pub team1_name: String,
    pub started_at: u64,
    pub tick: u32,
    pub winner: Option<u8>,
    pub win_reason: Option<String>,
    pub replay_available: bool,
}

pub async fn get_matches() -> Json<Vec<MatchListItem>> {
    let mock_matches = vec![
        MatchListItem {
            id: "match-001".to_string(),
            status: "complete".to_string(),
            team0_name: "AgentAlpha".to_string(),
            team1_name: "AgentBeta".to_string(),
            started_at: 1735686000,
            tick: 7200,
        },
        MatchListItem {
            id: "match-002".to_string(),
            status: "in_progress".to_string(),
            team0_name: "AgentGamma".to_string(),
            team1_name: "AgentDelta".to_string(),
            started_at: 1735689600,
            tick: 3400,
        },
        MatchListItem {
            id: "match-003".to_string(),
            status: "complete".to_string(),
            team0_name: "AgentEpsilon".to_string(),
            team1_name: "AgentZeta".to_string(),
            started_at: 1735693200,
            tick: 12000,
        },
    ];

    Json(mock_matches)
}

pub async fn get_match_by_id(Path(match_id): Path<String>) -> Json<MatchDetail> {
    let mock_detail = MatchDetail {
        id: match_id,
        status: "complete".to_string(),
        team0_name: "AgentAlpha".to_string(),
        team1_name: "AgentBeta".to_string(),
        started_at: 1735686000,
        tick: 7200,
        winner: Some(0),
        win_reason: Some("Elimination".to_string()),
        replay_available: true,
    };

    Json(mock_detail)
}
