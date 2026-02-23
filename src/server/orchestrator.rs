use crate::cli::export::export_replay_to_json_file;
use crate::components::unit::{Alive, HoldPosition, MovementTarget, Unit, Health};
use crate::components::building::{Building, BuildingType, ConstructionState, ProductionQueue};
use crate::components::economy::HarvestState;
use crate::math::position::FixedPos;
use crate::math::combat::Hp;
use crate::replay::ReplayRecorder;
use crate::resources::balance::BalanceConfig;
use crate::resources::economy::TeamResources;
use crate::resources::events::EventLog;
use crate::resources::game_state::{MatchState, WinReason};
use crate::resources::map::GameMap;
use crate::resources::occupancy::OccupancyGrid;
use crate::server::observation::build_observation;
use crate::server::protocol::{ServerMessage, UnitAction, UnitInfo};
use crate::server::validation::validate_action_batch;
use crate::server::websocket::{AppState, MatchAssignment, MatchRequest};
use crate::simulation::tick::Simulation;
use crate::types::ids::{BuildingId, UnitId};
use bevy_ecs::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{interval, timeout};

/// Match orchestrator - bridges async WebSocket layer with sync simulation
pub struct MatchOrchestrator {
    sim: Simulation,
    agents: [(String, mpsc::Sender<ServerMessage>); 2],
    command_rx: mpsc::Receiver<(u8, Vec<UnitAction>)>,
    match_id: String,
    timeout_counts: [u32; 2], // Track consecutive timeouts per team
    tick_delay: Option<Duration>, // None = run as fast as possible (for testing)
    action_timeout_ms: u64, // How long to wait for agent actions each tick
    forfeit_threshold: u32, // Consecutive timeouts before forfeit
    recorder: Option<ReplayRecorder>, // Optional replay recorder
    seed: u64, // Keep seed for recorder
    surrender_rx: mpsc::Receiver<u8>, // Channel for surrender signals from agents
    db_pool: Option<sqlx::SqlitePool>, // Database pool for match result persistence
}

impl MatchOrchestrator {
    /// Create new orchestrator with simulation and agent channels
    pub fn new(
        seed: u64,
        agents: [(String, mpsc::Sender<ServerMessage>); 2],
        command_rx: mpsc::Receiver<(u8, Vec<UnitAction>)>,
        surrender_rx: mpsc::Receiver<u8>,
        db_pool: Option<sqlx::SqlitePool>,
    ) -> Self {
        Self::with_tick_delay(seed, agents, command_rx, surrender_rx, Some(Duration::from_millis(100)), None, 5000, 10, db_pool)
    }

    /// Create orchestrator with custom tick delay (None = no delay, for testing)
    pub fn with_tick_delay(
        seed: u64,
        agents: [(String, mpsc::Sender<ServerMessage>); 2],
        command_rx: mpsc::Receiver<(u8, Vec<UnitAction>)>,
        surrender_rx: mpsc::Receiver<u8>,
        tick_delay: Option<Duration>,
        replay_path: Option<PathBuf>,
        action_timeout_ms: u64,
        forfeit_threshold: u32,
        db_pool: Option<sqlx::SqlitePool>,
    ) -> Self {
        let match_id = uuid::Uuid::new_v4().to_string();
        let sim = Simulation::new_with_setup(seed);

        // Create recorder if replay_path is provided
        let team_names = [agents[0].0.clone(), agents[1].0.clone()];
        let recorder = replay_path.map(|path| ReplayRecorder::new(seed, team_names, Some(path)));

        Self {
            sim,
            agents,
            command_rx,
            match_id,
            timeout_counts: [0, 0],
            tick_delay,
            action_timeout_ms,
            forfeit_threshold,
            recorder,
            seed,
            surrender_rx,
            db_pool,
        }
    }

    /// Run the match orchestration loop
    pub async fn run(mut self) {
        tracing::info!("Match {} starting with seed {}", self.match_id, self.seed);

        // Send MatchStart to both agents
        tracing::debug!("Sending MatchStart");
        self.send_match_start().await;

        // Send initial observation (tick 0 state)
        tracing::debug!("Sending initial observation");
        self.send_observations(0).await;

        // Record tick 0 if recording
        if let Some(ref mut recorder) = self.recorder {
            recorder.record_tick(0, &[], &[], self.sim.world_mut());
        }

        tracing::debug!("Entering tick loop");

        // Create tick interval if delay is set (real-time mode)
        let mut tick_interval = self.tick_delay.map(interval);

        loop {
            // Wait for tick interval in real-time mode, skip in fast mode
            if let Some(ref mut ti) = tick_interval {
                ti.tick().await;
            }

            // Collect commands with timeout (shorter in fast mode)
            let commands = self.collect_commands_with_timeout().await;

            // Check for consecutive timeouts (forfeit after 3)
            if let Some(forfeiting_team) = self.check_timeout_forfeits() {
                self.forfeit_match(forfeiting_team).await;
                break;
            }

            // Check for surrender signals (non-blocking)
            if let Ok(surrendering_team) = self.surrender_rx.try_recv() {
                self.surrender_match(surrendering_team).await;
                break;
            }

            // Extract per-team actions for recording
            let team0_actions = commands.iter()
                .find(|(team, _)| *team == 0)
                .map(|(_, actions)| actions.as_slice())
                .unwrap_or(&[]);
            let team1_actions = commands.iter()
                .find(|(team, _)| *team == 1)
                .map(|(_, actions)| actions.as_slice())
                .unwrap_or(&[]);

            // Apply commands to simulation
            self.apply_commands(&commands);

            // Run simulation tick
            self.sim.tick();

            let current_tick = self.sim.current_tick();

            // Record tick if recording
            if let Some(ref mut recorder) = self.recorder {
                recorder.record_tick(current_tick, team0_actions, team1_actions, self.sim.world_mut());
            }

            // Send observations to both agents
            self.send_observations(current_tick).await;

            // Check if match ended
            if self.sim.is_match_ended() {
                self.send_match_end().await;
                break;
            }
        }

        // Finish recording and save replay file
        if let Some(recorder) = self.recorder.take() {
            match recorder.finish(self.sim.world_mut()) {
                Ok((Some(path), replay_file)) => {
                    tracing::info!("Replay saved to {:?}", path);

                    // Auto-export JSON replay alongside binary
                    let exports_dir = path.parent()
                        .unwrap_or_else(|| std::path::Path::new("."))
                        .join("exports");

                    if let Err(e) = std::fs::create_dir_all(&exports_dir) {
                        tracing::error!("Failed to create exports directory: {}", e);
                    } else {
                        let json_filename = path.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy();
                        let json_path = exports_dir.join(format!("{}.json", json_filename));

                        match export_replay_to_json_file(&replay_file, &json_path) {
                            Ok(()) => {
                                tracing::info!("JSON replay exported to {:?}", json_path);
                            }
                            Err(e) => {
                                tracing::error!("Failed to export JSON replay: {}", e);
                            }
                        }
                    }
                }
                Ok((None, _replay_file)) => {
                    tracing::debug!("Replay recording completed (not saved to disk)");
                }
                Err(e) => {
                    tracing::error!("Failed to save replay: {}", e);
                }
            }
        }

        tracing::info!("Match {} completed", self.match_id);
    }

