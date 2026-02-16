/// Calculate ELO rating changes for winner and loser
///
/// Returns (winner_change, loser_change) where winner_change is always positive
/// and loser_change is always negative.
///
/// # Arguments
/// * `winner_elo` - Current ELO rating of the winner
/// * `loser_elo` - Current ELO rating of the loser
/// * `k_factor` - K-factor for ELO calculation (typically 32)
pub fn calculate_elo_change(winner_elo: i32, loser_elo: i32, k_factor: i32) -> (i32, i32) {
    // Calculate expected score for winner (probability of winning)
    let expected_winner = 1.0 / (1.0 + 10_f64.powf((loser_elo - winner_elo) as f64 / 400.0));

    // Calculate expected score for loser
    let expected_loser = 1.0 - expected_winner;

    // Actual scores: winner gets 1.0, loser gets 0.0
    let actual_winner = 1.0;
    let actual_loser = 0.0;

    // Calculate rating changes
    let winner_change = (k_factor as f64 * (actual_winner - expected_winner)).round() as i32;
    let loser_change = (k_factor as f64 * (actual_loser - expected_loser)).round() as i32;

    // Ensure at least +1 for winner, -1 for loser (avoid zero changes)
    let winner_change = winner_change.max(1);
    let loser_change = loser_change.min(-1);

    (winner_change, loser_change)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_equal_elo() {
        // Equal ratings should result in symmetric changes
        let (winner_change, loser_change) = calculate_elo_change(1500, 1500, 32);

        assert_eq!(winner_change, 16);
        assert_eq!(loser_change, -16);
        assert!(winner_change > 0, "Winner should gain points");
        assert!(loser_change < 0, "Loser should lose points");
    }

    #[test]
    fn test_strong_beats_weak() {
        // Strong player (1800) beats weak player (1200)
        // Winner should gain few points (expected to win)
        let (winner_change, loser_change) = calculate_elo_change(1800, 1200, 32);

        assert!(winner_change > 0 && winner_change < 10, "Strong winner should gain few points");
        assert!(loser_change < 0 && loser_change > -10, "Weak loser should lose few points");
        assert_eq!(winner_change, -loser_change, "Changes should be symmetric");
    }

    #[test]
    fn test_weak_beats_strong() {
        // Weak player (1200) beats strong player (1800)
        // Winner should gain many points (upset victory)
        let (winner_change, loser_change) = calculate_elo_change(1200, 1800, 32);

        assert!(winner_change > 20, "Weak winner should gain many points (got {})", winner_change);
        assert!(loser_change < -20, "Strong loser should lose many points (got {})", loser_change);
        assert_eq!(winner_change, -loser_change, "Changes should be symmetric");
    }

    #[test]
    fn test_minimum_change() {
        // Even with extreme rating differences, there should be at least +1/-1 change
        let (winner_change, loser_change) = calculate_elo_change(2800, 800, 32);

        assert!(winner_change >= 1, "Winner should gain at least 1 point");
        assert!(loser_change <= -1, "Loser should lose at least 1 point");
    }
}
