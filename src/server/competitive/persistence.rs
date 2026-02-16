use sqlx::{SqlitePool, Row};

/// Match result to persist
pub struct MatchResult {
    pub match_id: String,
    pub agent_a_id: String,
    pub agent_b_id: String,
    pub winner_team: u8,
    pub win_reason: String,
    pub replay_path: Option<String>,
}

/// Leaderboard row from database query
pub struct LeaderboardRow {
    pub agent_name: String,
    pub elo: i32,
    pub wins: i32,
    pub losses: i32,
}

/// Match list row from database query
pub struct MatchListRow {
    pub match_id: String,
    pub team0_name: String,
    pub team1_name: String,
    pub winner_team: u8,
    pub win_reason: String,
    pub completed_at: String,
}

/// Match detail row from database query
pub struct MatchDetailRow {
    pub match_id: String,
    pub team0_name: String,
    pub team1_name: String,
    pub winner_team: u8,
    pub win_reason: String,
    pub started_at: Option<String>,
    pub completed_at: String,
    pub team0_elo_before: Option<i32>,
    pub team1_elo_before: Option<i32>,
    pub team0_elo_change: Option<i32>,
    pub team1_elo_change: Option<i32>,
    pub replay_path: Option<String>,
}

/// Agent profile row from database query
pub struct AgentProfileRow {
    pub agent_id: String,
    pub agent_name: String,
    pub elo: i32,
    pub wins: i32,
    pub losses: i32,
    pub match_history: Vec<AgentMatchRow>,
}

/// Agent match history row
pub struct AgentMatchRow {
    pub match_id: String,
    pub opponent_name: String,
    pub is_winner: bool,
    pub elo_before: i32,
    pub elo_change: i32,
    pub completed_at: String,
}

/// Persist match result to database with ELO updates in a transaction
pub async fn persist_match_result(pool: &SqlitePool, result: MatchResult) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    // Query current ELO for both agents
    let agent_a_elo: i32 = sqlx::query_scalar("SELECT elo FROM agents WHERE agent_id = ?")
        .bind(&result.agent_a_id)
        .fetch_one(&mut *tx)
        .await?;

    let agent_b_elo: i32 = sqlx::query_scalar("SELECT elo FROM agents WHERE agent_id = ?")
        .bind(&result.agent_b_id)
        .fetch_one(&mut *tx)
        .await?;

    // Determine winner and loser
    let (winner_id, loser_id, winner_elo, loser_elo) = if result.winner_team == 0 {
        (&result.agent_a_id, &result.agent_b_id, agent_a_elo, agent_b_elo)
    } else {
        (&result.agent_b_id, &result.agent_a_id, agent_b_elo, agent_a_elo)
    };

    // Calculate ELO changes
    let (winner_change, loser_change) = crate::server::competitive::elo::calculate_elo_change(winner_elo, loser_elo, 32);

    // Update winner stats
    sqlx::query("UPDATE agents SET elo = elo + ?, wins = wins + 1 WHERE agent_id = ?")
        .bind(winner_change)
        .bind(winner_id)
        .execute(&mut *tx)
        .await?;

    // Update loser stats
    sqlx::query("UPDATE agents SET elo = elo + ?, losses = losses + 1 WHERE agent_id = ?")
        .bind(loser_change)
        .bind(loser_id)
        .execute(&mut *tx)
        .await?;

    // Record ELO changes based on team
    let (agent_a_change, agent_b_change) = if result.winner_team == 0 {
        (winner_change, loser_change)
    } else {
        (loser_change, winner_change)
    };

    // Insert match record
    let completed_at = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO matches (match_id, agent_a_id, agent_b_id, winner_team, win_reason,
         agent_a_elo_before, agent_b_elo_before, agent_a_elo_change, agent_b_elo_change,
         completed_at, replay_path)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&result.match_id)
    .bind(&result.agent_a_id)
    .bind(&result.agent_b_id)
    .bind(result.winner_team as i32)
    .bind(&result.win_reason)
    .bind(agent_a_elo)
    .bind(agent_b_elo)
    .bind(agent_a_change)
    .bind(agent_b_change)
    .bind(&completed_at)
    .bind(&result.replay_path)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    tracing::info!(
        "Persisted match {}: {} vs {} (winner: team {}, ELO: {:+} / {:+})",
        result.match_id,
        result.agent_a_id,
        result.agent_b_id,
        result.winner_team,
        agent_a_change,
        agent_b_change
    );

    Ok(())
}

/// Get leaderboard sorted by ELO
pub async fn get_leaderboard(pool: &SqlitePool) -> Result<Vec<LeaderboardRow>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT agent_name, elo, wins, losses
         FROM agents
         WHERE wins + losses > 0
         ORDER BY elo DESC
         LIMIT 100"
    )
    .fetch_all(pool)
    .await?;

    let mut results = Vec::new();
    for row in rows {
        results.push(LeaderboardRow {
            agent_name: row.try_get("agent_name")?,
            elo: row.try_get("elo")?,
            wins: row.try_get("wins")?,
            losses: row.try_get("losses")?,
        });
    }

    Ok(results)
}

