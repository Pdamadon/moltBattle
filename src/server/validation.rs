use crate::components::unit::{Alive, Unit};
use crate::server::protocol::{ServerMessage, UnitAction};
use crate::types::ids::UnitId;
use bevy_ecs::prelude::*;

const MAX_MESSAGE_SIZE: usize = 65536; // 64KB
const MAX_ACTIONS_PER_TICK: usize = 5; // One per unit
const MAP_WIDTH: u16 = 64;
const MAP_HEIGHT: u16 = 64;

/// Validation errors with enough information to produce descriptive messages
#[derive(Debug, Clone, PartialEq)]
pub enum ValidationError {
    MessageTooLarge { size: usize, max: usize },
    ParseError { details: String },
    UnknownMessageType { received: String },
    TickMismatch { expected: u64, received: u64 },
    UnitNotOwned { unit_id: UnitId, agent_team: u8 },
    UnitNotFound { unit_id: UnitId },
    UnitDead { unit_id: UnitId },
    InvalidTactic { received: String, valid: Vec<String> },
    TooManyActions { count: usize, max: usize },
    DuplicateUnitAction { unit_id: UnitId },
    TargetOutOfBounds { x: u16, y: u16, map_width: u16, map_height: u16 },
    InvalidTargetUnit { target_id: UnitId },
}

impl ValidationError {
    /// Convert validation error to ServerMessage::Error with descriptive message
    pub fn to_error_message(&self) -> ServerMessage {
        let (code, message) = match self {
            ValidationError::MessageTooLarge { size, max } => (
                "message_too_large",
                format!("Message is {} bytes, max is {} bytes", size, max),
            ),
            ValidationError::ParseError { details } => (
                "parse_error",
                format!("JSON parse error: {}", details),
            ),
            ValidationError::UnknownMessageType { received } => (
                "unknown_message_type",
                format!("Unknown message type '{}'", received),
            ),
            ValidationError::TickMismatch { expected, received } => (
                "tick_mismatch",
                format!("Expected action for tick {}, received tick {}", expected, received),
            ),
            ValidationError::UnitNotOwned { unit_id, agent_team } => (
                "unit_not_owned",
                format!(
                    "Unit (team={}, index={}) belongs to team {}, you are team {}",
                    unit_id.team, unit_id.index, unit_id.team, agent_team
                ),
            ),
            ValidationError::UnitNotFound { unit_id } => (
                "unit_not_found",
                format!(
                    "Unit (team={}, index={}) does not exist",
                    unit_id.team, unit_id.index
                ),
            ),
            ValidationError::UnitDead { unit_id } => (
                "unit_dead",
                format!(
                    "Unit (team={}, index={}) is dead and cannot be commanded",
                    unit_id.team, unit_id.index
                ),
            ),
            ValidationError::InvalidTactic { received, valid } => (
                "invalid_tactic",
                format!(
                    "Unknown tactic '{}'. Valid tactics: {}",
                    received,
                    valid.join(", ")
                ),
            ),
            ValidationError::TooManyActions { count, max } => (
                "too_many_actions",
                format!("Received {} actions, max is {} (one per unit)", count, max),
            ),
            ValidationError::DuplicateUnitAction { unit_id } => (
                "duplicate_unit_action",
                format!(
                    "Unit (team={}, index={}) commanded multiple times in same tick",
                    unit_id.team, unit_id.index
                ),
            ),
            ValidationError::TargetOutOfBounds { x, y, map_width, map_height } => (
                "target_out_of_bounds",
                format!(
                    "Target position ({}, {}) is outside map bounds ({}x{})",
                    x, y, map_width, map_height
                ),
            ),
            ValidationError::InvalidTargetUnit { target_id } => (
                "invalid_target_unit",
                format!(
                    "Target unit (team={}, index={}) is invalid (does not exist or is not an enemy)",
                    target_id.team, target_id.index
                ),
            ),
        };

        ServerMessage::Error {
            code: code.to_string(),
            message,
            tick: None,
        }
    }
}

/// Validate message size before parsing
pub fn validate_message_size(raw: &str) -> Result<(), ValidationError> {
    if raw.len() > MAX_MESSAGE_SIZE {
        Err(ValidationError::MessageTooLarge {
            size: raw.len(),
            max: MAX_MESSAGE_SIZE,
        })
    } else {
        Ok(())
    }
}