    /// Send MatchStart message to both agents
    async fn send_match_start(&mut self) {
        // Send lifecycle: running
        let lifecycle_msg = ServerMessage::MatchLifecycle {
            match_id: self.match_id.clone(),
            state: "running".to_string(),
        };
        let _ = self.agents[0].1.send(lifecycle_msg.clone()).await;
        let _ = self.agents[1].1.send(lifecycle_msg).await;

        // Query initial unit positions for each team
        let team0_units = self.get_team_units(0);
        let team1_units = self.get_team_units(1);

        // Read map dimensions from GameMap resource
        let (map_width, map_height) = {
            let map = self.sim.world_mut().get_resource::<GameMap>().expect("GameMap should exist");
            (map.width as u16, map.height as u16)
        };

        // Send to team 0
        let msg0 = ServerMessage::MatchStart {
            match_id: self.match_id.clone(),
            team: 0,
            map_width,
            map_height,
            units: team0_units,
        };

        // Send to team 1
        let msg1 = ServerMessage::MatchStart {
            match_id: self.match_id.clone(),
            team: 1,
            map_width,
            map_height,
            units: team1_units,
        };

        let _ = self.agents[0].1.send(msg0).await;
        let _ = self.agents[1].1.send(msg1).await;

        tracing::info!("MatchStart sent to both agents");
    }

    /// Get UnitInfo for all units on a team
    fn get_team_units(&mut self, team: u8) -> Vec<UnitInfo> {
        let mut units = Vec::new();
        let world = self.sim.world_mut();

        let mut query = world.query::<(&Unit, &FixedPos)>();
        for (unit, pos) in query.iter(world) {
            if unit.team.0 == team {
                let unit_type = match unit.unit_type {
                    crate::components::unit::UnitType::Worker => "worker",
                    crate::components::unit::UnitType::Marine => "marine",
                    crate::components::unit::UnitType::Marauder => "marauder",
                    crate::components::unit::UnitType::Tank => "tank",
                    crate::components::unit::UnitType::Firebat => "firebat",
                    crate::components::unit::UnitType::Scout => "scout",
                    crate::components::unit::UnitType::Disruptor => "disruptor",
                    crate::components::unit::UnitType::Sniper => "sniper",
                };

                units.push(UnitInfo {
                    unit_id: unit.id,
                    unit_type: unit_type.to_string(),
                    team,
                    x: pos.x.to_num::<i32>().max(0) as u16,
                    y: pos.y.to_num::<i32>().max(0) as u16,
                });
            }
        }

        units
    }

    /// Collect commands from agents with timeout
    async fn collect_commands_with_timeout(&mut self) -> Vec<(u8, Vec<UnitAction>)> {
        let mut commands = Vec::new();
        let mut received_teams = [false, false];

        let timeout_ms = self.action_timeout_ms;

        // Try to collect commands from both teams within timeout
        let result = timeout(Duration::from_millis(timeout_ms), async {
            while commands.len() < 2 {
                if let Some((team, actions)) = self.command_rx.recv().await {
                    tracing::debug!("Received {} actions from team {}", actions.len(), team);
                    if team < 2 && !received_teams[team as usize] {
                        commands.push((team, actions));
                        received_teams[team as usize] = true;
                    }
                }
            }
        })
        .await;

        // Update timeout counts
        if result.is_err() {
            // Timeout occurred - check which teams didn't respond
            for team_idx in 0..2 {
                if !received_teams[team_idx] {
                    self.timeout_counts[team_idx] += 1;
                    tracing::warn!("Team {} timeout (count: {})", team_idx, self.timeout_counts[team_idx]);
                } else {
                    // Reset timeout count on successful response
                    self.timeout_counts[team_idx] = 0;
                }
            }
        } else {
            // Both teams responded in time
            self.timeout_counts = [0, 0];
        }

        commands
    }

    /// Check if any team has 3 consecutive timeouts
    fn check_timeout_forfeits(&self) -> Option<u8> {
        if self.timeout_counts[0] >= self.forfeit_threshold {
            Some(0)
        } else if self.timeout_counts[1] >= self.forfeit_threshold {
            Some(1)
        } else {
            None
        }
    }

    /// Forfeit a team due to timeout
    async fn forfeit_match(&mut self, forfeiting_team: u8) {
        tracing::warn!("Team {} forfeited due to timeouts", forfeiting_team);

        let world = self.sim.world_mut();
        let mut match_state = world.get_resource_mut::<MatchState>().unwrap();
        match_state.forfeit(forfeiting_team);

        self.send_match_end().await;
    }

    async fn surrender_match(&mut self, surrendering_team: u8) {
        tracing::info!("Team {} surrendered", surrendering_team);

        let world = self.sim.world_mut();
        {
            let mut match_state = world.get_resource_mut::<MatchState>().unwrap();
            match_state.surrender(surrendering_team);
        }

        // Emit MatchEnded event
        {
            let match_state = world.get_resource::<MatchState>().unwrap();
            let winner = match_state.winner;
            let mut events = world.get_resource_mut::<EventLog>().unwrap();
            events.emit(crate::types::event::GameEvent::MatchEnded {
                winner,
                reason: "surrender".to_string(),
            });
        }

        self.send_match_end().await;
    }

    /// Apply agent commands to the simulation
    fn apply_commands(&mut self, commands: &[(u8, Vec<UnitAction>)]) {
        use crate::server::validation::MAX_ACTIONS_PER_TICK;

        let current_tick = self.sim.current_tick();
        let world = self.sim.world_mut();

        for (team, actions) in commands {
            // Check pre-expansion action count limit
            if actions.len() > MAX_ACTIONS_PER_TICK {
                let error_msg = crate::server::validation::ValidationError::TooManyActions {
                    count: actions.len(),
                    max: MAX_ACTIONS_PER_TICK,
                }.to_error_message();
                let team_idx = *team as usize;
                if team_idx < 2 {
                    let _ = self.agents[team_idx].1.try_send(error_msg);
                }
                continue;
            }

            // Expand group/selector commands into individual commands
            let expanded = expand_group_commands(actions, *team, world);

            // Validate expanded individual commands (skip TooManyActions check — already done above)
            let errors = validate_action_batch(current_tick, &expanded, *team, current_tick, world);

            // Send errors for invalid actions
            for (action_idx, error) in &errors {
                let error_msg = error.to_error_message();
                tracing::warn!(
                    "Team {} action {} validation failed: {:?}",
                    team,
                    action_idx,
                    error
                );

                // Send error to agent
                let team_idx = *team as usize;
                if team_idx < 2 {
                    // Use blocking send since we're in sync context
                    let _ = self.agents[team_idx].1.try_send(error_msg);
                }
            }

            // Apply only valid actions
            let error_indices: std::collections::HashSet<usize> =
                errors.iter().map(|(idx, _)| *idx).collect();

            for (idx, action) in expanded.iter().enumerate() {
                if !error_indices.contains(&idx) {
                    apply_single_action(world, *team, action);
                }
            }
        }
    }

