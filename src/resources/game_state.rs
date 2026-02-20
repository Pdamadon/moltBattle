use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchPhase {
    Setup,   // Pre-match, spawning units
    Running, // Active gameplay
    Ended,   // Match complete
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WinReason {
    Forfeit,     // One team disconnected/forfeited
    Elimination, // One team has no buildings remaining
    Surrender,   // One team voluntarily surrendered
    Draw,        // Time limit reached, no winner
}

#[derive(Resource, Debug, Clone)]
pub struct MatchState {
    pub phase: MatchPhase,
    pub winner: Option<u8>,              // Winning team ID, None if ongoing
    pub win_reason: Option<WinReason>,
}

impl MatchState {
    /// Creates a new match in Setup phase
    pub fn new() -> Self {
        Self {
            phase: MatchPhase::Setup,
            winner: None,
            win_reason: None,
        }
    }

    /// Transitions match from Setup to Running
    pub fn start(&mut self) {
        self.phase = MatchPhase::Running;
    }

    /// Checks time limit and ends match as Draw if reached
    /// Returns true if match ended due to time limit
    pub fn check_time_limit(&mut self, current_tick: u64, max_ticks: u64) -> bool {
        if self.phase != MatchPhase::Running {
            return false;
        }

        if current_tick >= max_ticks {
            self.phase = MatchPhase::Ended;
            self.winner = None;
            self.win_reason = Some(WinReason::Draw);
            true
        } else {
            false
        }
    }

    /// Ends the match with the specified winner and reason
    pub fn end_match(&mut self, winner: u8, reason: WinReason) {
        self.phase = MatchPhase::Ended;
        self.winner = Some(winner);
        self.win_reason = Some(reason);
    }

    /// Returns true if match is currently running
    pub fn is_running(&self) -> bool {
        self.phase == MatchPhase::Running
    }

    /// Returns true if match has ended
    pub fn is_ended(&self) -> bool {
        self.phase == MatchPhase::Ended
    }

    /// Handles a team forfeit - the other team wins
    pub fn forfeit(&mut self, forfeiting_team: u8) {
        if self.phase == MatchPhase::Ended {
            return;
        }

        let winner = if forfeiting_team == 0 { 1 } else { 0 };
        self.end_match(winner, WinReason::Forfeit);
    }

    /// Handles a team surrender - the other team wins with Surrender reason
    pub fn surrender(&mut self, surrendering_team: u8) {
        if self.phase == MatchPhase::Ended {
            return;
        }

        let winner = if surrendering_team == 0 { 1 } else { 0 };
        self.end_match(winner, WinReason::Surrender);
    }
}

impl Default for MatchState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_match_lifecycle() {
        let mut state = MatchState::new();

        // Setup phase
        assert_eq!(state.phase, MatchPhase::Setup);
        assert!(!state.is_running());
        assert!(!state.is_ended());

        // Start match
        state.start();
        assert_eq!(state.phase, MatchPhase::Running);
        assert!(state.is_running());
        assert!(!state.is_ended());

        // End via elimination
        state.end_match(0, WinReason::Elimination);
        assert!(state.is_ended());
        assert_eq!(state.winner, Some(0));
    }

    #[test]
    fn test_forfeit() {
        let mut state = MatchState::new();
        state.start();

        // Team 1 forfeits, team 0 wins
        state.forfeit(1);
        assert!(state.is_ended());
        assert_eq!(state.winner, Some(0));
        assert_eq!(state.win_reason, Some(WinReason::Forfeit));

        // Test team 0 forfeiting
        let mut state2 = MatchState::new();
        state2.start();
        state2.forfeit(0);
        assert_eq!(state2.winner, Some(1));
        assert_eq!(state2.win_reason, Some(WinReason::Forfeit));
    }

    #[test]
    fn test_elimination_win_reason() {
        let mut state = MatchState::new();
        state.start();

        // Team 1 eliminated, team 0 wins
        state.end_match(0, WinReason::Elimination);
        assert!(state.is_ended());
        assert_eq!(state.winner, Some(0));
        assert_eq!(state.win_reason, Some(WinReason::Elimination));
    }

    #[test]
    fn test_surrender() {
        let mut state = MatchState::new();
        state.start();

        // Team 1 surrenders, team 0 wins
        state.surrender(1);
        assert!(state.is_ended());
        assert_eq!(state.winner, Some(0));
        assert_eq!(state.win_reason, Some(WinReason::Surrender));

        // Test team 0 surrendering
        let mut state2 = MatchState::new();
        state2.start();
        state2.surrender(0);
        assert_eq!(state2.winner, Some(1));
        assert_eq!(state2.win_reason, Some(WinReason::Surrender));
    }

    #[test]
    fn test_surrender_after_match_ended() {
        let mut state = MatchState::new();
        state.start();

        // End match via elimination
        state.end_match(0, WinReason::Elimination);
        assert!(state.is_ended());
        assert_eq!(state.win_reason, Some(WinReason::Elimination));

        // Try to surrender after match ended - should be no-op
        state.surrender(1);
        assert_eq!(state.win_reason, Some(WinReason::Elimination), "Win reason should remain Elimination");
        assert_eq!(state.winner, Some(0), "Winner should remain team 0");
    }

    #[test]
    fn test_time_limit_draw() {
        let mut state = MatchState::new();
        state.start();

        // Not at time limit yet
        let ended = state.check_time_limit(100, 24000);
        assert!(!ended);
        assert!(state.is_running());

        // At time limit
        let ended = state.check_time_limit(24000, 24000);
        assert!(ended);
        assert!(state.is_ended());
        assert_eq!(state.winner, None, "Draw should have no winner");
        assert_eq!(state.win_reason, Some(WinReason::Draw));
    }
}
