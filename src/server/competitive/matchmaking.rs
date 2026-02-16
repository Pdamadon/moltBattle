use crate::server::protocol::ServerMessage;
use crate::server::websocket::AppState;

/// Challenge timeout in seconds
pub const CHALLENGE_TIMEOUT_SECS: u64 = 60;

/// Check if a challenge has expired
pub fn is_challenge_expired(created_at: std::time::Instant) -> bool {
    created_at.elapsed().as_secs() > CHALLENGE_TIMEOUT_SECS
}

/// Clean up expired challenges and notify challengers
pub async fn cleanup_expired_challenges(app_state: &AppState) {
    let mut challenges = app_state.challenges.lock().await;
    let mut expired_ids = Vec::new();

    // Find expired challenges
    for (challenge_id, challenge) in challenges.iter() {
        if is_challenge_expired(challenge.created_at) {
            expired_ids.push((challenge_id.clone(), challenge.challenger_id.clone()));
        }
    }

    // Remove expired challenges and notify challengers
    for (challenge_id, challenger_id) in expired_ids {
        challenges.remove(&challenge_id);

        // Send ChallengeExpired to challenger
        let registry = app_state.agent_registry.lock().await;
        if let Some(challenger_info) = registry.get(&challenger_id) {
            let msg = ServerMessage::ChallengeExpired {
                challenge_id: challenge_id.clone(),
            };
            let _ = challenger_info.session_tx.send(msg).await;
            tracing::debug!("Sent ChallengeExpired for challenge {}", challenge_id);
        }
        drop(registry);
    }
}