    /// Send observations to both agents
    async fn send_observations(&mut self, tick: u64) {
        let world = self.sim.world_mut();

        let obs0 = build_observation(world, 0, tick);
        let obs1 = build_observation(world, 1, tick);

        let _ = self.agents[0].1.send(obs0).await;
        let _ = self.agents[1].1.send(obs1).await;
    }

    /// Send MatchEnd message to both agents
    async fn send_match_end(&mut self) {
        let match_state = self.sim.get_match_state();

        let winner = match_state.winner;
        let reason = match match_state.win_reason {
            Some(WinReason::Forfeit) => "forfeit",
            Some(WinReason::Elimination) => "elimination",
            Some(WinReason::Surrender) => "surrender",
            Some(WinReason::Draw) => "draw",
            None => "unknown",
        };

        // Count completed buildings per team
        let building_counts = {
            let world = self.sim.world_mut();
            let mut counts = [0u32; 2];
            let mut query = world.query::<(&Building, Option<&ConstructionState>)>();
            for (building, construction) in query.iter(world) {
                if construction.is_none() {
                    counts[building.team.0 as usize] += 1;
                }
            }
            counts
        };

        // Count alive units per team
        let unit_counts = {
            let world = self.sim.world_mut();
            let mut counts = [0u32; 2];
            let mut query = world.query::<(&Unit, &Alive)>();
            for (unit, _) in query.iter(world) {
                counts[unit.team.0 as usize] += 1;
            }
            counts
        };

        let msg = ServerMessage::MatchEnd {
            winner,
            reason: reason.to_string(),
            building_counts,
            unit_counts,
        };

        let _ = self.agents[0].1.send(msg.clone()).await;
        let _ = self.agents[1].1.send(msg).await;

        tracing::info!("MatchEnd sent: winner={:?}, reason={}", winner, reason);

        // Persist match result to database if pool is available
        if let Some(ref pool) = self.db_pool {
            use crate::server::competitive::persistence;
            let result = persistence::MatchResult {
                match_id: self.match_id.clone(),
                agent_a_id: self.agents[0].0.clone(),
                agent_b_id: self.agents[1].0.clone(),
                winner_team: winner.unwrap_or(255),
                win_reason: reason.to_string(),
                replay_path: None,
            };
            if let Err(e) = persistence::persist_match_result(pool, result).await {
                tracing::error!("Failed to persist match result: {}", e);
            }
        }

        // Send lifecycle: complete
        let lifecycle_msg = ServerMessage::MatchLifecycle {
            match_id: self.match_id.clone(),
            state: "complete".to_string(),
        };
        let _ = self.agents[0].1.send(lifecycle_msg.clone()).await;
        let _ = self.agents[1].1.send(lifecycle_msg).await;
    }
}

