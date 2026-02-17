use crate::components::building::{Building, BuildingType};
use crate::components::unit::{Alive, Unit, UnitType};
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::map::GameMap;
use crate::server::protocol::{ServerMessage, UnitAction};
use crate::types::ids::UnitId;
use bevy_ecs::prelude::*;

const MAX_MESSAGE_SIZE: usize = 65536; // 64KB
// Note: MAX_ACTIONS_PER_TICK is enforced on pre-expansion commands in apply_commands
pub const MAX_ACTIONS_PER_TICK: usize = 5;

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
    InsufficientMinerals { have: i32, need: u32 },
    InsufficientGas { have: i32, need: u32 },
    InvalidBuildingType { received: String },
    PrerequisiteNotMet { building: String, requires: String },
    InvalidPlacement { reason: String },
    NotAWorker { unit_id: UnitId },
    QueueFull { building_id: u16 },
    BuildingNotFound { building_id: u16 },
    BuildingNotOwned { building_id: u16, agent_team: u8 },
    NotUnderConstruction { building_id: u16 },
    InsufficientSupply { used: u32, cap: u32, need: u32 },
    UpgradeInProgress { building_id: u16 },
    InvalidUpgradeType { received: String },
    UpgradeNotAvailable { upgrade: String, reason: String },
    InvalidResourceType { received: String },
    NoResourceAtPosition { resource_type: String, x: u16, y: u16 },
    TargetBuildingNotFound { building_id: u16 },
    TargetBuildingNotEnemy { building_id: u16, agent_team: u8 },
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
                    "Unit (team={}, index={}) does not exist. The unit may have been destroyed. Check the units array in your latest Observe message",
                    unit_id.team, unit_id.index
                ),
            ),
            ValidationError::UnitDead { unit_id } => (
                "unit_dead",
                format!(
                    "Unit (team={}, index={}) is dead and cannot be commanded. Dead units cannot receive commands. In v2.0, units are permanently destroyed",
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
            ValidationError::InsufficientMinerals { have, need } => (
                "insufficient_minerals",
                format!("Need {} minerals but only have {}. Workers auto-harvest minerals. Build more workers or wait for resources to accumulate. See docs/API_REFERENCE.md#economy", need, have),
            ),
            ValidationError::InsufficientGas { have, need } => (
                "insufficient_gas",
                format!("Need {} gas but only have {}. Build a Refinery on a gas geyser and assign workers to harvest gas. See docs/API_REFERENCE.md#economy", need, have),
            ),
            ValidationError::InvalidBuildingType { received } => (
                "invalid_building_type",
                format!("Unknown building type '{}'. Valid types: TownHall, Barracks, Armory, TechLab, Refinery, Turret, SupplyDepot, Watchtower", received),
            ),
            ValidationError::PrerequisiteNotMet { building, requires } => (
                "prerequisite_not_met",
                format!("Building '{}' requires '{}' to be built first. Tech tree: TownHall -> Barracks -> Armory -> TechLab", building, requires),
            ),
            ValidationError::InvalidPlacement { reason } => (
                "invalid_placement",
                format!("Cannot place building: {}. Ensure the building footprint fits within map bounds, tiles are walkable, and no other buildings overlap", reason),
            ),
            ValidationError::NotAWorker { unit_id } => (
                "not_a_worker",
                format!(
                    "Unit (team={}, index={}) is not a worker and cannot build. Only workers (unit_type 'Worker') can construct buildings",
                    unit_id.team, unit_id.index
                ),
            ),
            ValidationError::QueueFull { building_id } => (
                "queue_full",
                format!("Building {} production queue is full (max 5 units). Wait for current production to finish or cancel a queued item with cancel_production", building_id),
            ),
            ValidationError::BuildingNotFound { building_id } => (
                "building_not_found",
                format!("Building {} does not exist. Check the buildings array in your latest Observe message for valid building_ids", building_id),
            ),
            ValidationError::BuildingNotOwned { building_id, agent_team } => (
                "building_not_owned",
                format!("Building {} is not owned by team {}", building_id, agent_team),
            ),
            ValidationError::NotUnderConstruction { building_id } => (
                "not_under_construction",
                format!("Building {} is not under construction and cannot be cancelled", building_id),
            ),
            ValidationError::InsufficientSupply { used, cap, need } => (
                "insufficient_supply",
                format!("Need {} supply but only have {}/{} available. Build a SupplyDepot (100 minerals, +10 supply) or TownHall (400 minerals, +10 supply) to increase supply cap", need, cap - used, cap),
            ),
            ValidationError::UpgradeInProgress { building_id } => (
                "upgrade_in_progress",
                format!("Building {} is already researching an upgrade. Each building can only research one upgrade at a time. Wait for completion or use a different building", building_id),
            ),
            ValidationError::InvalidUpgradeType { received } => (
                "invalid_upgrade_type",
                format!("Unknown upgrade type '{}'. Valid types: WeaponLv1, WeaponLv2, WeaponLv3, ArmorLv1, ArmorLv2, ArmorLv3, StimPack, SiegeMode, Cloak", received),
            ),
            ValidationError::UpgradeNotAvailable { upgrade, reason } => (
                "upgrade_not_available",
                format!("Upgrade '{}' not available: {}", upgrade, reason),
            ),
            ValidationError::InvalidResourceType { received } => (
                "invalid_resource_type",
                format!("Invalid resource type '{}'. Must be 'minerals' or 'gas'", received),
            ),
            ValidationError::NoResourceAtPosition { resource_type, x, y } => (
                "no_resource_at_position",
                format!("No {} resource found at ({}, {}). Check resource_nodes in Observe for valid mineral/gas positions", resource_type, x, y),
            ),
            ValidationError::TargetBuildingNotFound { building_id } => (
                "target_building_not_found",
                format!("Target building {} does not exist. Enemy buildings are only visible in fog-of-war revealed areas", building_id),
            ),
            ValidationError::TargetBuildingNotEnemy { building_id, agent_team } => (
                "target_building_not_enemy",
                format!("Target building {} is not an enemy building (you are team {})", building_id, agent_team),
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
    // Produce, CancelBuild, CancelProduction, SetRallyPoint, Research, Gather, and AttackBuilding - validated by dedicated functions
    // Group/selector commands should never reach validation (expanded before validation)
    match action {
        UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } | UnitAction::CancelProduction { .. } | UnitAction::SetRallyPoint { .. } | UnitAction::Research { .. } | UnitAction::Gather { .. } | UnitAction::AttackBuilding { .. } => {
            return Ok(()); // Skip validation for now - will be implemented in dedicated function
        }
        UnitAction::GroupMove { .. } | UnitAction::GroupAttack { .. } | UnitAction::GroupAttackBuilding { .. } | UnitAction::GroupHold { .. } | UnitAction::GroupGather { .. } | UnitAction::TypeSelectorMove { .. } | UnitAction::TypeSelectorAttack { .. } | UnitAction::TypeSelectorAttackBuilding { .. } | UnitAction::TypeSelectorHold { .. } => {
            return Ok(()); // Group/selector commands are expanded before reaching validation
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
        UnitAction::UseAbility { unit_id, .. } => unit_id,
        UnitAction::Gather { unit_id, .. } => unit_id,
        UnitAction::AttackBuilding { unit_id, .. } => unit_id,
        UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } | UnitAction::CancelProduction { .. } | UnitAction::SetRallyPoint { .. } | UnitAction::Research { .. } => {
            unreachable!("Already handled above")
        }
        UnitAction::GroupMove { .. } | UnitAction::GroupAttack { .. } | UnitAction::GroupAttackBuilding { .. } | UnitAction::GroupHold { .. } | UnitAction::GroupGather { .. } | UnitAction::TypeSelectorMove { .. } | UnitAction::TypeSelectorAttack { .. } | UnitAction::TypeSelectorAttackBuilding { .. } | UnitAction::TypeSelectorHold { .. } => {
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
            let map = world.resource::<GameMap>();
            let map_width = map.width as u16;
            let map_height = map.height as u16;
            if *target_x >= map_width || *target_y >= map_height {
                return Err(ValidationError::TargetOutOfBounds {
                    x: *target_x,
                    y: *target_y,
                    map_width,
                    map_height,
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
        UnitAction::UseAbility { .. } => {
            // UseAbility validation just checks unit exists, alive, owned (already done above)
            // Ability-specific validation (cooldown, unlock status) happens in action handler
        }
        UnitAction::Gather { .. } | UnitAction::AttackBuilding { .. } => {
            // Gather and AttackBuilding validation - will be implemented in Plan 03
            // For now, just verify unit exists, alive, owned (already done above)
        }
        UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } | UnitAction::CancelProduction { .. } | UnitAction::SetRallyPoint { .. } | UnitAction::Research { .. } => {
            unreachable!("Already handled at start of function")
        }
        UnitAction::GroupMove { .. } | UnitAction::GroupAttack { .. } | UnitAction::GroupAttackBuilding { .. } | UnitAction::GroupHold { .. } | UnitAction::GroupGather { .. } | UnitAction::TypeSelectorMove { .. } | UnitAction::TypeSelectorAttack { .. } | UnitAction::TypeSelectorAttackBuilding { .. } | UnitAction::TypeSelectorHold { .. } => {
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
            UnitAction::UseAbility { unit_id, .. } => Some(*unit_id),
            UnitAction::Gather { unit_id, .. } => Some(*unit_id),
            UnitAction::AttackBuilding { unit_id, .. } => Some(*unit_id),
            UnitAction::Produce { .. } | UnitAction::CancelBuild { .. } | UnitAction::CancelProduction { .. } | UnitAction::SetRallyPoint { .. } | UnitAction::Research { .. } => None, // No unit_id
            // Group/selector commands don't have a single unit_id — skip duplicate check
            UnitAction::GroupMove { .. } | UnitAction::GroupAttack { .. } | UnitAction::GroupAttackBuilding { .. } | UnitAction::GroupHold { .. } | UnitAction::GroupGather { .. } | UnitAction::TypeSelectorMove { .. } | UnitAction::TypeSelectorAttack { .. } | UnitAction::TypeSelectorAttackBuilding { .. } | UnitAction::TypeSelectorHold { .. } => None,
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

/// Validate a Build action with full placement checks
pub fn validate_build_action(
    unit_id: &UnitId,
    building_type_str: &str,
    pos_x: u16,
    pos_y: u16,
    team: u8,
    world: &mut World,
    map: &GameMap,
    balance: &BalanceConfig,
    team_resources: &TeamResources,
) -> Result<(), ValidationError> {
    // 1. Verify worker exists, owned, alive
    let mut query = world.query::<(&Unit, Option<&Alive>)>();
    let unit_result = query
        .iter(world)
        .find(|(unit, _)| unit.id == *unit_id);

    let (unit, alive_opt) = match unit_result {
        Some(result) => result,
        None => return Err(ValidationError::UnitNotFound { unit_id: *unit_id }),
    };

    if unit.team.0 != team {
        return Err(ValidationError::UnitNotOwned {
            unit_id: *unit_id,
            agent_team: team,
        });
    }

    if alive_opt.is_none() {
        return Err(ValidationError::UnitDead { unit_id: *unit_id });
    }

    // Verify it's a worker
    if unit.unit_type != UnitType::Worker {
        return Err(ValidationError::NotAWorker { unit_id: *unit_id });
    }

    // 2. Parse building type string
    let building_type = match building_type_str {
        "TownHall" => BuildingType::TownHall,
        "Barracks" => BuildingType::Barracks,
        "Armory" => BuildingType::Armory,
        "TechLab" => BuildingType::TechLab,
        "Refinery" => BuildingType::Refinery,
        "Turret" => BuildingType::Turret,
        "SupplyDepot" => BuildingType::SupplyDepot,
        "Watchtower" => BuildingType::Watchtower,
        _ => return Err(ValidationError::InvalidBuildingType {
            received: building_type_str.to_string(),
        }),
    };

    // 3. Check tech prerequisite
    if let Some(required) = building_type.prerequisite() {
        let mut building_query = world.query::<&Building>();
        let has_prereq = building_query
            .iter(world)
            .any(|b| b.team.0 == team && b.building_type == required);

        if !has_prereq {
            return Err(ValidationError::PrerequisiteNotMet {
                building: building_type_str.to_string(),
                requires: required.balance_key().to_string(),
            });
        }
    }

    // 4. Check resources
    let building_config = balance.buildings.get(building_type.balance_key())
        .ok_or_else(|| ValidationError::InvalidBuildingType {
            received: building_type_str.to_string(),
        })?;

    let minerals = team_resources.get_minerals(team);
    let gas = team_resources.get_gas(team);

    if minerals < building_config.cost.minerals as i32 {
        return Err(ValidationError::InsufficientMinerals {
            have: minerals,
            need: building_config.cost.minerals,
        });
    }

    if gas < building_config.cost.gas as i32 {
        return Err(ValidationError::InsufficientGas {
            have: gas,
            need: building_config.cost.gas,
        });
    }

    // 5. Footprint fits within map bounds
    let footprint_width = building_config.stats.footprint.0 as usize;
    let footprint_height = building_config.stats.footprint.1 as usize;

    let top_left_x = pos_x as usize;
    let top_left_y = pos_y as usize;

    if top_left_x + footprint_width > map.width || top_left_y + footprint_height > map.height {
        return Err(ValidationError::InvalidPlacement {
            reason: format!(
                "Building footprint ({}x{}) at ({}, {}) exceeds map bounds",
                footprint_width, footprint_height, pos_x, pos_y
            ),
        });
    }

    // 6. All footprint cells are walkable (no overlap)
    for dy in 0..footprint_height {
        for dx in 0..footprint_width {
            let cell_x = top_left_x + dx;
            let cell_y = top_left_y + dy;
            if !map.is_walkable(cell_x, cell_y) {
                return Err(ValidationError::InvalidPlacement {
                    reason: format!(
                        "Cell ({}, {}) is not walkable (occupied or impassable)",
                        cell_x, cell_y
                    ),
                });
            }
        }
    }

    // 7. Special case: Refinery must be on GasGeyser
    // For now, we skip this check since GasGeyser component isn't defined yet
    // This will be implemented when resource nodes are added
    if building_type == BuildingType::Refinery {
        // TODO: Check for GasGeyser at position when resource node system is implemented
    }

    Ok(())
}

/// Validate a Produce action with full checks
pub fn validate_produce_action(
    building_id: u16,
    unit_type_str: &str,
    team: u8,
    world: &mut World,
    balance: &BalanceConfig,
    team_resources: &TeamResources,
) -> Result<(), ValidationError> {
    use crate::components::building::{ProductionQueue, ConstructionState};

    // 1. Find building by BuildingId
    let mut building_query = world.query::<(&Building, Option<&ConstructionState>, Option<&ProductionQueue>)>();
    let building_result = building_query
        .iter(world)
        .find(|(b, _, _)| b.id.0 == building_id);

    let (building, construction_state, production_queue) = match building_result {
        Some(result) => result,
        None => return Err(ValidationError::BuildingNotFound { building_id }),
    };

    // 2. Check ownership
    if building.team.0 != team {
        return Err(ValidationError::BuildingNotOwned {
            building_id,
            agent_team: team,
        });
    }

    // 3. Check building is completed (no ConstructionState)
    if construction_state.is_some() {
        return Err(ValidationError::NotUnderConstruction { building_id });
    }

    // 4. Check building can produce
    if !building.building_type.can_produce() {
        return Err(ValidationError::InvalidPlacement {
            reason: format!("Building type {:?} cannot produce units", building.building_type),
        });
    }

    // 5. Check queue not full (< 5)
    if let Some(queue) = production_queue {
        if queue.queue.len() >= 5 {
            return Err(ValidationError::QueueFull { building_id });
        }
    }

    // 6. Get building config from balance
    let building_config = balance.buildings.get(building.building_type.balance_key())
        .ok_or_else(|| ValidationError::InvalidPlacement {
            reason: format!("Unknown building type {:?}", building.building_type),
        })?;

    // Check if this building can produce the requested unit type
    if !building_config.stats.produces.contains(&unit_type_str.to_string()) {
        return Err(ValidationError::InvalidPlacement {
            reason: format!("{} cannot produce {}", building.building_type.balance_key(), unit_type_str),
        });
    }

    // 7. Check resources
    let (cost_minerals, cost_gas, cost_supply) = if unit_type_str == "Worker" {
        (balance.worker.cost.minerals, balance.worker.cost.gas, balance.worker.cost.supply)
    } else {
        let unit_config = balance.units.get(unit_type_str).ok_or_else(|| {
            ValidationError::InvalidPlacement {
                reason: format!("Unknown unit type: {}", unit_type_str),
            }
        })?;
        (unit_config.cost.minerals, unit_config.cost.gas, unit_config.cost.supply)
    };

    let minerals = team_resources.get_minerals(team);
    let gas = team_resources.get_gas(team);

    if minerals < cost_minerals as i32 {
        return Err(ValidationError::InsufficientMinerals {
            have: minerals,
            need: cost_minerals,
        });
    }

    if gas < cost_gas as i32 {
        return Err(ValidationError::InsufficientGas {
            have: gas,
            need: cost_gas,
        });
    }

    // 8. Check supply
    if !team_resources.has_supply(team, cost_supply) {
        return Err(ValidationError::InsufficientSupply {
            used: team_resources.supply_used[team as usize],
            cap: team_resources.supply_cap[team as usize],
            need: cost_supply,
        });
    }

    Ok(())
}

/// Validate a CancelBuild action
/// On success, handles: refund 75% resources, set worker to Idle, deregister footprint, despawn building
pub fn validate_cancel_build(
    building_id: u16,
    team: u8,
    world: &mut World,
    balance: &BalanceConfig,
    team_resources: &mut TeamResources,
    map: &mut GameMap,
    events: &mut crate::resources::events::EventLog,
) -> Result<(), ValidationError> {
    use crate::components::building::ConstructionState;
    use crate::components::economy::HarvestState;
    use bevy_ecs::prelude::Entity;

    // 1. Find building by BuildingId and extract needed data
    let (building_entity, building_type, building_team, position, footprint, constructor, building_id_val) = {
        let mut building_query = world.query::<(Entity, &Building, Option<&ConstructionState>)>();
        let building_result = building_query
            .iter(world)
            .find(|(_, b, _)| b.id.0 == building_id);

        let (entity, building, construction_state) = match building_result {
            Some(result) => result,
            None => return Err(ValidationError::BuildingNotFound { building_id }),
        };

        // 2. Check ownership
        if building.team.0 != team {
            return Err(ValidationError::BuildingNotOwned {
                building_id,
                agent_team: team,
            });
        }

        // 3. Check building IS under construction
        let construction = construction_state.ok_or(ValidationError::NotUnderConstruction { building_id })?;

        // Extract all data we need (copy/clone what we need)
        (
            entity,
            building.building_type,
            building.team,
            building.position,
            building.footprint,
            construction.constructor,
            building.id.0,
        )
    }; // Drop the query here

    // 4. Refund 75% of resources
    let building_config = balance.buildings.get(building_type.balance_key()).ok_or_else(|| {
        ValidationError::InvalidBuildingType {
            received: format!("{:?}", building_type),
        }
    })?;

    let refund_minerals = (building_config.cost.minerals * 3) / 4;
    let refund_gas = (building_config.cost.gas * 3) / 4;

    team_resources.add_minerals(team, refund_minerals);
    team_resources.add_gas(team, refund_gas);

    // 5. Set worker to Idle
    let mut worker_query = world.query::<&mut HarvestState>();
    if let Ok(mut worker_state) = worker_query.get_mut(world, constructor) {
        *worker_state = HarvestState::Idle;
    }

    // 6. Deregister footprint from map
    map.deregister_building(
        position.0,
        position.1,
        footprint.0,
        footprint.1,
    );

    // 7. Emit BuildingDestroyed event
    events.emit(crate::types::event::GameEvent::BuildingDestroyed {
        building_id: building_id_val,
        building_type: format!("{:?}", building_type),
        team: building_team.0,
        position: (position.0 as u16, position.1 as u16),
    });

    // 8. Despawn building entity
    world.entity_mut(building_entity).despawn();

    Ok(())
}

/// Validate a CancelProduction action
pub fn validate_cancel_production(
    building_id: u16,
    queue_index: u16,
    team: u8,
    world: &mut World,
) -> Result<(), ValidationError> {
    use crate::components::building::ProductionQueue;

    // 1. Find building by BuildingId
    let mut building_query = world.query::<(&Building, Option<&ProductionQueue>)>();
    let building_result = building_query
        .iter(world)
        .find(|(b, _)| b.id.0 == building_id);

    let (building, production_queue) = match building_result {
        Some(result) => result,
        None => return Err(ValidationError::BuildingNotFound { building_id }),
    };

    // 2. Check ownership
    if building.team.0 != team {
        return Err(ValidationError::BuildingNotOwned {
            building_id,
            agent_team: team,
        });
    }

    // 3. Check building has production queue
    let queue = production_queue.ok_or_else(|| ValidationError::InvalidPlacement {
        reason: format!("Building {} cannot produce units", building_id),
    })?;

    // 4. Check queue index is valid
    // queue_index 0 = currently producing (if current_timer is Some)
    // queue_index 1-4 = queued items
    let total_items = queue.queue.len();

    if queue_index == 0 {
        // Cancel currently producing item
        if queue.current_timer.is_none() || total_items == 0 {
            return Err(ValidationError::InvalidPlacement {
                reason: format!("Building {} is not currently producing anything", building_id),
            });
        }
    } else {
        // Cancel queued item (index 1 = queue[0], index 2 = queue[1], etc.)
        // But if current_timer is Some, queue[0] is being produced
        let queue_slot = if queue.current_timer.is_some() {
            queue_index as usize  // queue_index 1 = queue[0], 2 = queue[1], etc.
        } else {
            (queue_index - 1) as usize  // queue_index 1 = queue[0], 2 = queue[1], etc.
        };

        if queue_slot >= total_items {
            return Err(ValidationError::InvalidPlacement {
                reason: format!("Building {} queue index {} is out of bounds", building_id, queue_index),
            });
        }
    }

    Ok(())
}

/// Validate a SetRallyPoint action
pub fn validate_set_rally_point(
    building_id: u16,
    target_x: u16,
    target_y: u16,
    team: u8,
    world: &mut World,
    map: &GameMap,
) -> Result<(), ValidationError> {
    use crate::components::building::ConstructionState;

    // 1. Find building by BuildingId
    let mut building_query = world.query::<(&Building, Option<&ConstructionState>)>();
    let building_result = building_query
        .iter(world)
        .find(|(b, _)| b.id.0 == building_id);

    let (building, construction_state) = match building_result {
        Some(result) => result,
        None => return Err(ValidationError::BuildingNotFound { building_id }),
    };

    // 2. Check ownership
    if building.team.0 != team {
        return Err(ValidationError::BuildingNotOwned {
            building_id,
            agent_team: team,
        });
    }

    // 3. Check building is completed (no ConstructionState)
    if construction_state.is_some() {
        return Err(ValidationError::NotUnderConstruction { building_id });
    }

    // 4. Check building can produce (only production buildings should have rally points)
    if !building.building_type.can_produce() {
        return Err(ValidationError::InvalidPlacement {
            reason: format!("Building type {:?} cannot produce units and cannot have rally points", building.building_type),
        });
    }

    // 5. Check target is within map bounds
    if target_x >= map.width as u16 || target_y >= map.height as u16 {
        return Err(ValidationError::TargetOutOfBounds {
            x: target_x,
            y: target_y,
            map_width: map.width as u16,
            map_height: map.height as u16,
        });
    }

    // NOTE: Do NOT require target to be walkable — rally point can be set anywhere on map
    // (units will pathfind as close as possible)

    Ok(())
}

/// Validate a Research action
pub fn validate_research_action(
    building_id: u16,
    upgrade_type_str: &str,
    team: u8,
    world: &mut World,
    balance: &BalanceConfig,
    team_resources: &TeamResources,
) -> Result<(), ValidationError> {
    use crate::components::building::ConstructionState;
    use crate::resources::upgrades::{UpgradeType, UpgradeState, TeamUpgrades};

    // 1. Find building by BuildingId
    let mut building_query = world.query::<(&Building, Option<&ConstructionState>, Option<&UpgradeState>)>();
    let building_result = building_query
        .iter(world)
        .find(|(b, _, _)| b.id.0 == building_id);

    let (building, construction_state, upgrade_state) = match building_result {
        Some(result) => result,
        None => return Err(ValidationError::BuildingNotFound { building_id }),
    };

    // 2. Check ownership
    if building.team.0 != team {
        return Err(ValidationError::BuildingNotOwned {
            building_id,
            agent_team: team,
        });
    }

    // 3. Check building is completed (no ConstructionState)
    if construction_state.is_some() {
        return Err(ValidationError::NotUnderConstruction { building_id });
    }

    // 4. Check building does NOT already have UpgradeState (one upgrade at a time — UPGR-04)
    if upgrade_state.is_some() {
        return Err(ValidationError::UpgradeInProgress { building_id });
    }

    // 5. Parse UpgradeType from string
    let upgrade_type = UpgradeType::from_str(upgrade_type_str)
        .ok_or_else(|| ValidationError::InvalidUpgradeType {
            received: upgrade_type_str.to_string(),
        })?;

    // 6. Check UpgradeType is valid for this building type (Armory for weapon/armor, TechLab for abilities)
    if !upgrade_type.is_valid_for_building(building.building_type) {
        return Err(ValidationError::UpgradeNotAvailable {
            upgrade: upgrade_type_str.to_string(),
            reason: format!(
                "Building type {:?} cannot research this upgrade",
                building.building_type
            ),
        });
    }

    // 7. Check TeamUpgrades.can_research (sequential ordering — UPGR-03, not already researched)
    let team_upgrades = world.resource::<TeamUpgrades>();
    if !team_upgrades.can_research(team, upgrade_type) {
        return Err(ValidationError::UpgradeNotAvailable {
            upgrade: upgrade_type_str.to_string(),
            reason: "prerequisite not met or already researched".to_string(),
        });
    }

    // 8. Get upgrade costs from balance config
    let (cost_minerals, cost_gas) = match upgrade_type {
        UpgradeType::WeaponLv1 => {
            let config = &balance.upgrades.weapon[0];
            (config.minerals, config.gas)
        }
        UpgradeType::WeaponLv2 => {
            let config = &balance.upgrades.weapon[1];
            (config.minerals, config.gas)
        }
        UpgradeType::WeaponLv3 => {
            let config = &balance.upgrades.weapon[2];
            (config.minerals, config.gas)
        }
        UpgradeType::ArmorLv1 => {
            let config = &balance.upgrades.armor[0];
            (config.minerals, config.gas)
        }
        UpgradeType::ArmorLv2 => {
            let config = &balance.upgrades.armor[1];
            (config.minerals, config.gas)
        }
        UpgradeType::ArmorLv3 => {
            let config = &balance.upgrades.armor[2];
            (config.minerals, config.gas)
        }
        UpgradeType::StimPack => {
            let config = balance.upgrades.abilities.get("StimPack").ok_or_else(|| {
                ValidationError::InvalidUpgradeType {
                    received: upgrade_type_str.to_string(),
                }
            })?;
            (config.minerals, config.gas)
        }
        UpgradeType::SiegeMode => {
            let config = balance.upgrades.abilities.get("SiegeMode").ok_or_else(|| {
                ValidationError::InvalidUpgradeType {
                    received: upgrade_type_str.to_string(),
                }
            })?;
            (config.minerals, config.gas)
        }
        UpgradeType::Cloak => {
            let config = balance.upgrades.abilities.get("Cloak").ok_or_else(|| {
                ValidationError::InvalidUpgradeType {
                    received: upgrade_type_str.to_string(),
                }
            })?;
            (config.minerals, config.gas)
        }
    };

    // 9. Check team has sufficient minerals and gas
    let minerals = team_resources.get_minerals(team);
    let gas = team_resources.get_gas(team);

    if minerals < cost_minerals as i32 {
        return Err(ValidationError::InsufficientMinerals {
            have: minerals,
            need: cost_minerals,
        });
    }

    if gas < cost_gas as i32 {
        return Err(ValidationError::InsufficientGas {
            have: gas,
            need: cost_gas,
        });
    }

    Ok(())
}

/// Validate a Gather action (worker harvests specific resource)
pub fn validate_gather_action(
    unit_id: &UnitId,
    resource_type: &str,
    target_x: u16,
    target_y: u16,
    team: u8,
    world: &mut World,
    map: &GameMap,
) -> Result<(), ValidationError> {
    // 1. Verify unit exists, owned, alive
    let mut query = world.query::<(&Unit, Option<&Alive>)>();
    let unit_result = query.iter(world).find(|(unit, _)| unit.id == *unit_id);
    let (unit, alive_opt) = match unit_result {
        Some(result) => result,
        None => return Err(ValidationError::UnitNotFound { unit_id: *unit_id }),
    };
    if unit.team.0 != team {
        return Err(ValidationError::UnitNotOwned { unit_id: *unit_id, agent_team: team });
    }
    if alive_opt.is_none() {
        return Err(ValidationError::UnitDead { unit_id: *unit_id });
    }

    // 2. Verify it's a worker
    if unit.unit_type != UnitType::Worker {
        return Err(ValidationError::NotAWorker { unit_id: *unit_id });
    }

    // 3. Validate resource_type
    if resource_type != "minerals" && resource_type != "gas" {
        return Err(ValidationError::InvalidResourceType {
            received: resource_type.to_string(),
        });
    }

    // 4. Validate target within map bounds
    if target_x >= map.width as u16 || target_y >= map.height as u16 {
        return Err(ValidationError::TargetOutOfBounds {
            x: target_x,
            y: target_y,
            map_width: map.width as u16,
            map_height: map.height as u16,
        });
    }

    // 5. Validate resource exists at or near target position
    // For minerals: check MineralPatch components
    // For gas: check GasGeyser components
    if resource_type == "minerals" {
        use crate::components::economy::MineralPatch;
        use crate::math::position::FixedPos;
        let mut mp_query = world.query::<(&MineralPatch, &FixedPos)>();
        let has_mineral = mp_query.iter(world).any(|(patch, pos)| {
            let px = pos.x.to_num::<i32>().max(0) as u16;
            let py = pos.y.to_num::<i32>().max(0) as u16;
            px == target_x && py == target_y && !patch.depleted
        });
        if !has_mineral {
            return Err(ValidationError::NoResourceAtPosition {
                resource_type: resource_type.to_string(),
                x: target_x,
                y: target_y,
            });
        }
    } else {
        // gas
        use crate::components::economy::GasGeyser;
        use crate::math::position::FixedPos;
        let mut gg_query = world.query::<(&GasGeyser, &FixedPos)>();
        let has_gas = gg_query.iter(world).any(|(geyser, pos)| {
            let px = pos.x.to_num::<i32>().max(0) as u16;
            let py = pos.y.to_num::<i32>().max(0) as u16;
            px == target_x && py == target_y && geyser.refinery_built
        });
        if !has_gas {
            return Err(ValidationError::NoResourceAtPosition {
                resource_type: resource_type.to_string(),
                x: target_x,
                y: target_y,
            });
        }
    }

    Ok(())
}

/// Validate an AttackBuilding action (unit attacks enemy building)
pub fn validate_attack_building_action(
    unit_id: &UnitId,
    building_id: u16,
    team: u8,
    world: &mut World,
) -> Result<(), ValidationError> {
    // 1. Verify unit exists, owned, alive
    let mut query = world.query::<(&Unit, Option<&Alive>)>();
    let unit_result = query.iter(world).find(|(unit, _)| unit.id == *unit_id);
    let (unit, alive_opt) = match unit_result {
        Some(result) => result,
        None => return Err(ValidationError::UnitNotFound { unit_id: *unit_id }),
    };
    if unit.team.0 != team {
        return Err(ValidationError::UnitNotOwned { unit_id: *unit_id, agent_team: team });
    }
    if alive_opt.is_none() {
        return Err(ValidationError::UnitDead { unit_id: *unit_id });
    }

    // 2. Find target building
    let mut building_query = world.query::<&Building>();
    let building_result = building_query.iter(world).find(|b| b.id.0 == building_id);
    let building = match building_result {
        Some(b) => b,
        None => return Err(ValidationError::TargetBuildingNotFound { building_id }),
    };

    // 3. Verify building is enemy
    if building.team.0 == team {
        return Err(ValidationError::TargetBuildingNotEnemy { building_id, agent_team: team });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::position::FixedPos;
    use crate::types::ids::{TeamId, UnitId};

    fn create_test_world() -> World {
        let mut world = World::new();

        // Add GameMap resource (needed for bounds checking)
        world.insert_resource(GameMap::new(64, 64));

        let mut commands = world.commands();

        // Spawn units for both teams
        let _e1 = spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        let _e2 = spawn_unit(
            &mut commands,
            UnitType::Marine,
            UnitId::new(0, 1),
            TeamId::new(0),
            FixedPos::new(15, 15),
        );
        let _e3 = spawn_unit(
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
            ValidationError::InsufficientMinerals { have: 50, need: 100 },
            ValidationError::InsufficientGas { have: 0, need: 50 },
            ValidationError::InvalidBuildingType { received: "Castle".to_string() },
            ValidationError::PrerequisiteNotMet { building: "Armory".to_string(), requires: "Barracks".to_string() },
            ValidationError::InvalidPlacement { reason: "occupied".to_string() },
            ValidationError::NotAWorker { unit_id: UnitId::new(0, 0) },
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

    #[test]
    fn test_validate_build_action_valid_placement() {
        use crate::components::building::{Building, BuildingType};
        use crate::components::unit::spawn_unit;
        use crate::math::position::FixedPos;
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let map = GameMap::new(64, 64);
        let mut resources = TeamResources::default();

        // Give team 0 enough resources for Barracks (150 minerals, 0 gas)
        resources.add_minerals(0, 50); // Start with 100, add 50 = 150

        // Spawn a worker for team 0
        let mut commands = world.commands();
        let _e = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn a TownHall for prerequisite
        let town_hall = world.spawn(Building {
            id: crate::types::ids::BuildingId::new(0),
            building_type: BuildingType::TownHall,
            team: TeamId::new(0),
            position: (5, 5),
            footprint: (3, 3),
            vision_radius: 8,
        }).id();
        world.flush();

        // Valid build action should succeed
        let result = validate_build_action(
            &UnitId::new(0, 0),
            "Barracks",
            20,
            20,
            0,
            &mut world,
            &map,
            &balance,
            &resources,
        );

        assert!(result.is_ok(), "Valid build placement should succeed");
    }

    #[test]
    fn test_validate_build_action_out_of_bounds() {
        use crate::components::building::{Building, BuildingType};
        use crate::components::unit::spawn_unit;
        use crate::math::position::FixedPos;
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let map = GameMap::new(64, 64);
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 50);

        let mut commands = world.commands();
        let _e = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn TownHall for prerequisite
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(0),
            building_type: BuildingType::TownHall,
            team: TeamId::new(0),
            position: (5, 5),
            footprint: (3, 3),
            vision_radius: 8,
        });
        world.flush();

        // Try to build at position that would go out of bounds (Barracks is 3x2)
        let result = validate_build_action(
            &UnitId::new(0, 0),
            "Barracks",
            63,  // 63 + 3 = 66 > 64
            62,
            0,
            &mut world,
            &map,
            &balance,
            &resources,
        );

        assert!(result.is_err(), "Out of bounds placement should fail");
        match result.unwrap_err() {
            ValidationError::InvalidPlacement { reason } => {
                assert!(reason.contains("exceeds map bounds"));
            }
            _ => panic!("Expected InvalidPlacement error"),
        }
    }

    #[test]
    fn test_validate_build_action_insufficient_minerals() {
        use crate::components::building::{Building, BuildingType};
        use crate::components::unit::spawn_unit;
        use crate::math::position::FixedPos;
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let map = GameMap::new(64, 64);
        let resources = TeamResources::default(); // Start with only 100 minerals

        let mut commands = world.commands();
        let _e = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn TownHall for prerequisite
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(0),
            building_type: BuildingType::TownHall,
            team: TeamId::new(0),
            position: (5, 5),
            footprint: (3, 3),
            vision_radius: 8,
        });
        world.flush();

        // Try to build Barracks (costs 150 minerals)
        let result = validate_build_action(
            &UnitId::new(0, 0),
            "Barracks",
            20,
            20,
            0,
            &mut world,
            &map,
            &balance,
            &resources,
        );

        assert!(result.is_err(), "Insufficient minerals should fail");
        match result.unwrap_err() {
            ValidationError::InsufficientMinerals { have, need } => {
                assert_eq!(have, 100);
                assert_eq!(need, 150);
            }
            _ => panic!("Expected InsufficientMinerals error"),
        }
    }

    #[test]
    fn test_validate_build_action_prerequisite_missing() {
        use crate::components::unit::spawn_unit;
        use crate::math::position::FixedPos;
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let map = GameMap::new(64, 64);
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 50); // Enough minerals

        let mut commands = world.commands();
        let _e = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Try to build Barracks without TownHall
        let result = validate_build_action(
            &UnitId::new(0, 0),
            "Barracks",
            20,
            20,
            0,
            &mut world,
            &map,
            &balance,
            &resources,
        );

        assert!(result.is_err(), "Missing prerequisite should fail");
        match result.unwrap_err() {
            ValidationError::PrerequisiteNotMet { building, requires } => {
                assert_eq!(building, "Barracks");
                assert_eq!(requires, "TownHall");
            }
            _ => panic!("Expected PrerequisiteNotMet error"),
        }
    }

    #[test]
    fn test_validate_build_action_not_a_worker() {
        use crate::components::unit::spawn_unit;
        use crate::math::position::FixedPos;
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let map = GameMap::new(64, 64);
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 50);

        let mut commands = world.commands();
        // Spawn a Tank, not a Worker
        let _e = spawn_unit(
            &mut commands,
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Try to build with non-worker unit
        let result = validate_build_action(
            &UnitId::new(0, 0),
            "Barracks",
            20,
            20,
            0,
            &mut world,
            &map,
            &balance,
            &resources,
        );

        assert!(result.is_err(), "Non-worker unit should not be able to build");
        match result.unwrap_err() {
            ValidationError::NotAWorker { unit_id } => {
                assert_eq!(unit_id, UnitId::new(0, 0));
            }
            _ => panic!("Expected NotAWorker error"),
        }
    }

    #[test]
    fn test_validate_build_action_overlapping_obstacle() {
        use crate::components::building::{Building, BuildingType};
        use crate::components::unit::spawn_unit;
        use crate::math::position::FixedPos;
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let mut map = GameMap::new(64, 64);
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 50);

        // Block a cell in the footprint
        map.set_obstacle(21, 21);

        let mut commands = world.commands();
        let _e = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn TownHall for prerequisite
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(0),
            building_type: BuildingType::TownHall,
            team: TeamId::new(0),
            position: (5, 5),
            footprint: (3, 3),
            vision_radius: 8,
        });
        world.flush();

        // Try to build Barracks (3x2) at position that overlaps obstacle at (21, 21)
        let result = validate_build_action(
            &UnitId::new(0, 0),
            "Barracks",
            20,
            20,
            0,
            &mut world,
            &map,
            &balance,
            &resources,
        );

        assert!(result.is_err(), "Overlapping obstacle should fail");
        match result.unwrap_err() {
            ValidationError::InvalidPlacement { reason } => {
                assert!(reason.contains("not walkable"));
            }
            _ => panic!("Expected InvalidPlacement error"),
        }
    }

    #[test]
    fn test_validate_produce_action_correct_building_mapping() {
        use crate::components::building::{Building, BuildingType, ProductionQueue};
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 500);  // Plenty of resources
        resources.add_gas(0, 500);

        // Spawn a Barracks for team 0
        world.spawn((
            Building {
                id: crate::types::ids::BuildingId::new(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec![],
                current_timer: None,
            },
        ));
        world.flush();

        // Test Marine at Barracks (should succeed)
        let result = validate_produce_action(0, "Marine", 0, &mut world, &balance, &resources);
        assert!(result.is_ok(), "Barracks should produce Marine");

        // Test Scout at Barracks (should succeed)
        let result = validate_produce_action(0, "Scout", 0, &mut world, &balance, &resources);
        assert!(result.is_ok(), "Barracks should produce Scout");

        // Test Tank at Barracks (should fail - Armory only)
        let result = validate_produce_action(0, "Tank", 0, &mut world, &balance, &resources);
        assert!(result.is_err(), "Barracks should NOT produce Tank");
        match result.unwrap_err() {
            ValidationError::InvalidPlacement { reason } => {
                assert!(reason.contains("cannot produce Tank"));
            }
            _ => panic!("Expected InvalidPlacement error"),
        }

        // Test Disruptor at Barracks (should fail - TechLab only)
        let result = validate_produce_action(0, "Disruptor", 0, &mut world, &balance, &resources);
        assert!(result.is_err(), "Barracks should NOT produce Disruptor");
    }

    #[test]
    fn test_validate_produce_action_supply_check() {
        use crate::components::building::{Building, BuildingType, ProductionQueue};
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let mut resources = TeamResources::new(500, 500, 0, 10);  // 10 supply cap
        resources.supply_used[0] = 9;  // 9/10 used

        // Spawn a Barracks
        world.spawn((
            Building {
                id: crate::types::ids::BuildingId::new(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec![],
                current_timer: None,
            },
        ));
        world.flush();

        // Test Marine (costs 1 supply) - should succeed (9 + 1 = 10)
        let result = validate_produce_action(0, "Marine", 0, &mut world, &balance, &resources);
        assert!(result.is_ok(), "Should be able to produce Marine with 1 supply remaining");

        // Test Marauder (costs 2 supply) - should fail (9 + 2 = 11 > 10)
        let result = validate_produce_action(0, "Marauder", 0, &mut world, &balance, &resources);
        assert!(result.is_err(), "Should NOT be able to produce Marauder (needs 2 supply)");
        match result.unwrap_err() {
            ValidationError::InsufficientSupply { used, cap, need } => {
                assert_eq!(used, 9);
                assert_eq!(cap, 10);
                assert_eq!(need, 2);
            }
            _ => panic!("Expected InsufficientSupply error"),
        }
    }

    #[test]
    fn test_set_rally_point_valid() {
        use crate::components::building::{Building, BuildingType, ProductionQueue};
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let map = GameMap::new(64, 64);

        // Spawn a completed Barracks (production building)
        world.spawn((
            Building {
                id: crate::types::ids::BuildingId::new(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec![],
                current_timer: None,
            },
        ));
        world.flush();

        // Valid rally point should succeed
        let result = validate_set_rally_point(0, 30, 30, 0, &mut world, &map);
        assert!(result.is_ok(), "Valid rally point should succeed");
    }

    #[test]
    fn test_set_rally_point_non_production_building() {
        use crate::components::building::{Building, BuildingType};
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let map = GameMap::new(64, 64);

        // Spawn a completed Turret (non-production building)
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(0),
            building_type: BuildingType::Turret,
            team: TeamId::new(0),
            position: (10, 10),
            footprint: (2, 2),
            vision_radius: 10,
        });
        world.flush();

        // Try to set rally point on Turret (should fail)
        let result = validate_set_rally_point(0, 30, 30, 0, &mut world, &map);
        assert!(result.is_err(), "Rally point on non-production building should fail");
        match result.unwrap_err() {
            ValidationError::InvalidPlacement { reason } => {
                assert!(reason.contains("cannot produce units"));
            }
            _ => panic!("Expected InvalidPlacement error"),
        }
    }

    #[test]
    fn test_set_rally_point_out_of_bounds() {
        use crate::components::building::{Building, BuildingType, ProductionQueue};
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let map = GameMap::new(64, 64);

        // Spawn a completed Barracks
        world.spawn((
            Building {
                id: crate::types::ids::BuildingId::new(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 2),
                vision_radius: 5,
            },
            ProductionQueue {
                queue: vec![],
                current_timer: None,
            },
        ));
        world.flush();

        // Try to set rally point out of bounds
        let result = validate_set_rally_point(0, 99, 99, 0, &mut world, &map);
        assert!(result.is_err(), "Out of bounds rally point should fail");
        match result.unwrap_err() {
            ValidationError::TargetOutOfBounds { x, y, map_width, map_height } => {
                assert_eq!(x, 99);
                assert_eq!(y, 99);
                assert_eq!(map_width, 64);
                assert_eq!(map_height, 64);
            }
            _ => panic!("Expected TargetOutOfBounds error"),
        }
    }

    #[test]
    fn test_validate_research_action_valid() {
        use crate::components::building::{Building, BuildingType};
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::upgrades::TeamUpgrades;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 500);
        resources.add_gas(0, 500);

        // Insert TeamUpgrades resource
        world.insert_resource(TeamUpgrades::default());

        // Spawn a completed Armory
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(10),
            building_type: BuildingType::Armory,
            team: TeamId::new(0),
            position: (20, 20),
            footprint: (3, 3),
            vision_radius: 5,
        });
        world.flush();

        // Valid research should succeed
        let result = super::validate_research_action(10, "WeaponLv1", 0, &mut world, &balance, &resources);
        assert!(result.is_ok(), "Valid research action should succeed");
    }

    #[test]
    fn test_validate_research_already_in_progress() {
        use crate::components::building::{Building, BuildingType};
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::upgrades::{TeamUpgrades, UpgradeState, UpgradeType};

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 500);
        resources.add_gas(0, 500);

        world.insert_resource(TeamUpgrades::default());

        // Spawn a completed Armory with UpgradeState
        world.spawn((
            Building {
                id: crate::types::ids::BuildingId::new(10),
                building_type: BuildingType::Armory,
                team: TeamId::new(0),
                position: (20, 20),
                footprint: (3, 3),
                vision_radius: 5,
            },
            UpgradeState {
                upgrade_type: UpgradeType::WeaponLv1,
                ticks_remaining: 50,
            },
        ));
        world.flush();

        // Try to research another upgrade while one is in progress
        let result = super::validate_research_action(10, "ArmorLv1", 0, &mut world, &balance, &resources);
        assert!(result.is_err(), "Should not be able to research when upgrade in progress");
        match result.unwrap_err() {
            ValidationError::UpgradeInProgress { building_id } => {
                assert_eq!(building_id, 10);
            }
            _ => panic!("Expected UpgradeInProgress error"),
        }
    }

    #[test]
    fn test_validate_research_wrong_building() {
        use crate::components::building::{Building, BuildingType};
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::upgrades::TeamUpgrades;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 500);
        resources.add_gas(0, 500);

        world.insert_resource(TeamUpgrades::default());

        // Spawn a completed TechLab
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(10),
            building_type: BuildingType::TechLab,
            team: TeamId::new(0),
            position: (20, 20),
            footprint: (3, 3),
            vision_radius: 5,
        });
        world.flush();

        // Try to research weapon upgrade at TechLab (should be Armory only)
        let result = super::validate_research_action(10, "WeaponLv1", 0, &mut world, &balance, &resources);
        assert!(result.is_err(), "Weapon upgrade should fail at TechLab");
        match result.unwrap_err() {
            ValidationError::UpgradeNotAvailable { upgrade, reason } => {
                assert_eq!(upgrade, "WeaponLv1");
                assert!(reason.contains("cannot research"));
            }
            _ => panic!("Expected UpgradeNotAvailable error"),
        }
    }

    #[test]
    fn test_validate_research_sequential_ordering() {
        use crate::components::building::{Building, BuildingType};
        use crate::resources::balance::BalanceConfig;
        use crate::resources::economy::TeamResources;
        use crate::resources::upgrades::TeamUpgrades;

        let mut world = World::new();
        let balance = BalanceConfig::load();
        let mut resources = TeamResources::default();
        resources.add_minerals(0, 500);
        resources.add_gas(0, 500);

        world.insert_resource(TeamUpgrades::default());

        // Spawn a completed Armory
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(10),
            building_type: BuildingType::Armory,
            team: TeamId::new(0),
            position: (20, 20),
            footprint: (3, 3),
            vision_radius: 5,
        });
        world.flush();

        // Try to research WeaponLv2 without Lv1
        let result = super::validate_research_action(10, "WeaponLv2", 0, &mut world, &balance, &resources);
        assert!(result.is_err(), "WeaponLv2 should fail without Lv1");
        match result.unwrap_err() {
            ValidationError::UpgradeNotAvailable { upgrade, reason } => {
                assert_eq!(upgrade, "WeaponLv2");
                assert!(reason.contains("prerequisite"));
            }
            _ => panic!("Expected UpgradeNotAvailable error"),
        }
    }

    #[test]
    fn test_validate_gather_minerals_valid() {
        use crate::components::economy::MineralPatch;
        use crate::math::position::FixedPos;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let map = GameMap::new(96, 96);

        // Spawn a Worker for team 0
        let mut commands = world.commands();
        let _worker = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn a MineralPatch at (20, 20)
        world.spawn((
            MineralPatch::new(1500, (20, 20)),
            FixedPos::new(20, 20),
        ));
        world.flush();

        // Valid gather should succeed
        let result = super::validate_gather_action(
            &UnitId::new(0, 0),
            "minerals",
            20,
            20,
            0,
            &mut world,
            &map,
        );
        assert!(result.is_ok(), "Valid gather action should succeed");
    }

    #[test]
    fn test_validate_gather_invalid_resource_type() {
        use crate::math::position::FixedPos;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let map = GameMap::new(96, 96);

        // Spawn a Worker for team 0
        let mut commands = world.commands();
        let _worker = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Try to gather invalid resource type
        let result = super::validate_gather_action(
            &UnitId::new(0, 0),
            "gold",
            20,
            20,
            0,
            &mut world,
            &map,
        );
        assert!(result.is_err(), "Invalid resource type should fail");
        match result.unwrap_err() {
            ValidationError::InvalidResourceType { received } => {
                assert_eq!(received, "gold");
            }
            _ => panic!("Expected InvalidResourceType error"),
        }
    }

    #[test]
    fn test_validate_gather_not_a_worker() {
        use crate::math::position::FixedPos;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let map = GameMap::new(96, 96);

        // Spawn a Marine (not a worker) for team 0
        let mut commands = world.commands();
        let _marine = spawn_unit(
            &mut commands,
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Try to gather with non-worker
        let result = super::validate_gather_action(
            &UnitId::new(0, 0),
            "minerals",
            20,
            20,
            0,
            &mut world,
            &map,
        );
        assert!(result.is_err(), "Non-worker should not be able to gather");
        match result.unwrap_err() {
            ValidationError::NotAWorker { unit_id } => {
                assert_eq!(unit_id, UnitId::new(0, 0));
            }
            _ => panic!("Expected NotAWorker error"),
        }
    }

    #[test]
    fn test_validate_gather_no_mineral_at_position() {
        use crate::math::position::FixedPos;
        use crate::resources::map::GameMap;

        let mut world = World::new();
        let map = GameMap::new(96, 96);

        // Spawn a Worker for team 0
        let mut commands = world.commands();
        let _worker = spawn_unit(
            &mut commands,
            UnitType::Worker,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Try to gather from empty position (no mineral patch)
        let result = super::validate_gather_action(
            &UnitId::new(0, 0),
            "minerals",
            20,
            20,
            0,
            &mut world,
            &map,
        );
        assert!(result.is_err(), "Gathering from empty position should fail");
        match result.unwrap_err() {
            ValidationError::NoResourceAtPosition { resource_type, x, y } => {
                assert_eq!(resource_type, "minerals");
                assert_eq!(x, 20);
                assert_eq!(y, 20);
            }
            _ => panic!("Expected NoResourceAtPosition error"),
        }
    }

    #[test]
    fn test_validate_attack_building_valid() {
        use crate::components::building::{Building, BuildingType};
        use crate::math::position::FixedPos;

        let mut world = World::new();

        // Spawn unit for team 0
        let mut commands = world.commands();
        let _unit = spawn_unit(
            &mut commands,
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn enemy building for team 1
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(0),
            building_type: BuildingType::Barracks,
            team: TeamId::new(1),
            position: (20, 20),
            footprint: (3, 2),
            vision_radius: 5,
        });
        world.flush();

        // Valid attack should succeed
        let result = super::validate_attack_building_action(
            &UnitId::new(0, 0),
            0,
            0,
            &mut world,
        );
        assert!(result.is_ok(), "Valid attack building action should succeed");
    }

    #[test]
    fn test_validate_attack_building_own_building() {
        use crate::components::building::{Building, BuildingType};
        use crate::math::position::FixedPos;

        let mut world = World::new();

        // Spawn unit for team 0
        let mut commands = world.commands();
        let _unit = spawn_unit(
            &mut commands,
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Spawn own building for team 0
        world.spawn(Building {
            id: crate::types::ids::BuildingId::new(0),
            building_type: BuildingType::Barracks,
            team: TeamId::new(0),
            position: (20, 20),
            footprint: (3, 2),
            vision_radius: 5,
        });
        world.flush();

        // Attack own building should fail
        let result = super::validate_attack_building_action(
            &UnitId::new(0, 0),
            0,
            0,
            &mut world,
        );
        assert!(result.is_err(), "Attacking own building should fail");
        match result.unwrap_err() {
            ValidationError::TargetBuildingNotEnemy { building_id, agent_team } => {
                assert_eq!(building_id, 0);
                assert_eq!(agent_team, 0);
            }
            _ => panic!("Expected TargetBuildingNotEnemy error"),
        }
    }

    #[test]
    fn test_validate_attack_building_not_found() {
        use crate::math::position::FixedPos;

        let mut world = World::new();

        // Spawn unit for team 0
        let mut commands = world.commands();
        let _unit = spawn_unit(
            &mut commands,
            UnitType::Marine,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );
        world.flush();

        // Try to attack non-existent building
        let result = super::validate_attack_building_action(
            &UnitId::new(0, 0),
            999,
            0,
            &mut world,
        );
        assert!(result.is_err(), "Attacking non-existent building should fail");
        match result.unwrap_err() {
            ValidationError::TargetBuildingNotFound { building_id } => {
                assert_eq!(building_id, 999);
            }
            _ => panic!("Expected TargetBuildingNotFound error"),
        }
    }
}
