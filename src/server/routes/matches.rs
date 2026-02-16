use axum::{extract::{Path, State}, Json};
use serde::Serialize;
use std::sync::Arc;
use crate::server::websocket::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchListItem {
    pub id: String,
    pub status: String,
    pub team0_name: String,
    pub team1_name: String,
    pub started_at: u64,
    pub tick: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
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

pub async fn get_matches(State(state): State<Arc<AppState>>) -> Json<Vec<MatchListItem>> {
    let mut matches = Vec::new();

    // Get completed matches from database
    match crate::server::competitive::persistence::get_match_list(&state.db_pool).await {
        Ok(db_matches) => {
            for db_match in db_matches {
                // Parse completed_at timestamp (RFC3339) to unix timestamp
                let started_at = chrono::DateTime::parse_from_rfc3339(&db_match.completed_at)
                    .map(|dt| dt.timestamp() as u64)
                    .unwrap_or(0);

                matches.push(MatchListItem {
                    id: db_match.match_id,
                    status: "complete".to_string(),
                    team0_name: db_match.team0_name,
                    team1_name: db_match.team1_name,
                    started_at,
                    tick: 12000, // Completed matches have final tick (placeholder)
                });
            }
        }
        Err(e) => {
            tracing::error!("Failed to query match list: {}", e);
        }
    }

    // Add live matches from in-memory state
    let assignments = state.match_assignments.lock().await;
    let mut live_matches: std::collections::HashMap<String, Vec<(String, u8)>> = std::collections::HashMap::new();

    // Group assignments by match_id
    for (agent_id, assignment) in assignments.iter() {
        live_matches
            .entry(assignment.match_id.clone())
            .or_insert_with(Vec::new)
            .push((agent_id.clone(), assignment.team));
    }

    // Convert to MatchListItem for each live match
    for (match_id, agents) in live_matches {
        if agents.len() == 2 {
            let team0 = agents.iter().find(|(_, t)| *t == 0);
            let team1 = agents.iter().find(|(_, t)| *t == 1);

            if let (Some((agent0, _)), Some((agent1, _))) = (team0, team1) {
                matches.push(MatchListItem {
                    id: match_id,
                    status: "live".to_string(),
                    team0_name: agent0.clone(),
                    team1_name: agent1.clone(),
                    started_at: chrono::Utc::now().timestamp() as u64,
                    tick: 0, // Unknown for live matches
                });
            }
        }
    }

    Json(matches)
}

pub async fn get_match_by_id(
    Path(match_id): Path<String>,
    State(state): State<Arc<AppState>>,
) -> Json<MatchDetail> {
    // Try to get from database first
    match crate::server::competitive::persistence::get_match_detail(&state.db_pool, &match_id).await {
        Ok(Some(detail)) => {
            // Parse completed_at timestamp
            let started_at = detail.started_at
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.timestamp() as u64)
                .or_else(|| {
                    chrono::DateTime::parse_from_rfc3339(&detail.completed_at)
                        .ok()
                        .map(|dt| dt.timestamp() as u64)
                })
                .unwrap_or(0);

            Json(MatchDetail {
                id: detail.match_id,
                status: "complete".to_string(),
                team0_name: detail.team0_name,
                team1_name: detail.team1_name,
                started_at,
                tick: 12000, // Completed matches have final tick
                winner: Some(detail.winner_team),
                win_reason: Some(detail.win_reason),
                replay_available: detail.replay_path.is_some(),
            })
        }
        Ok(None) => {
            // Not in database, return empty detail
            Json(MatchDetail {
                id: match_id,
                status: "unknown".to_string(),
                team0_name: "Unknown".to_string(),
                team1_name: "Unknown".to_string(),
                started_at: 0,
                tick: 0,
                winner: None,
                win_reason: None,
                replay_available: false,
            })
        }
        Err(e) => {
            tracing::error!("Failed to query match detail: {}", e);
            Json(MatchDetail {
                id: match_id,
                status: "error".to_string(),
                team0_name: "Error".to_string(),
                team1_name: "Error".to_string(),
                started_at: 0,
                tick: 0,
                winner: None,
                win_reason: None,
                replay_available: false,
            })
        }
    }
}