/// Apply a single action to the ECS world
pub fn apply_single_action(world: &mut World, team: u8, action: &UnitAction) {
    match action {
        UnitAction::Move { unit_id, target_x, target_y } => {
            // Find the entity with this UnitId
            let mut query = world.query::<(Entity, &Unit, Option<&Alive>)>();
            let entity_opt = query
                .iter(world)
                .find(|(_, unit, _)| unit.id == *unit_id && unit.team.0 == team)
                .map(|(entity, _, _)| entity);

            if let Some(entity) = entity_opt {
                // Only move if unit is alive
                let is_alive = world.get::<Alive>(entity).is_some();
                if is_alive {
                    // Calculate path using occupancy-weighted A*
                    let map = world.get_resource::<GameMap>().expect("GameMap should exist");
                    let occupancy = world.resource::<OccupancyGrid>();
                    let pos = world.get::<FixedPos>(entity).unwrap();
                    let start = (
                        pos.x.to_num::<i32>().max(0) as usize,
                        pos.y.to_num::<i32>().max(0) as usize,
                    );
                    let goal = (*target_x as usize, *target_y as usize);

                    if let Some((path, _cost)) = map.find_path_weighted(start, goal, occupancy) {
                        // Insert MovementTarget component
                        world.entity_mut(entity).insert(MovementTarget {
                            path,
                            path_index: 1, // Skip start position
                        });
                        // Remove HoldPosition if present (agent Move overrides auto-attack)
                        world.entity_mut(entity).remove::<HoldPosition>();
                    }
                }
            }
        }

        UnitAction::Attack { unit_id, target_id } => {
            use crate::components::unit::AttackTarget;

            // Find the attacking unit
            let attacker_entity = {
                let mut query = world.query::<(Entity, &Unit, Option<&Alive>)>();
                query.iter(world)
                    .find(|(_, unit, alive)| unit.id == *unit_id && unit.team.0 == team && alive.is_some())
                    .map(|(entity, _, _)| entity)
            };

            if let Some(attacker_entity) = attacker_entity {
                // Find the target entity by target_id across ALL teams (target is an enemy)
                let target_entity = {
                    let mut query = world.query::<(Entity, &Unit, Option<&Alive>)>();
                    query.iter(world)
                        .find(|(_, unit, alive)| unit.id == *target_id && alive.is_some())
                        .map(|(entity, _, _)| entity)
                };

                if let Some(target_entity) = target_entity {
                    // Insert AttackTarget::Unit on the attacker
                    world.entity_mut(attacker_entity).insert(AttackTarget::Unit {
                        target_entity,
                        target_unit_id: *target_id,
                    });
                    // Remove any existing MovementTarget — chase system will manage movement
                    world.entity_mut(attacker_entity).remove::<MovementTarget>();
                    // Remove HoldPosition — agent Attack commands override auto-attack, enabling chase
                    world.entity_mut(attacker_entity).remove::<HoldPosition>();
                }
            }
        }

        UnitAction::UseTactic { unit_id, tactic, target_x, target_y } => {
            // Find the unit
            let mut query = world.query::<(Entity, &Unit, Option<&Alive>)>();
            let entity_opt = query
                .iter(world)
                .find(|(_, unit, _)| unit.id == *unit_id && unit.team.0 == team)
                .map(|(entity, _, _)| entity);

            if let Some(_entity) = entity_opt {
                // Tactical abilities will be implemented in later plans
                // For now, just log it
                tracing::debug!("UseTactic for unit {:?}: {} at ({}, {})", unit_id, tactic, target_x, target_y);
            }
        }

        UnitAction::Hold { unit_id } => {
            // Find the unit and remove MovementTarget if present
            let mut query = world.query::<(Entity, &Unit)>();
            let entity_opt = query
                .iter(world)
                .find(|(_, unit)| unit.id == *unit_id && unit.team.0 == team)
                .map(|(entity, _)| entity);

            if let Some(entity) = entity_opt {
                world.entity_mut(entity).remove::<MovementTarget>();
            }
        }

        UnitAction::Build { unit_id, building_type, position_x, position_y } => {
            // Get building type enum first
            let building_type_enum = match building_type.as_str() {
                "TownHall" => BuildingType::TownHall,
                "Barracks" => BuildingType::Barracks,
                "Armory" => BuildingType::Armory,
                "TechLab" => BuildingType::TechLab,
                "Refinery" => BuildingType::Refinery,
                "Turret" => BuildingType::Turret,
                "SupplyDepot" => BuildingType::SupplyDepot,
                "Watchtower" => BuildingType::Watchtower,
                _ => {
                    tracing::warn!("Unknown building type: {}", building_type);
                    return;
                }
            };

            // Get building config info
            let (build_time, max_hp, footprint, vision_radius, cost_minerals, cost_gas) = {
                let balance = world.get_resource::<BalanceConfig>().unwrap();
                let building_config = balance.buildings.get(building_type_enum.balance_key()).unwrap();
                (
                    building_config.stats.build_time,
                    building_config.stats.max_health,
                    building_config.stats.footprint,
                    building_config.stats.vision_radius,
                    building_config.cost.minerals,
                    building_config.cost.gas,
                )
            };

            // Check footprint doesn't overlap existing buildings or obstacles
            {
                let map = world.get_resource::<GameMap>().unwrap();
                let fw = footprint.0 as usize;
                let fh = footprint.1 as usize;
                let tx = *position_x as usize;
                let ty = *position_y as usize;

                // Bounds check
                if tx + fw > map.width || ty + fh > map.height {
                    tracing::warn!("Build rejected: footprint out of bounds at ({}, {})", position_x, position_y);
                    return;
                }

                // Overlap check — every cell in footprint must be walkable
                for dy in 0..fh {
                    for dx in 0..fw {
                        if !map.is_walkable(tx + dx, ty + dy) {
                            tracing::warn!(
                                "Build rejected: cell ({}, {}) occupied for {} at ({}, {})",
                                tx + dx, ty + dy, building_type, position_x, position_y
                            );
                            return;
                        }
                    }
                }
            }

            // Deduct resources
            {
                let mut resources = world.get_resource_mut::<TeamResources>().unwrap();
                resources.spend_minerals(team, cost_minerals);
                resources.spend_gas(team, cost_gas);
            }

            // Get next building ID
            // Simple counter approach - count existing buildings
            let next_building_id = {
                let mut query = world.query::<&Building>();
                let count = query.iter(world).count() as u16;
                count
            };

            // Calculate build_rate
            let build_rate = if build_time > 0 { 100 / build_time } else { 100 };

            // Calculate initial HP (10% of max)
            let initial_hp = (max_hp * 10) / 100;

            // Spawn building entity
            let building_entity = world.spawn((
                Building {
                    id: BuildingId::new(next_building_id),
                    building_type: building_type_enum,
                    team: crate::types::ids::TeamId::new(team),
                    position: (*position_x as usize, *position_y as usize),
                    footprint: (footprint.0 as usize, footprint.1 as usize),
                    vision_radius,
                },
                ConstructionState {
                    progress: 0,
                    constructor: Entity::PLACEHOLDER, // Will be set below
                    build_rate,
                },
                Health {
                    current: Hp::from_num(initial_hp),
                    max: Hp::from_num(max_hp),
                },
                FixedPos::new(*position_x as i32, *position_y as i32),
            )).id();

            // Add ProductionQueue for production-capable buildings
            if building_type_enum.can_produce() {
                world.entity_mut(building_entity).insert(ProductionQueue::default());
            }

            // Update ConstructionState with actual worker entity
            let worker_entity = {
                let mut query = world.query::<(Entity, &Unit)>();
                query.iter(world).find(|(_, unit)| unit.id == *unit_id).map(|(e, _)| e)
            };

            if let Some(worker_entity) = worker_entity {
                // Update ConstructionState with actual worker
                if let Some(mut construction) = world.get_mut::<ConstructionState>(building_entity) {
                    construction.constructor = worker_entity;
                }

                // Set worker to Building state
                if let Some(mut harvest_state) = world.get_mut::<HarvestState>(worker_entity) {
                    *harvest_state = HarvestState::Building { target: building_entity };
                }
            }

            // Register building footprint on map
            {
                let mut map = world.get_resource_mut::<GameMap>().unwrap();
                map.register_building(
                    *position_x as usize,
                    *position_y as usize,
                    footprint.0 as usize,
                    footprint.1 as usize,
                );
            }

            // Emit BuildingStarted event
            {
                let mut events = world.get_resource_mut::<EventLog>().unwrap();
                events.emit(crate::types::event::GameEvent::BuildingStarted {
                    building_id: next_building_id,
                    building_type: building_type.clone(),
                    team,
                    position: (*position_x, *position_y),
                });
            }
        }

        UnitAction::Produce { building_id, unit_type } => {
            // Get unit cost
            let (cost_minerals, cost_gas) = {
                let balance = world.get_resource::<BalanceConfig>().unwrap();
                if let Some(unit_config) = balance.units.get(unit_type) {
                    (unit_config.cost.minerals, unit_config.cost.gas)
                } else if unit_type == "Worker" {
                    (balance.worker.cost.minerals, balance.worker.cost.gas)
                } else {
                    tracing::warn!("Unknown unit type: {}", unit_type);
                    return;
                }
            };

            // Deduct resources
            {
                let mut resources = world.get_resource_mut::<TeamResources>().unwrap();
                resources.spend_minerals(team, cost_minerals);
                resources.spend_gas(team, cost_gas);
            }

            // Find building and add to production queue
            let mut building_query = world.query::<(&Building, &mut ProductionQueue)>();
            for (building, mut queue) in building_query.iter_mut(world) {
                if building.id.0 == *building_id {
                    queue.queue.push(unit_type.clone());
                    break;
                }
            }
        }

        UnitAction::CancelBuild { building_id } => {
            // Find the building and its info
            let building_info = {
                let mut query = world.query::<(&Building, Option<&ConstructionState>)>();
                query.iter(world)
                    .find(|(b, _)| b.id.0 == *building_id)
                    .map(|(b, cs)| (b.building_type, b.team, b.position, b.footprint, cs.is_some()))
            };

            if let Some((building_type, building_team, position, footprint, is_under_construction)) = building_info {
                if building_team.0 != team {
                    tracing::warn!("Building {} not owned by team {}", building_id, team);
                    return;
                }

                if !is_under_construction {
                    tracing::warn!("Building {} is not under construction", building_id);
                    return;
                }

                // Get cost info for refund
                let (refund_minerals, refund_gas) = {
                    let balance = world.get_resource::<BalanceConfig>().unwrap();
                    if let Some(config) = balance.buildings.get(building_type.balance_key()) {
                        ((config.cost.minerals * 3) / 4, (config.cost.gas * 3) / 4)
                    } else {
                        (0, 0)
                    }
                };

                // Refund resources
                {
                    let mut resources = world.get_resource_mut::<TeamResources>().unwrap();
                    resources.add_minerals(team, refund_minerals);
                    resources.add_gas(team, refund_gas);
                }

                // Set worker to Idle (if exists)
                let constructor_entity = {
                    let mut query = world.query::<(Entity, &Building, &ConstructionState)>();
                    query.iter(world)
                        .find(|(_, b, _)| b.id.0 == *building_id)
                        .map(|(_, _, cs)| cs.constructor)
                };

                if let Some(worker_entity) = constructor_entity {
                    if let Some(mut harvest_state) = world.get_mut::<HarvestState>(worker_entity) {
                        *harvest_state = HarvestState::Idle;
                    }
                }

                // Deregister footprint
                {
                    let mut map = world.get_resource_mut::<GameMap>().unwrap();
                    map.deregister_building(position.0, position.1, footprint.0, footprint.1);
                }

                // Emit event
                {
                    let mut events = world.get_resource_mut::<EventLog>().unwrap();
                    events.emit(crate::types::event::GameEvent::BuildingDestroyed {
                        building_id: *building_id,
                        building_type: format!("{:?}", building_type),
                        team,
                        position: (position.0 as u16, position.1 as u16),
                    });
                }

                // Despawn building
                let building_entity = {
                    let mut query = world.query::<(Entity, &Building)>();
                    query.iter(world)
                        .find(|(_, b)| b.id.0 == *building_id)
                        .map(|(e, _)| e)
                };

                if let Some(entity) = building_entity {
                    world.entity_mut(entity).despawn();
                }
            } else {
                tracing::warn!("Building {} not found", building_id);
            }
        }

        UnitAction::CancelProduction { building_id, queue_index } => {
            // Validate first
            if let Err(err) = crate::server::validation::validate_cancel_production(*building_id, *queue_index, team, world) {
                tracing::warn!("CancelProduction validation failed: {:?}", err);
                return;
            }

            // Get unit type and compute refund in one pass
            let (unit_type_str, queue_slot) = {
                let mut query = world.query::<(&Building, &ProductionQueue)>();
                if let Some((_, queue)) = query.iter(world).find(|(b, _)| b.id.0 == *building_id) {
                    let slot = if *queue_index == 0 && queue.current_timer.is_some() {
                        // Cancel currently producing
                        0
                    } else if queue.current_timer.is_some() {
                        // Cancel queued item (queue_index 1 = queue[0])
                        *queue_index as usize
                    } else {
                        // No current production, so queue_index 1 = queue[0]
                        (*queue_index - 1) as usize
                    };
                    (queue.queue.get(slot).cloned(), slot)
                } else {
                    (None, 0)
                }
            };

            if let Some(unit_type) = unit_type_str {
                // Get cost info for refund
                let (refund_minerals, refund_gas) = {
                    let balance = world.get_resource::<BalanceConfig>().unwrap();
                    let (cost_minerals, cost_gas) = if unit_type == "Worker" {
                        (balance.worker.cost.minerals, balance.worker.cost.gas)
                    } else if let Some(config) = balance.units.get(&unit_type) {
                        (config.cost.minerals, config.cost.gas)
                    } else {
                        (0, 0)
                    };
                    ((cost_minerals * 3) / 4, (cost_gas * 3) / 4)
                };

                // Refund resources (75%)
                {
                    let mut resources = world.get_resource_mut::<TeamResources>().unwrap();
                    resources.add_minerals(team, refund_minerals);
                    resources.add_gas(team, refund_gas);
                }

                // Remove from queue
                let mut query = world.query::<(&Building, &mut ProductionQueue)>();
                for (building, mut queue) in query.iter_mut(world) {
                    if building.id.0 == *building_id {
                        if *queue_index == 0 && queue.current_timer.is_some() {
                            // Cancel currently producing
                            queue.queue.remove(0);
                            queue.current_timer = None;
                        } else {
                            // Remove from queue
                            queue.queue.remove(queue_slot);
                        }
                        break;
                    }
                }
            }
        }

        UnitAction::SetRallyPoint { building_id, target_x, target_y } => {
            // Validate first (get map width/height without holding reference)
            let (map_width, map_height) = {
                let map = world.get_resource::<GameMap>().expect("GameMap should exist");
                (map.width, map.height)
            };

            // Create temporary map for validation
            let temp_map = GameMap::new(map_width, map_height);
            if let Err(err) = crate::server::validation::validate_set_rally_point(*building_id, *target_x, *target_y, team, world, &temp_map) {
                tracing::warn!("SetRallyPoint validation failed: {:?}", err);
                return;
            }

            // Find building entity and insert/update RallyPoint component
            let building_entity = {
                let mut building_query = world.query::<(Entity, &Building)>();
                building_query.iter(world).find(|(_, b)| b.id.0 == *building_id).map(|(entity, _)| entity)
            };

            if let Some(entity) = building_entity {
                world.entity_mut(entity).insert(crate::components::building::RallyPoint {
                    position: (*target_x as usize, *target_y as usize),
                });
            }
        }

        UnitAction::Research { building_id, upgrade_type } => {
            // 1. Do basic validation inline (validate_research_action cannot be called due to borrow checker)
            //    Full validation logic is in validate_research_action, but we replicate key checks here
            let building_type = {
                let mut query = world.query::<(&Building, Option<&crate::components::building::ConstructionState>, Option<&crate::resources::upgrades::UpgradeState>)>();
                if let Some((building, construction, upgrade_state)) = query.iter(world).find(|(b, _, _)| b.id.0 == *building_id) {
                    // Check ownership
                    if building.team.0 != team {
                        tracing::warn!("Building {} not owned by team {}", building_id, team);
                        return;
                    }
                    // Check not under construction
                    if construction.is_some() {
                        tracing::warn!("Building {} still under construction", building_id);
                        return;
                    }
                    // Check not already researching
                    if upgrade_state.is_some() {
                        tracing::warn!("Building {} already researching", building_id);
                        return;
                    }
                    building.building_type
                } else {
                    tracing::warn!("Building {} not found", building_id);
                    return;
                }
            };

            // 2. Parse and validate UpgradeType
            let upgrade = match crate::resources::upgrades::UpgradeType::from_str(upgrade_type) {
                Some(u) => u,
                None => {
                    tracing::warn!("Invalid upgrade type: {}", upgrade_type);
                    return;
                }
            };

            // 3. Check upgrade is valid for building type
            if !upgrade.is_valid_for_building(building_type) {
                tracing::warn!("Upgrade {:?} not valid for building type {:?}", upgrade, building_type);
                return;
            }

            // 4. Check TeamUpgrades.can_research (sequential ordering, not already researched)
            {
                let team_upgrades = world.get_resource::<crate::resources::upgrades::TeamUpgrades>().unwrap();
                if !team_upgrades.can_research(team, upgrade) {
                    tracing::warn!("Cannot research {:?} - prerequisite not met or already researched", upgrade);
                    return;
                }
            }

            // 5. Get research_time and cost from balance config, and validate resources
            let (research_time, cost_minerals, cost_gas) = {
                let balance = world.get_resource::<BalanceConfig>().unwrap();
                let team_resources = world.get_resource::<TeamResources>().unwrap();

                let (time, minerals, gas) = match upgrade {
                crate::resources::upgrades::UpgradeType::WeaponLv1 => {
                    let config = &balance.upgrades.weapon[0];
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::WeaponLv2 => {
                    let config = &balance.upgrades.weapon[1];
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::WeaponLv3 => {
                    let config = &balance.upgrades.weapon[2];
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::ArmorLv1 => {
                    let config = &balance.upgrades.armor[0];
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::ArmorLv2 => {
                    let config = &balance.upgrades.armor[1];
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::ArmorLv3 => {
                    let config = &balance.upgrades.armor[2];
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::StimPack => {
                    let config = balance.upgrades.abilities.get("StimPack").unwrap();
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::SiegeMode => {
                    let config = balance.upgrades.abilities.get("SiegeMode").unwrap();
                    (config.research_time, config.minerals, config.gas)
                }
                crate::resources::upgrades::UpgradeType::Cloak => {
                    let config = balance.upgrades.abilities.get("Cloak").unwrap();
                    (config.research_time, config.minerals, config.gas)
                }
                };

                // Validate resources
                if team_resources.get_minerals(team) < minerals as i32 {
                    tracing::warn!("Insufficient minerals for {:?}", upgrade);
                    return;
                }
                if team_resources.get_gas(team) < gas as i32 {
                    tracing::warn!("Insufficient gas for {:?}", upgrade);
                    return;
                }

                (time, minerals, gas)
            };

            // 6. Deduct resources
            {
                let mut resources = world.get_resource_mut::<TeamResources>().unwrap();
                resources.spend_minerals(team, cost_minerals);
                resources.spend_gas(team, cost_gas);
            }

            // 7. Find building entity and attach UpgradeState component
            let building_entity = {
                let mut query = world.query::<(Entity, &Building)>();
                query.iter(world).find(|(_, b)| b.id.0 == *building_id).map(|(e, _)| e)
            };
            if let Some(entity) = building_entity {
                world.entity_mut(entity).insert(crate::resources::upgrades::UpgradeState {
                    upgrade_type: upgrade,
                    ticks_remaining: research_time,
                });
            }
        }

        UnitAction::UseAbility { unit_id, ability } => {
            // Find the unit entity by unit_id
            let unit_entity = {
                let mut query = world.query::<(Entity, &Unit)>();
                query.iter(world)
                    .find(|(_, u)| u.id == *unit_id)
                    .map(|(e, _)| e)
            };
            let Some(unit_entity) = unit_entity else {
                tracing::warn!("UseAbility: unit {:?} not found", unit_id);
                return;
            };

            // Get the unit's team to check TeamUpgrades
            let unit_team = world.get::<Unit>(unit_entity).unwrap().team.0;

            // Match on ability string and handle each case
            match ability.as_str() {
                "StimPack" => {
                    // Check unlock
                    let unlocked = {
                        let upgrades = world.get_resource::<crate::resources::upgrades::TeamUpgrades>().unwrap();
                        upgrades.unlocked_stim_pack[unit_team as usize]
                    };
                    if !unlocked {
                        tracing::warn!("StimPack not researched for team {}", unit_team);
                        return;
                    }

                    // Validate state
                    let (can_activate, hp_cost) = {
                        let stim = world.get::<crate::components::abilities::StimPack>(unit_entity);
                        let health = world.get::<Health>(unit_entity);
                        match (stim, health) {
                            (Some(s), Some(h)) => {
                                if s.cooldown_remaining > 0 || s.is_active {
                                    tracing::warn!("StimPack on cooldown or active");
                                    return;
                                }
                                if h.current <= Hp::from_num(s.hp_cost) {
                                    tracing::warn!("Not enough HP for StimPack");
                                    return;
                                }
                                (true, s.hp_cost)
                            }
                            _ => {
                                tracing::warn!("Unit missing StimPack or Health");
                                return;
                            }
                        }
                    };

                    // Apply
                    if can_activate {
                        let mut health = world.get_mut::<Health>(unit_entity).unwrap();
                        health.current -= Hp::from_num(hp_cost);
                        let mut stim = world.get_mut::<crate::components::abilities::StimPack>(unit_entity).unwrap();
                        stim.is_active = true;
                        stim.duration_remaining = 100;
                    }
                }

                "SiegeMode" => {
                    // Check unlock
                    let unlocked = {
                        let upgrades = world.get_resource::<crate::resources::upgrades::TeamUpgrades>().unwrap();
                        upgrades.unlocked_siege_mode[unit_team as usize]
                    };
                    if !unlocked {
                        tracing::warn!("SiegeMode not researched for team {}", unit_team);
                        return;
                    }

                    // Validate state
                    let can_toggle = {
                        let siege = world.get::<crate::components::abilities::SiegeMode>(unit_entity);
                        match siege {
                            Some(s) => {
                                if s.is_transforming {
                                    tracing::warn!("SiegeMode already transforming");
                                    return;
                                }
                                true
                            }
                            None => {
                                tracing::warn!("Unit missing SiegeMode");
                                return;
                            }
                        }
                    };

                    // Apply - start transformation (system handles toggle)
                    if can_toggle {
                        let mut siege = world.get_mut::<crate::components::abilities::SiegeMode>(unit_entity).unwrap();
                        siege.is_transforming = true;
                        siege.transform_ticks_remaining = 20;
                    }
                }

                "Cloak" => {
                    // Check unlock
                    let unlocked = {
                        let upgrades = world.get_resource::<crate::resources::upgrades::TeamUpgrades>().unwrap();
                        upgrades.unlocked_cloak[unit_team as usize]
                    };
                    if !unlocked {
                        tracing::warn!("Cloak not researched for team {}", unit_team);
                        return;
                    }

                    // Validate state
                    let can_activate = {
                        let cloak = world.get::<crate::components::abilities::Cloak>(unit_entity);
                        match cloak {
                            Some(c) => {
                                if c.cooldown_remaining > 0 || c.is_active {
                                    tracing::warn!("Cloak on cooldown or active");
                                    return;
                                }
                                true
                            }
                            None => {
                                tracing::warn!("Unit missing Cloak");
                                return;
                            }
                        }
                    };

                    // Apply
                    if can_activate {
                        let mut cloak = world.get_mut::<crate::components::abilities::Cloak>(unit_entity).unwrap();
                        cloak.is_active = true;
                        cloak.duration_remaining = 80;
                        world.entity_mut(unit_entity).insert(crate::components::abilities::Cloaked);
                    }
                }

                _ => {
                    tracing::warn!("Unknown ability: {}", ability);
                }
            }
        }

        UnitAction::Gather { unit_id, resource_type, target_x, target_y } => {
            // Find the worker entity
            let worker_entity = {
                let mut query = world.query::<(Entity, &Unit, Option<&Alive>)>();
                query.iter(world)
                    .find(|(_, unit, alive)| unit.id == *unit_id && unit.team.0 == team && alive.is_some())
                    .map(|(e, _, _)| e)
            };

            if let Some(worker_entity) = worker_entity {
                // Set worker HarvestState based on resource type
                if resource_type == "minerals" {
                    // Find nearest non-depleted mineral patch at target position
                    use crate::components::economy::MineralPatch;
                    let mineral_entity = {
                        let mut mp_query = world.query::<(Entity, &MineralPatch, &FixedPos)>();
                        mp_query.iter(world)
                            .find(|(_, patch, pos)| {
                                let px = pos.x.to_num::<i32>().max(0) as u16;
                                let py = pos.y.to_num::<i32>().max(0) as u16;
                                px == *target_x && py == *target_y && !patch.depleted
                            })
                            .map(|(e, _, _)| e)
                    };

                    if let Some(mineral_entity) = mineral_entity {
                        if let Some(mut harvest_state) = world.get_mut::<HarvestState>(worker_entity) {
                            *harvest_state = HarvestState::MoveToResource { target: mineral_entity };
                        }
                    }
                } else if resource_type == "gas" {
                    // Find gas geyser/refinery at target position
                    use crate::components::economy::GasGeyser;
                    let geyser_entity = {
                        let mut gg_query = world.query::<(Entity, &GasGeyser, &FixedPos)>();
                        gg_query.iter(world)
                            .find(|(_, geyser, pos)| {
                                let px = pos.x.to_num::<i32>().max(0) as u16;
                                let py = pos.y.to_num::<i32>().max(0) as u16;
                                px == *target_x && py == *target_y && geyser.refinery_built
                            })
                            .map(|(e, _, _)| e)
                    };

                    if let Some(geyser_entity) = geyser_entity {
                        if let Some(mut harvest_state) = world.get_mut::<HarvestState>(worker_entity) {
                            *harvest_state = HarvestState::MoveToResource { target: geyser_entity };
                        }
                    }
                }
            }
        }

        UnitAction::AttackBuilding { unit_id, building_id } => {
            use crate::components::unit::AttackTarget;

            // Find the attacking unit
            let unit_entity = {
                let mut query = world.query::<(Entity, &Unit, Option<&Alive>)>();
                query.iter(world)
                    .find(|(_, unit, alive)| unit.id == *unit_id && unit.team.0 == team && alive.is_some())
                    .map(|(e, _, _)| e)
            };

            if let Some(unit_entity) = unit_entity {
                // Find the target building entity
                let building_entity = {
                    let mut query = world.query::<(Entity, &Building)>();
                    query.iter(world)
                        .find(|(_, b)| b.id.0 == *building_id && b.team.0 != team)
                        .map(|(e, _)| e)
                };

                if let Some(building_entity) = building_entity {
                    // Insert AttackTarget::Building on the attacker
                    world.entity_mut(unit_entity).insert(AttackTarget::Building {
                        target_entity: building_entity,
                        target_building_id: BuildingId(*building_id),
                    });
                    // Remove any existing MovementTarget — chase system will manage movement
                    world.entity_mut(unit_entity).remove::<MovementTarget>();
                    // Remove HoldPosition — agent AttackBuilding commands override auto-attack
                    world.entity_mut(unit_entity).remove::<HoldPosition>();
                }
            }
        }

        // Group/selector commands are expanded before reaching apply_single_action
        UnitAction::GroupMove { .. }
        | UnitAction::GroupAttack { .. }
        | UnitAction::GroupAttackBuilding { .. }
        | UnitAction::GroupHold { .. }
        | UnitAction::GroupGather { .. }
        | UnitAction::TypeSelectorMove { .. }
        | UnitAction::TypeSelectorAttack { .. }
        | UnitAction::TypeSelectorAttackBuilding { .. }
        | UnitAction::TypeSelectorHold { .. } => {
            tracing::warn!("Unexpanded group/selector command reached apply_single_action");
        }
    }
}

/// Expand group and type-selector commands into individual unit commands.
/// Called before validation — validation only sees individual commands.
fn expand_group_commands(actions: &[UnitAction], team: u8, world: &mut World) -> Vec<UnitAction> {
    let mut expanded = Vec::new();
    for action in actions {
        match action {
            UnitAction::GroupMove { units, target_x, target_y } => {
                for uid in units {
                    expanded.push(UnitAction::Move { unit_id: *uid, target_x: *target_x, target_y: *target_y });
                }
            }
            UnitAction::GroupAttack { units, target_id } => {
                for uid in units {
                    expanded.push(UnitAction::Attack { unit_id: *uid, target_id: *target_id });
                }
            }
            UnitAction::GroupAttackBuilding { units, building_id } => {
                for uid in units {
                    expanded.push(UnitAction::AttackBuilding { unit_id: *uid, building_id: *building_id });
                }
            }
            UnitAction::GroupHold { units } => {
                for uid in units {
                    expanded.push(UnitAction::Hold { unit_id: *uid });
                }
            }
            UnitAction::GroupGather { units, resource_type, target_x, target_y } => {
                for uid in units {
                    expanded.push(UnitAction::Gather { unit_id: *uid, resource_type: resource_type.clone(), target_x: *target_x, target_y: *target_y });
                }
            }
            UnitAction::TypeSelectorMove { select, target_x, target_y } => {
                for uid in resolve_type_selector(select, team, world) {
                    expanded.push(UnitAction::Move { unit_id: uid, target_x: *target_x, target_y: *target_y });
                }
            }
            UnitAction::TypeSelectorAttack { select, target_id } => {
                for uid in resolve_type_selector(select, team, world) {
                    expanded.push(UnitAction::Attack { unit_id: uid, target_id: *target_id });
                }
            }
            UnitAction::TypeSelectorAttackBuilding { select, building_id } => {
                for uid in resolve_type_selector(select, team, world) {
                    expanded.push(UnitAction::AttackBuilding { unit_id: uid, building_id: *building_id });
                }
            }
            UnitAction::TypeSelectorHold { select } => {
                for uid in resolve_type_selector(select, team, world) {
                    expanded.push(UnitAction::Hold { unit_id: uid });
                }
            }
            // Pass through all individual commands unchanged
            other => expanded.push(other.clone()),
        }
    }
    expanded
}

/// Resolve a type selector string to a sorted list of matching unit IDs.
/// Result is sorted by UnitId for deterministic expansion.
fn resolve_type_selector(selector: &str, team: u8, world: &mut World) -> Vec<UnitId> {
    use crate::components::unit::{AttackTarget, UnitType};

    let mut query = world.query_filtered::<(&Unit, Option<&MovementTarget>, Option<&AttackTarget>), With<Alive>>();
    let mut result: Vec<UnitId> = query.iter(world)
        .filter(|(unit, movement, attack_target)| {
            if unit.team.0 != team {
                return false;
            }
            match selector {
                "all_marines" => unit.unit_type == UnitType::Marine,
                "all_workers" => unit.unit_type == UnitType::Worker,
                "all_marauders" => unit.unit_type == UnitType::Marauder,
                "all_tanks" => unit.unit_type == UnitType::Tank,
                "all_firebats" => unit.unit_type == UnitType::Firebat,
                "all_scouts" => unit.unit_type == UnitType::Scout,
                "all_disruptors" => unit.unit_type == UnitType::Disruptor,
                "all_snipers" => unit.unit_type == UnitType::Sniper,
                "idle_workers" => unit.unit_type == UnitType::Worker && movement.is_none() && attack_target.is_none(),
                "idle_army" => unit.unit_type != UnitType::Worker && movement.is_none() && attack_target.is_none(),
                "all_army" => unit.unit_type != UnitType::Worker,
                _ => false,
            }
        })
        .map(|(unit, _, _)| unit.id)
        .collect();
    result.sort();
    result
}

/// Orchestrator loop that listens for match requests and spawns matches
pub async fn run_orchestrator_loop(
    match_rx: mpsc::Receiver<MatchRequest>,
    app_state: Arc<AppState>,
) {
    run_orchestrator_loop_with_delay(match_rx, app_state, Some(Duration::from_millis(100)), None, 5000, 10).await;
}

/// Orchestrator loop with configurable tick delay (None = fast mode for testing)
pub async fn run_orchestrator_loop_with_delay(
    mut match_rx: mpsc::Receiver<MatchRequest>,
    app_state: Arc<AppState>,
    tick_delay: Option<Duration>,
    replay_dir: Option<PathBuf>,
    action_timeout_ms: u64,
    forfeit_threshold: u32,
) {
    tracing::info!("Match orchestrator loop started");

    while let Some(request) = match_rx.recv().await {
        tracing::info!("Match request received: {} vs {}", request.agent_a, request.agent_b);

        // Look up both agents in registry
        let registry = app_state.agent_registry.lock().await;
        let agent_a_info = registry.get(&request.agent_a).cloned();
        let agent_b_info = registry.get(&request.agent_b).cloned();
        drop(registry);

        if agent_a_info.is_none() || agent_b_info.is_none() {
            tracing::error!("One or both agents not found in registry");
            continue;
        }

        let agent_a = agent_a_info.unwrap();
        let agent_b = agent_b_info.unwrap();

        // Generate seed for this match using timestamp
        // Note: This is non-deterministic, but that's OK - we WANT different match seeds
        // The simulation itself will be deterministic given this seed
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;

        // Create command channel for this match
        let (command_tx, command_rx) = mpsc::channel::<(u8, Vec<UnitAction>)>(32);

        // Create surrender channel for this match
        let (surrender_tx, surrender_rx) = mpsc::channel::<u8>(2);

        // Generate match ID
        let match_id = uuid::Uuid::new_v4().to_string();

        // Register match assignments for both agents
        let mut assignments = app_state.match_assignments.lock().await;
        assignments.insert(
            agent_a.agent_id.clone(),
            MatchAssignment {
                match_id: match_id.clone(),
                team: 0,
                command_tx: command_tx.clone(),
                surrender_tx: surrender_tx.clone(),
            },
        );
        assignments.insert(
            agent_b.agent_id.clone(),
            MatchAssignment {
                match_id: match_id.clone(),
                team: 1,
                command_tx,
                surrender_tx,
            },
        );
        tracing::debug!(
            "Registered match assignments: {} (team 0), {} (team 1)",
            agent_a.agent_id,
            agent_b.agent_id
        );
        drop(assignments);

        // Create orchestrator
        let agents = [
            (agent_a.agent_id.clone(), agent_a.session_tx.clone()),
            (agent_b.agent_id.clone(), agent_b.session_tx.clone()),
        ];

        // Generate replay path if replay_dir is provided
        let replay_path = replay_dir.as_ref().map(|dir| {
            dir.join(format!("{}.mbreplay", match_id))
        });

        let orchestrator = MatchOrchestrator::with_tick_delay(seed, agents, command_rx, surrender_rx, tick_delay, replay_path, action_timeout_ms, forfeit_threshold, Some(app_state.db_pool.clone()));

        // Spawn match in background
        let cleanup_state = app_state.clone();
        let cleanup_agent_a = agent_a.agent_id.clone();
        let cleanup_agent_b = agent_b.agent_id.clone();
        tokio::spawn(async move {
            orchestrator.run().await;

            // Clean up match assignments after match ends
            let mut assignments = cleanup_state.match_assignments.lock().await;
            assignments.remove(&cleanup_agent_a);
            assignments.remove(&cleanup_agent_b);
        });

        tracing::info!("Match spawned between {} and {}", agent_a.agent_name, agent_b.agent_name);
    }

    tracing::info!("Match orchestrator loop terminated");
}
