use axum::{extract::{Path, State}, Json};
use serde::Serialize;
use std::sync::Arc;
use crate::server::websocket::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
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
#[serde(rename_all = "camelCase")]
pub struct AgentMatchRecord {
    pub match_id: String,
    pub opponent: String,
    pub result: String,
    pub elo_change: i32,
    pub date: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EloHistoryPoint {
    pub date: String,
    pub elo: u32,
}

pub async fn get_agent_profile(
    Path(agent_id): Path<String>,
    State(state): State<Arc<AppState>>,
) -> Json<AgentProfile> {
    match crate::server::competitive::persistence::get_agent_profile(&state.db_pool, &agent_id).await {
        Ok(Some(profile)) => {
            let total_games = profile.wins + profile.losses;
            let win_rate = if total_games > 0 {
                profile.wins as f64 / total_games as f64
            } else {
                0.0
            };

            // Convert match history
            let match_history: Vec<AgentMatchRecord> = profile
                .match_history
                .iter()
                .map(|m| {
                    // Parse date from RFC3339 to YYYY-MM-DD
                    let date = chrono::DateTime::parse_from_rfc3339(&m.completed_at)
                        .ok()
                        .map(|dt| dt.format("%Y-%m-%d").to_string())
                        .unwrap_or_else(|| m.completed_at.clone());

                    AgentMatchRecord {
                        match_id: m.match_id.clone(),
                        opponent: m.opponent_name.clone(),
                        result: if m.is_winner { "win".to_string() } else { "loss".to_string() },
                        elo_change: m.elo_change,
                        date,
                    }
                })
                .collect();

            // Build ELO history from match records
            let mut elo_history: Vec<EloHistoryPoint> = Vec::new();
            let mut current_elo = profile.elo;

            // Walk backwards through match history to reconstruct ELO at each point
            for match_record in profile.match_history.iter().rev() {
                current_elo -= match_record.elo_change;
            }

            // Now walk forward, building history points
            for match_record in &profile.match_history {
                let date = chrono::DateTime::parse_from_rfc3339(&match_record.completed_at)
                    .ok()
                    .map(|dt| dt.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| match_record.completed_at.clone());

                current_elo += match_record.elo_change;

                elo_history.push(EloHistoryPoint {
                    date,
                    elo: current_elo as u32,
                });
            }

            Json(AgentProfile {
                agent_id: profile.agent_id,
                agent_name: profile.agent_name,
                elo: profile.elo as u32,
                wins: profile.wins as u32,
                losses: profile.losses as u32,
                win_rate,
                match_history,
                elo_history,
            })
        }
        Ok(None) => {
            // Agent not found, return empty profile
            Json(AgentProfile {
                agent_id: agent_id.clone(),
                agent_name: format!("Unknown-{}", agent_id),
                elo: 1500,
                wins: 0,
                losses: 0,
                win_rate: 0.0,
                match_history: Vec::new(),
                elo_history: Vec::new(),
            })
        }
        Err(e) => {
            tracing::error!("Failed to query agent profile: {}", e);
            Json(AgentProfile {
                agent_id: agent_id.clone(),
                agent_name: format!("Error-{}", agent_id),
                elo: 1500,
                wins: 0,
                losses: 0,
                win_rate: 0.0,
                match_history: Vec::new(),
                elo_history: Vec::new(),
            })
        }
    }
}