/// Validate a single action against game state
pub fn validate_action(
    action: &UnitAction,
    team: u8,
    _current_tick: u64,
    world: &mut World,
) -> Result<(), ValidationError> {
    // Produce and CancelBuild target buildings, not units - validated separately
    match action {
        UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } => {
            return Ok(()); // Skip validation for now - will be implemented in dedicated function
        }
        _ => {}
    }

    // Extract unit_id from action
    let unit_id = match action {
        UnitAction::Move { unit_id, .. } => unit_id,
        UnitAction::Attack { unit_id, .. } => unit_id,
        UnitAction::UseTactic { unit_id, .. } => unit_id,
        UnitAction::Hold { unit_id } => unit_id,
        UnitAction::Build { unit_id, .. } => unit_id,
        UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } => {
            unreachable!("Already handled above")
        }
    };

    // Find the unit entity
    let mut query = world.query::<(Entity, &Unit, Option<&Alive>)>();
    let unit_result = query
        .iter(world)
        .find(|(_, unit, _)| unit.id == *unit_id);

    let (_entity, unit, alive_opt) = match unit_result {
        Some(result) => result,
        None => return Err(ValidationError::UnitNotFound { unit_id: *unit_id }),
    };

    // Check ownership
    if unit.team.0 != team {
        return Err(ValidationError::UnitNotOwned {
            unit_id: *unit_id,
            agent_team: team,
        });
    }

    // Check if alive
    if alive_opt.is_none() {
        return Err(ValidationError::UnitDead { unit_id: *unit_id });
    }

    // Action-specific validation
    match action {
        UnitAction::Move { target_x, target_y, .. } => {
            if *target_x >= MAP_WIDTH || *target_y >= MAP_HEIGHT {
                return Err(ValidationError::TargetOutOfBounds {
                    x: *target_x,
                    y: *target_y,
                    map_width: MAP_WIDTH,
                    map_height: MAP_HEIGHT,
                });
            }
        }
        UnitAction::Attack { target_id, .. } => {
            // Check that target exists and is an enemy
            let mut target_query = world.query::<(&Unit, Option<&Alive>)>();
            let target_result = target_query
                .iter(world)
                .find(|(target_unit, _)| target_unit.id == *target_id);

            match target_result {
                Some((target_unit, _)) => {
                    // Target must be on different team
                    if target_unit.team.0 == team {
                        return Err(ValidationError::InvalidTargetUnit { target_id: *target_id });
                    }
                }
                None => {
                    return Err(ValidationError::InvalidTargetUnit { target_id: *target_id });
                }
            }
        }
        UnitAction::UseTactic { tactic, .. } => {
            let valid_tactics = vec!["scan", "overcharge", "reinforce", "smoke"];
            let tactic_lower = tactic.to_lowercase();
            if !valid_tactics.contains(&tactic_lower.as_str()) {
                return Err(ValidationError::InvalidTactic {
                    received: tactic.clone(),
                    valid: valid_tactics.iter().map(|s| s.to_string()).collect(),
                });
            }
        }
        UnitAction::Hold { .. } => {
            // Hold is always valid if unit exists and is owned
        }
        UnitAction::Build { .. } => {
            // Build validation happens in validate_build_action (Task 2)
            // For now, just verify unit exists, alive, owned (already done above)
        }
        UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } => {
            unreachable!("Already handled at start of function")
        }
    }

    Ok(())
}

