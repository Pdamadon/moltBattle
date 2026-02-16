use axum::{extract::State, Json};
use serde::Serialize;
use std::sync::Arc;
use crate::server::websocket::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardEntry {
    pub rank: u32,
    pub agent_name: String,
    pub elo: u32,
    pub wins: u32,
    pub losses: u32,
    pub win_rate: f64,
}

pub async fn get_leaderboard(State(state): State<Arc<AppState>>) -> Json<Vec<LeaderboardEntry>> {
    match crate::server::competitive::persistence::get_leaderboard(&state.db_pool).await {
        Ok(rows) => {
            let entries: Vec<LeaderboardEntry> = rows
                .into_iter()
                .enumerate()
                .map(|(idx, row)| {
                    let total_games = row.wins + row.losses;
                    let win_rate = if total_games > 0 {
                        row.wins as f64 / total_games as f64
                    } else {
                        0.0
                    };

                    LeaderboardEntry {
                        rank: (idx + 1) as u32,
                        agent_name: row.agent_name,
                        elo: row.elo as u32,
                        wins: row.wins as u32,
                        losses: row.losses as u32,
                        win_rate,
                    }
                })
                .collect();

            Json(entries)
        }
        Err(e) => {
            tracing::error!("Failed to query leaderboard: {}", e);
            Json(Vec::new())
        }
    }
}
