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
    VpThreshold, // First to 500 VP
    TimeLimit,   // 12 minutes elapsed, highest VP wins
    Forfeit,     // One team disconnected/forfeited
}

#[derive(Resource, Debug, Clone)]
pub struct MatchState {
    pub phase: MatchPhase,
    pub vp: [u32; 2],                    // Victory points per team (index = team_id)
    pub winner: Option<u8>,              // Winning team ID, None if ongoing
    pub win_reason: Option<WinReason>,
    pub owned_objectives: [u8; 2],       // Count of control points owned per team
}

impl MatchState {
    /// Creates a new match in Setup phase
    pub fn new() -> Self {
        Self {
            phase: MatchPhase::Setup,
            vp: [0, 0],
            winner: None,
            win_reason: None,
            owned_objectives: [0, 0],
        }
    }

    /// Transitions match from Setup to Running
    pub fn start(&mut self) {
        self.phase = MatchPhase::Running;
    }

    /// Adds VP to a team and checks for VP threshold win condition (>= 500)
    pub fn add_vp(&mut self, team: u8, amount: u32) {
        if self.phase != MatchPhase::Running {
            return;
        }

        let team_index = team as usize;
        self.vp[team_index] = self.vp[team_index].saturating_add(amount);

        // Check VP threshold win condition
        if self.vp[team_index] >= 500 {
            self.end_match(team, WinReason::VpThreshold);
        }
    }

    /// Checks time limit and ends match if reached
    /// Returns true if match ended due to time limit
    pub fn check_time_limit(&mut self, current_tick: u64, max_ticks: u64) -> bool {
        if self.phase != MatchPhase::Running {
            return false;
        }

        if current_tick >= max_ticks {
            // Determine winner by VP count
            let winner = if self.vp[0] > self.vp[1] {
                0
            } else if self.vp[1] > self.vp[0] {
                1
            } else {
                // Tie: team 0 wins (deterministic tiebreaker)
                0
            };

            self.end_match(winner, WinReason::TimeLimit);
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
}

impl Default for MatchState {
    fn default() -> Self {
        Self::new()
    }
}

// VP generation rules (documented here, implemented by objectives system later):
// - Each owned control point generates +1 VP per second = +1 VP every 10 ticks
// - VP accumulates for each team independently
// - First team to 500 VP wins immediately
// - At 12 minutes (7200 ticks), time limit triggers, highest VP wins

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vp_threshold_win() {
        let mut state = MatchState::new();
        state.start();

        // Add VP incrementally
        state.add_vp(0, 100);
        assert!(state.is_running());
        assert_eq!(state.vp[0], 100);

        state.add_vp(0, 200);
        assert!(state.is_running());
        assert_eq!(state.vp[0], 300);

        // Reach threshold
        state.add_vp(0, 200);
        assert!(state.is_ended());
        assert_eq!(state.winner, Some(0));
        assert_eq!(state.win_reason, Some(WinReason::VpThreshold));
        assert_eq!(state.vp[0], 500);
    }

    #[test]
    fn test_time_limit_win() {
        let mut state = MatchState::new();
        state.start();

        // Team 1 has more VP
        state.add_vp(0, 100);
        state.add_vp(1, 300);

        // Check time limit at tick 7200
        let ended = state.check_time_limit(7200, 7200);
        assert!(ended);
        assert!(state.is_ended());
        assert_eq!(state.winner, Some(1));
        assert_eq!(state.win_reason, Some(WinReason::TimeLimit));
    }

    #[test]
    fn test_time_limit_tie() {
        let mut state = MatchState::new();
        state.start();

        // Equal VP
        state.add_vp(0, 200);
        state.add_vp(1, 200);

        // Check time limit
        let ended = state.check_time_limit(7200, 7200);
        assert!(ended);
        assert!(state.is_ended());
        assert_eq!(state.winner, Some(0), "Team 0 wins tie (deterministic tiebreaker)");
        assert_eq!(state.win_reason, Some(WinReason::TimeLimit));
    }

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

        // Add VP to 500
        state.add_vp(0, 500);
        assert_eq!(state.phase, MatchPhase::Ended);
        assert!(!state.is_running());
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
}