/// Get match list with agent names
pub async fn get_match_list(pool: &SqlitePool) -> Result<Vec<MatchListRow>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT m.match_id, a.agent_name as team0_name, b.agent_name as team1_name,
         m.winner_team, m.win_reason, m.completed_at
         FROM matches m
         JOIN agents a ON m.agent_a_id = a.agent_id
         JOIN agents b ON m.agent_b_id = b.agent_id
         ORDER BY m.completed_at DESC
         LIMIT 50"
    )
    .fetch_all(pool)
    .await?;

    let mut results = Vec::new();
    for row in rows {
        results.push(MatchListRow {
            match_id: row.try_get("match_id")?,
            team0_name: row.try_get("team0_name")?,
            team1_name: row.try_get("team1_name")?,
            winner_team: row.try_get::<i32, _>("winner_team")? as u8,
            win_reason: row.try_get("win_reason")?,
            completed_at: row.try_get("completed_at")?,
        });
    }

    Ok(results)
}

/// Get match detail by ID
pub async fn get_match_detail(pool: &SqlitePool, match_id: &str) -> Result<Option<MatchDetailRow>, sqlx::Error> {
    let row_opt = sqlx::query(
        "SELECT m.match_id, a.agent_name as team0_name, b.agent_name as team1_name,
         m.winner_team, m.win_reason, m.started_at, m.completed_at,
         m.agent_a_elo_before, m.agent_b_elo_before,
         m.agent_a_elo_change, m.agent_b_elo_change, m.replay_path
         FROM matches m
         JOIN agents a ON m.agent_a_id = a.agent_id
         JOIN agents b ON m.agent_b_id = b.agent_id
         WHERE m.match_id = ?"
    )
    .bind(match_id)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row_opt {
        Ok(Some(MatchDetailRow {
            match_id: row.try_get("match_id")?,
            team0_name: row.try_get("team0_name")?,
            team1_name: row.try_get("team1_name")?,
            winner_team: row.try_get::<i32, _>("winner_team")? as u8,
            win_reason: row.try_get("win_reason")?,
            started_at: row.try_get("started_at")?,
            completed_at: row.try_get("completed_at")?,
            team0_elo_before: row.try_get("agent_a_elo_before")?,
            team1_elo_before: row.try_get("agent_b_elo_before")?,
            team0_elo_change: row.try_get("agent_a_elo_change")?,
            team1_elo_change: row.try_get("agent_b_elo_change")?,
            replay_path: row.try_get("replay_path")?,
        }))
    } else {
        Ok(None)
    }
}

/// Get agent profile with match history
pub async fn get_agent_profile(pool: &SqlitePool, agent_id: &str) -> Result<Option<AgentProfileRow>, sqlx::Error> {
    // Query agent stats
    let agent_row_opt = sqlx::query(
        "SELECT agent_id, agent_name, elo, wins, losses
         FROM agents
         WHERE agent_id = ?"
    )
    .bind(agent_id)
    .fetch_optional(pool)
    .await?;

    let agent_row = match agent_row_opt {
        Some(row) => row,
        None => return Ok(None),
    };

    // Query match history (agent can be team 0 or team 1)
    let match_rows = sqlx::query(
        "SELECT m.match_id, m.winner_team, m.completed_at,
         m.agent_a_id, m.agent_b_id,
         m.agent_a_elo_before, m.agent_b_elo_before,
         m.agent_a_elo_change, m.agent_b_elo_change,
         a.agent_name as team0_name, b.agent_name as team1_name
         FROM matches m
         JOIN agents a ON m.agent_a_id = a.agent_id
         JOIN agents b ON m.agent_b_id = b.agent_id
         WHERE m.agent_a_id = ? OR m.agent_b_id = ?
         ORDER BY m.completed_at DESC
         LIMIT 20"
    )
    .bind(agent_id)
    .bind(agent_id)
    .fetch_all(pool)
    .await?;

    let mut match_history = Vec::new();
    for row in match_rows {
        let agent_a_id: String = row.try_get("agent_a_id")?;
        let is_team_0 = agent_a_id == agent_id;

        let opponent_name = if is_team_0 {
            row.try_get("team1_name")?
        } else {
            row.try_get("team0_name")?
        };

        let winner_team: i32 = row.try_get("winner_team")?;
        let is_winner = (is_team_0 && winner_team == 0) || (!is_team_0 && winner_team == 1);

        let elo_before: Option<i32> = if is_team_0 {
            row.try_get("agent_a_elo_before")?
        } else {
            row.try_get("agent_b_elo_before")?
        };

        let elo_change: Option<i32> = if is_team_0 {
            row.try_get("agent_a_elo_change")?
        } else {
            row.try_get("agent_b_elo_change")?
        };

        match_history.push(AgentMatchRow {
            match_id: row.try_get("match_id")?,
            opponent_name,
            is_winner,
            elo_before: elo_before.unwrap_or(1500),
            elo_change: elo_change.unwrap_or(0),
            completed_at: row.try_get("completed_at")?,
        });
    }

    Ok(Some(AgentProfileRow {
        agent_id: agent_row.try_get("agent_id")?,
        agent_name: agent_row.try_get("agent_name")?,
        elo: agent_row.try_get("elo")?,
        wins: agent_row.try_get("wins")?,
        losses: agent_row.try_get("losses")?,
        match_history,
    }))
}