/// Validate a batch of actions for a single tick
/// Returns a list of (action_index, error) pairs for invalid actions
pub fn validate_action_batch(
    tick: u64,
    actions: &[UnitAction],
    team: u8,
    current_tick: u64,
    world: &mut World,
) -> Vec<(usize, ValidationError)> {
    let mut errors = Vec::new();

    // Check tick matches
    if tick != current_tick {
        errors.push((
            0,
            ValidationError::TickMismatch {
                expected: current_tick,
                received: tick,
            },
        ));
        // If tick doesn't match, reject all actions
        return errors;
    }

    // Check action count
    if actions.len() > MAX_ACTIONS_PER_TICK {
        errors.push((
            0,
            ValidationError::TooManyActions {
                count: actions.len(),
                max: MAX_ACTIONS_PER_TICK,
            },
        ));
        // Continue validating individual actions
    }

    // Check for duplicate unit IDs
    let mut seen_units = std::collections::HashSet::new();
    for (idx, action) in actions.iter().enumerate() {
        let unit_id_opt = match action {
            UnitAction::Move { unit_id, .. } => Some(*unit_id),
            UnitAction::Attack { unit_id, .. } => Some(*unit_id),
            UnitAction::UseTactic { unit_id, .. } => Some(*unit_id),
            UnitAction::Hold { unit_id } => Some(*unit_id),
            UnitAction::Build { unit_id, .. } => Some(*unit_id),
            UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } => None, // No unit_id
        };

        if let Some(unit_id) = unit_id_opt {
            if !seen_units.insert(unit_id) {
                errors.push((idx, ValidationError::DuplicateUnitAction { unit_id }));
            }
        }
    }

    // Validate each action individually
    for (idx, action) in actions.iter().enumerate() {
        if let Err(err) = validate_action(action, team, current_tick, world) {
            errors.push((idx, err));
        }
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::position::FixedPos;
    use crate::types::ids::{TeamId, UnitId};

    fn create_test_world() -> World {
        let mut world = World::new();
        let mut commands = world.commands();

        // Spawn units for both teams
        spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        spawn_unit(
            &mut commands,
            UnitType::Skirmisher,
            UnitId::new(0, 1),
            TeamId::new(0),
            FixedPos::new(15, 15),
        );
        spawn_unit(
            &mut commands,
            UnitType::Scout,
            UnitId::new(1, 0),
            TeamId::new(1),
            FixedPos::new(50, 50),
        );

        world.flush();
        world
    }

    #[test]
    fn test_message_size_limit() {
        // Exactly 64KB should pass
        let valid = "a".repeat(65536);
        assert!(validate_message_size(&valid).is_ok());

        // 64KB + 1 should fail
        let invalid = "a".repeat(65537);
        let result = validate_message_size(&invalid);
        assert!(result.is_err());
        match result.unwrap_err() {
            ValidationError::MessageTooLarge { size, max } => {
                assert_eq!(size, 65537);
                assert_eq!(max, 65536);
            }
            _ => panic!("Wrong error type"),
        }
    }

    #[test]
    fn test_unit_not_owned() {
        let mut world = create_test_world();

        // Team 0 trying to command team 1 unit
        let action = UnitAction::Move {
            unit_id: UnitId::new(1, 0),
            target_x: 20,
            target_y: 20,
        };

        let result = validate_action(&action, 0, 0, &mut world);
        assert!(result.is_err());
        match result.unwrap_err() {
            ValidationError::UnitNotOwned { unit_id, agent_team } => {
                assert_eq!(unit_id, UnitId::new(1, 0));
                assert_eq!(agent_team, 0);
            }
            _ => panic!("Wrong error type"),
        }
    }

    #[test]
    fn test_unit_not_found() {
        let mut world = create_test_world();

        // Non-existent unit
        let action = UnitAction::Move {
            unit_id: UnitId::new(0, 99),
            target_x: 20,
            target_y: 20,
        };

        let result = validate_action(&action, 0, 0, &mut world);
        assert!(result.is_err());
        match result.unwrap_err() {
            ValidationError::UnitNotFound { unit_id } => {
                assert_eq!(unit_id, UnitId::new(0, 99));
            }
            _ => panic!("Wrong error type"),
        }
    }

    #[test]
    fn test_unit_dead() {
        let mut world = create_test_world();

        // Find the unit entity and remove Alive component
        let mut query = world.query::<(Entity, &Unit)>();
        let entity = query
            .iter(&world)
            .find(|(_, unit)| unit.id == UnitId::new(0, 0))
            .map(|(e, _)| e)
            .unwrap();

        world.entity_mut(entity).remove::<Alive>();

        // Try to command dead unit
        let action = UnitAction::Move {
            unit_id: UnitId::new(0, 0),
            target_x: 20,
            target_y: 20,
        };

        let result = validate_action(&action, 0, 0, &mut world);
        assert!(result.is_err());
        match result.unwrap_err() {
            ValidationError::UnitDead { unit_id } => {
                assert_eq!(unit_id, UnitId::new(0, 0));
            }
            _ => panic!("Wrong error type"),
        }
    }

    #[test]
    fn test_invalid_tactic() {
        let mut world = create_test_world();

        let action = UnitAction::UseTactic {
            unit_id: UnitId::new(0, 0),
            tactic: "fireball".to_string(),
            target_x: 20,
            target_y: 20,
        };

        let result = validate_action(&action, 0, 0, &mut world);
        assert!(result.is_err());
        match result.unwrap_err() {
            ValidationError::InvalidTactic { received, valid } => {
                assert_eq!(received, "fireball");
                assert_eq!(valid, vec!["scan", "overcharge", "reinforce", "smoke"]);
            }
            _ => panic!("Wrong error type"),
        }
    }

    #[test]
    fn test_valid_tactics_accepted() {
        let mut world = create_test_world();

        let valid_tactics = vec!["scan", "overcharge", "reinforce", "smoke"];
        for tactic in valid_tactics {
            let action = UnitAction::UseTactic {
                unit_id: UnitId::new(0, 0),
                tactic: tactic.to_string(),
                target_x: 20,
                target_y: 20,
            };

            let result = validate_action(&action, 0, 0, &mut world);
            assert!(result.is_ok(), "Tactic '{}' should be valid", tactic);
        }

        // Also test case-insensitive
        let action = UnitAction::UseTactic {
            unit_id: UnitId::new(0, 0),
            tactic: "SCAN".to_string(),
            target_x: 20,
            target_y: 20,
        };
        assert!(validate_action(&action, 0, 0, &mut world).is_ok());
    }

    #[test]
    fn test_too_many_actions() {
        let mut world = create_test_world();

        // Create 6 actions (more than max of 5)
        let actions = vec![
            UnitAction::Hold { unit_id: UnitId::new(0, 0) },
            UnitAction::Hold { unit_id: UnitId::new(0, 1) },
            UnitAction::Hold { unit_id: UnitId::new(0, 2) },
            UnitAction::Hold { unit_id: UnitId::new(0, 3) },
            UnitAction::Hold { unit_id: UnitId::new(0, 4) },
            UnitAction::Hold { unit_id: UnitId::new(0, 5) },
        ];

        let errors = validate_action_batch(0, &actions, 0, 0, &mut world);
        assert!(!errors.is_empty());

        // Should have a TooManyActions error
        let has_too_many = errors.iter().any(|(_, err)| {
            matches!(err, ValidationError::TooManyActions { count: 6, max: 5 })
        });
        assert!(has_too_many);
    }

    #[test]
    fn test_duplicate_unit_action() {
        let mut world = create_test_world();

        // Command same unit twice
        let actions = vec![
            UnitAction::Move {
                unit_id: UnitId::new(0, 0),
                target_x: 20,
                target_y: 20,
            },
            UnitAction::Hold { unit_id: UnitId::new(0, 0) },
        ];

        let errors = validate_action_batch(0, &actions, 0, 0, &mut world);
        assert!(!errors.is_empty());

        // Should have a DuplicateUnitAction error
        let has_duplicate = errors.iter().any(|(_, err)| {
            matches!(err, ValidationError::DuplicateUnitAction { unit_id } if *unit_id == UnitId::new(0, 0))
        });
        assert!(has_duplicate);
    }

    #[test]
    fn test_target_out_of_bounds() {
        let mut world = create_test_world();

        // Move to position outside map
        let action = UnitAction::Move {
            unit_id: UnitId::new(0, 0),
            target_x: 99,
            target_y: 99,
        };

        let result = validate_action(&action, 0, 0, &mut world);
        assert!(result.is_err());
        match result.unwrap_err() {
            ValidationError::TargetOutOfBounds { x, y, map_width, map_height } => {
                assert_eq!(x, 99);
                assert_eq!(y, 99);
                assert_eq!(map_width, 64);
                assert_eq!(map_height, 64);
            }
            _ => panic!("Wrong error type"),
        }
    }

    #[test]
    fn test_error_messages_descriptive() {
        // Test that each error type produces a non-empty, specific message
        let errors = vec![
            ValidationError::MessageTooLarge { size: 100000, max: 65536 },
            ValidationError::ParseError { details: "unexpected token".to_string() },
            ValidationError::UnknownMessageType { received: "invalid".to_string() },
            ValidationError::TickMismatch { expected: 42, received: 40 },
            ValidationError::UnitNotOwned { unit_id: UnitId::new(1, 0), agent_team: 0 },
            ValidationError::UnitNotFound { unit_id: UnitId::new(0, 99) },
            ValidationError::UnitDead { unit_id: UnitId::new(0, 0) },
            ValidationError::InvalidTactic {
                received: "fireball".to_string(),
                valid: vec!["scan".to_string(), "overcharge".to_string()],
            },
            ValidationError::TooManyActions { count: 6, max: 5 },
            ValidationError::DuplicateUnitAction { unit_id: UnitId::new(0, 0) },
            ValidationError::TargetOutOfBounds { x: 99, y: 99, map_width: 64, map_height: 64 },
            ValidationError::InvalidTargetUnit { target_id: UnitId::new(1, 0) },
        ];

        for error in errors {
            let msg = error.to_error_message();
            match msg {
                ServerMessage::Error { code, message, .. } => {
                    assert!(!code.is_empty(), "Error code should not be empty");
                    assert!(!message.is_empty(), "Error message should not be empty");
                    assert!(message.len() > 10, "Error message should be descriptive");
                }
                _ => panic!("Expected Error message"),
            }
        }
    }
}
