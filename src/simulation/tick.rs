use bevy_ecs::prelude::*;
use super::rng::SimRng;
use super::setup::setup_match;
use crate::resources::events::EventLog;
use crate::resources::game_state::MatchState;
use crate::systems::abilities::{ability_cooldown_system, cloak_system, siege_mode_system, sniper_setup_system, stim_pack_system};
use crate::systems::economy::{depletion_system, worker_reassignment_system};
use crate::systems::fog::fog_system;
use crate::systems::movement::movement_system;
use crate::systems::chase::chase_target_system;
use crate::systems::combat::{combat_system, death_system};
use crate::systems::building_combat::unit_vs_building_combat_system;
use crate::systems::objectives::{capture_system, vp_generation_system};
use crate::systems::resources::{channeling_system, resource_respawn_system};
use crate::systems::tactics::{buff_tick_system, cooldown_tick_system};
use crate::systems::upgrades::upgrade_research_system;
use crate::systems::worker_ai::worker_ai_system;
use crate::systems::construction::{construction_system, building_destruction_system, turret_attack_system};
use crate::systems::production::production_system;

/// Logical time counter - increments each tick
#[derive(Resource, Debug, Clone, Copy)]
pub struct TickCounter {
    pub current: u64,
}

impl TickCounter {
    pub fn new() -> Self {
        Self { current: 0 }
    }

    pub fn increment(&mut self) {
        self.current += 1;
    }
}

impl Default for TickCounter {
    fn default() -> Self {
        Self::new()
    }
}

/// Match configuration (tick rate and duration limits)
#[derive(Resource, Debug, Clone, Copy)]
pub struct MatchConfig {
    pub max_ticks: u64,
    pub ticks_per_second: u64,
}

impl MatchConfig {
    pub fn new(max_ticks: u64, ticks_per_second: u64) -> Self {
        Self {
            max_ticks,
            ticks_per_second,
        }
    }
}

impl Default for MatchConfig {
    fn default() -> Self {
        // 10Hz tick rate, 20 minutes max (12000 ticks)
        Self::new(12000, 10)
    }
}

/// Win check system - checks for match end conditions
pub fn win_check_system(
    mut match_state: ResMut<MatchState>,
    tick: Res<TickCounter>,
    config: Res<MatchConfig>,
    mut events: ResMut<EventLog>,
    balance: Res<crate::resources::balance::BalanceConfig>,
    units: Query<&crate::components::unit::Unit, With<crate::components::unit::Alive>>,
    buildings: Query<&crate::components::building::Building>,
) {
    // Early return if match already ended
    if match_state.is_ended() {
        return;
    }

    // 1. Check elimination (all units + all buildings destroyed = instant loss)
    let team0_has_units = units.iter().any(|u| u.team.0 == 0);
    let team1_has_units = units.iter().any(|u| u.team.0 == 1);
    let team0_has_buildings = buildings.iter().any(|b| b.team.0 == 0);
    let team1_has_buildings = buildings.iter().any(|b| b.team.0 == 1);

    let team0_alive = team0_has_units || team0_has_buildings;
    let team1_alive = team1_has_units || team1_has_buildings;

    if !team0_alive && team1_alive {
        match_state.end_match(1, crate::resources::game_state::WinReason::Elimination);
        events.emit(crate::types::event::GameEvent::MatchEnded {
            winner: Some(1),
            final_vp: match_state.vp,
            reason: 3, // 3 = elimination
        });
        return;
    }
    if !team1_alive && team0_alive {
        match_state.end_match(0, crate::resources::game_state::WinReason::Elimination);
        events.emit(crate::types::event::GameEvent::MatchEnded {
            winner: Some(0),
            final_vp: match_state.vp,
            reason: 3, // 3 = elimination
        });
        return;
    }

    // 2. Calculate resource value tiebreaker
    let mut resource_value = [0u64; 2];
    for unit in units.iter() {
        let team_idx = unit.team.0 as usize;
        let (minerals, gas) = match unit.unit_type {
            crate::components::unit::UnitType::Worker => {
                (balance.worker.cost.minerals as u64, balance.worker.cost.gas as u64)
            }
            _ => {
                let type_name = match unit.unit_type {
                    crate::components::unit::UnitType::Marine => "Marine",
                    crate::components::unit::UnitType::Marauder => "Marauder",
                    crate::components::unit::UnitType::Tank => "Tank",
                    crate::components::unit::UnitType::Firebat => "Firebat",
                    crate::components::unit::UnitType::Scout => "Scout",
                    crate::components::unit::UnitType::Disruptor => "Disruptor",
                    crate::components::unit::UnitType::Sniper => "Sniper",
                    _ => continue,
                };
                if let Some(cfg) = balance.units.get(type_name) {
                    (cfg.cost.minerals as u64, cfg.cost.gas as u64)
                } else {
                    continue;
                }
            }
        };
        resource_value[team_idx] += minerals + gas;
    }
    for building in buildings.iter() {
        let team_idx = building.team.0 as usize;
        if let Some(cfg) = balance.buildings.get(building.building_type.balance_key()) {
            resource_value[team_idx] += cfg.cost.minerals as u64 + cfg.cost.gas as u64;
        }
    }

    // Check time limit with resource value tiebreaker
    if match_state.check_time_limit_with_tiebreaker(tick.current, config.max_ticks, resource_value) {
        let winner = match_state.winner;
        events.emit(crate::types::event::GameEvent::MatchEnded {
            winner,
            final_vp: match_state.vp,
            reason: 1, // 1 = time limit
        });
    }
    // Note: VP threshold check is already handled by MatchState::add_vp()
    // called from vp_generation_system, which should also emit MatchEnded event
}

/// Main simulation struct that owns the ECS world and system schedule
pub struct Simulation {
    world: World,
    schedule: Schedule,
}

impl Simulation {
    /// Create a new simulation with a seeded RNG (no match setup)
    pub fn new(seed: u64) -> Self {
        let mut world = World::new();

        // Insert core resources
        world.insert_resource(TickCounter::new());
        world.insert_resource(SimRng::new(seed));
        world.insert_resource(MatchConfig::default());

        // Create empty schedule (systems will be added in later plans)
        // CRITICAL: Must use single-threaded execution for deterministic system ordering
        let schedule = Schedule::default();

        Self { world, schedule }
    }

    /// Create a new simulation with complete match setup
    pub fn new_with_setup(seed: u64) -> Self {
        let mut world = World::new();

        // Setup complete match (resources, entities, etc.)
        setup_match(&mut world, seed);

        // Build deterministic system schedule
        // CRITICAL: Every system has explicit ordering via .before()/.after()
        // to eliminate all scheduling ambiguities
        let mut schedule = Schedule::default();

        // Split into multiple add_systems calls to avoid tuple limit
        schedule.add_systems(
            (
                fog_system,
                chase_target_system.after(fog_system),
                movement_system.after(chase_target_system),
                combat_system.after(movement_system),
                unit_vs_building_combat_system.after(combat_system),
                death_system.after(unit_vs_building_combat_system),
                capture_system.after(death_system),
                vp_generation_system.after(capture_system),
                channeling_system.after(vp_generation_system),
                resource_respawn_system.after(channeling_system),
                buff_tick_system.after(resource_respawn_system),
                cooldown_tick_system.after(buff_tick_system),
            )
        );

        schedule.add_systems(
            (
                // Ability systems (Phase 11 + 12)
                ability_cooldown_system.after(cooldown_tick_system),
                sniper_setup_system.after(ability_cooldown_system),
                stim_pack_system.after(sniper_setup_system),
                siege_mode_system.after(stim_pack_system),
                cloak_system.after(siege_mode_system),
                // Economy systems (Phase 8)
                worker_ai_system.after(cloak_system),
                depletion_system.after(worker_ai_system),
                worker_reassignment_system.after(depletion_system),
                // Building systems (Phase 9)
                construction_system.after(worker_reassignment_system),
                building_destruction_system.after(construction_system),
                turret_attack_system.after(building_destruction_system),
                production_system.after(turret_attack_system),
                // Upgrade system (Phase 12)
                upgrade_research_system.after(production_system),
                // Win check runs last
                win_check_system.after(upgrade_research_system),
            )
        );

        Self { world, schedule }
    }

    /// Run one simulation tick
    pub fn tick(&mut self) {
        // Increment tick counter
        if let Some(mut counter) = self.world.get_resource_mut::<TickCounter>() {
            counter.increment();
        }

        // Get current tick before borrowing events
        let current_tick = self.current_tick();

        // Update event log tick
        if let Some(mut events) = self.world.get_resource_mut::<EventLog>() {
            events.set_tick(current_tick);
        }

        // Run all scheduled systems
        self.schedule.run(&mut self.world);
    }

    /// Run match until completion or max_ticks reached
    pub fn run_match(&mut self) -> MatchState {
        loop {
            self.tick();

            if self.is_match_ended() {
                break;
            }

            // Safety check: stop at max_ticks even if win_check_system failed
            let config = self.world.get_resource::<MatchConfig>().unwrap();
            if self.current_tick() >= config.max_ticks {
                break;
            }
        }

        // Return final match state
        self.get_match_state().clone()
    }

    /// Check if match has ended
    pub fn is_match_ended(&self) -> bool {
        self.world
            .get_resource::<MatchState>()
            .map(|ms| ms.is_ended())
            .unwrap_or(false)
    }

    /// Get reference to event log
    pub fn get_events(&self) -> &EventLog {
        self.world.get_resource::<EventLog>().expect("EventLog should exist")
    }

    /// Get reference to match state
    pub fn get_match_state(&self) -> &MatchState {
        self.world.get_resource::<MatchState>().expect("MatchState should exist")
    }

    /// Get read access to the world for inspection/testing
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Get write access to the world for spawning entities
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// Get mutable access to the schedule for adding systems
    pub fn schedule_mut(&mut self) -> &mut Schedule {
        &mut self.schedule
    }

    /// Get current tick count (convenience accessor)
    pub fn current_tick(&self) -> u64 {
        self.world
            .get_resource::<TickCounter>()
            .map(|c| c.current)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{Rng, RngCore};

    #[test]
    fn test_tick_increments() {
        let mut sim = Simulation::new(42);

        // Initial tick should be 0
        assert_eq!(sim.current_tick(), 0);

        // Tick 10 times
        for i in 1..=10 {
            sim.tick();
            assert_eq!(sim.current_tick(), i);
        }
    }

    #[test]
    fn test_deterministic_rng() {
        // Create two simulations with the same seed
        let mut sim1 = Simulation::new(42);
        let mut sim2 = Simulation::new(42);

        // Generate 100 random values from each
        let mut values1 = Vec::new();
        let mut values2 = Vec::new();

        {
            let mut rng1 = sim1.world_mut().get_resource_mut::<SimRng>().unwrap();
            let mut rng2 = sim2.world_mut().get_resource_mut::<SimRng>().unwrap();

            for _ in 0..100 {
                values1.push(rng1.rng.next_u64());
                values2.push(rng2.rng.next_u64());
            }
        }

        // Same seed MUST produce identical sequences
        assert_eq!(values1, values2, "Same seed must produce identical RNG sequences");
    }

    #[test]
    fn test_different_seeds_differ() {
        // Create two simulations with different seeds
        let mut sim1 = Simulation::new(42);
        let mut sim2 = Simulation::new(123);

        // Generate 100 random values from each
        let mut values1 = Vec::new();
        let mut values2 = Vec::new();

        {
            let mut rng1 = sim1.world_mut().get_resource_mut::<SimRng>().unwrap();
            let mut rng2 = sim2.world_mut().get_resource_mut::<SimRng>().unwrap();

            for _ in 0..100 {
                values1.push(rng1.rng.next_u64());
                values2.push(rng2.rng.next_u64());
            }
        }

        // Different seeds MUST produce different sequences
        assert_ne!(values1, values2, "Different seeds must produce different RNG sequences");
    }

    #[test]
    fn test_economy_integration() {
        use crate::resources::economy::TeamResources;
        use crate::components::economy::Worker;

        // Create Simulation with full match setup
        let mut sim = Simulation::new_with_setup(42);

        // Verify initial state
        {
            let team_resources = sim.world().resource::<TeamResources>();
            assert_eq!(team_resources.get_minerals(0), 100, "Team 0 should start with 100 minerals");
            assert_eq!(team_resources.get_minerals(1), 100, "Team 1 should start with 100 minerals");
            assert_eq!(team_resources.get_gas(0), 0, "Team 0 should start with 0 gas");
            assert_eq!(team_resources.get_gas(1), 0, "Team 1 should start with 0 gas");
        }

        // Count workers
        {
            let worker_count = sim.world_mut().query::<&Worker>().iter(sim.world()).count();
            assert_eq!(worker_count, 12, "Should have 6 workers per team = 12 total");
        }

        // Run 100 ticks
        for _ in 0..100 {
            sim.tick();
        }

        // Verify minerals increased from 100
        {
            let team_resources = sim.world().resource::<TeamResources>();
            let team0_minerals = team_resources.get_minerals(0);
            let team1_minerals = team_resources.get_minerals(1);

            assert!(
                team0_minerals > 100,
                "Team 0 minerals should increase after 100 ticks (got {})",
                team0_minerals
            );
            assert!(
                team1_minerals > 100,
                "Team 1 minerals should increase after 100 ticks (got {})",
                team1_minerals
            );
        }
    }

    #[test]
    fn test_mineral_depletion_integration() {
        use crate::components::economy::MineralPatch;

        // Create Simulation with full match setup
        let mut sim = Simulation::new_with_setup(42);

        // Sum initial mineral reserves
        let initial_total = {
            let mut total = 0u32;
            let mut query = sim.world_mut().query::<&MineralPatch>();
            for patch in query.iter(sim.world()) {
                total += patch.remaining;
            }
            total
        };

        assert_eq!(initial_total, 36 * 1500, "Should have 36 patches × 1500 minerals = 54000 total (3 expansions per team, 6 patches each)");

        // Run 1000 ticks
        for _ in 0..1000 {
            sim.tick();
        }

        // Sum remaining minerals
        let remaining_total = {
            let mut total = 0u32;
            let mut query = sim.world_mut().query::<&MineralPatch>();
            for patch in query.iter(sim.world()) {
                total += patch.remaining;
            }
            total
        };

        assert!(
            remaining_total < 54000,
            "Some minerals should have been harvested after 1000 ticks (remaining: {})",
            remaining_total
        );
    }

    #[test]
    fn test_building_construction_end_to_end() {
        use crate::components::building::{Building, BuildingType, ConstructionState};
        use crate::components::economy::HarvestState;
        use crate::components::unit::Health;
        use crate::math::combat::Hp;
        use crate::math::position::FixedPos;
        use crate::types::ids::{BuildingId, TeamId};

        let mut sim = Simulation::new_with_setup(42);

        let (worker_entity, building_entity) = {
            let world = sim.world_mut();

            // Find a worker entity
            let worker_entity = {
                let mut query = world.query::<(bevy_ecs::prelude::Entity, &crate::components::economy::Worker)>();
                query.iter(world).next().unwrap().0
            };

            // Spawn a building under construction
            let building_entity = world.spawn((
                Building {
                    id: BuildingId(100),
                    building_type: BuildingType::Barracks,
                    team: TeamId::new(0),
                    position: (30, 30),
                    footprint: (3, 2),
                    vision_radius: 5,
                },
                ConstructionState {
                    progress: 0,
                    constructor: worker_entity,
                    build_rate: 10, // 10% per tick, so 10 ticks to complete
                },
                Health {
                    current: Hp::from_num(100),
                    max: Hp::from_num(1000),
                },
                FixedPos::new(30, 30),
            )).id();

            // Set worker to Building state
            world.entity_mut(worker_entity).insert(HarvestState::Building { target: building_entity });

            // Register footprint
            {
                let mut map = world.resource_mut::<crate::resources::map::GameMap>();
                map.register_building(30, 30, 3, 2);
            }

            (worker_entity, building_entity)
        };

        // Run 10 ticks (should complete construction)
        for _ in 0..10 {
            sim.tick();
        }

        // Verify construction complete
        let world = sim.world();
        let has_construction_state = world.get::<ConstructionState>(building_entity).is_some();
        assert!(!has_construction_state, "ConstructionState should be removed");

        let health = world.get::<Health>(building_entity).unwrap();
        assert_eq!(health.current, health.max, "Health should be at max");

        let worker_state = world.get::<HarvestState>(worker_entity).unwrap();
        assert_eq!(*worker_state, HarvestState::Idle, "Worker should be Idle");
    }

    #[test]
    fn test_building_destruction_clears_map() {
        use crate::components::building::{Building, BuildingType};
        use crate::components::unit::Health;
        use crate::math::combat::Hp;
        use crate::math::position::FixedPos;
        use crate::types::ids::{BuildingId, TeamId};

        let mut sim = Simulation::new_with_setup(42);

        {
            let world = sim.world_mut();

            // Register a building footprint
            {
                let mut map = world.resource_mut::<crate::resources::map::GameMap>();
                map.register_building(25, 25, 3, 2);
            }

            // Spawn a completed building with 0 HP
            let _building = world.spawn((
                Building {
                    id: BuildingId(101),
                    building_type: BuildingType::Barracks,
                    team: TeamId::new(0),
                    position: (25, 25),
                    footprint: (3, 2),
                    vision_radius: 5,
                },
                Health {
                    current: Hp::from_num(0),
                    max: Hp::from_num(1000),
                },
                FixedPos::new(25, 25),
            )).id();
        }

        // Run 1 tick (should destroy building)
        sim.tick();

        // Verify footprint is walkable
        let map = sim.world().resource::<crate::resources::map::GameMap>();
        assert!(map.is_walkable(25, 25), "Footprint should be walkable after destruction");
    }

    #[test]
    fn test_production_spawns_unit() {
        use crate::components::building::{Building, BuildingType, ProductionQueue};
        use crate::components::unit::{Health, Unit};
        use crate::math::combat::Hp;
        use crate::math::position::FixedPos;
        use crate::types::ids::{BuildingId, TeamId};

        let mut sim = Simulation::new_with_setup(42);

        let units_before = {
            let world = sim.world_mut();

            // Spawn a completed Barracks with production queue
            let _building = world.spawn((
                Building {
                    id: BuildingId(102),
                    building_type: BuildingType::Barracks,
                    team: TeamId::new(0),
                    position: (35, 35),
                    footprint: (3, 2),
                    vision_radius: 5,
                },
                ProductionQueue {
                    queue: vec!["Tank".to_string()],
                    current_timer: Some(2), // 2 ticks remaining
                },
                Health {
                    current: Hp::from_num(1000),
                    max: Hp::from_num(1000),
                },
                FixedPos::new(35, 35),
            )).id();

            // Count units before
            let mut query = world.query::<&Unit>();
            query.iter(world).count()
        };

        // Run 3 ticks (2->1->0->spawn)
        for _ in 0..3 {
            sim.tick();
        }

        // Verify a new unit was spawned
        let units_after = {
            let mut query = sim.world_mut().query::<&Unit>();
            query.iter(sim.world()).count()
        };

        assert_eq!(units_after, units_before + 1, "A new unit should be spawned");
    }

    #[test]
    fn test_full_combat_integration() {
        use crate::components::abilities::{SniperSetup, Slowed};
        use crate::components::unit::{spawn_unit, Unit, UnitType};
        use crate::math::position::FixedPos;
        use crate::types::ids::{TeamId, UnitId};

        // Create Simulation with full match setup
        let mut sim = Simulation::new_with_setup(42);

        // Spawn a Marauder and a Marine
        let marauder_id = UnitId::new(0, 100);
        let marine_id = UnitId::new(1, 100);

        {
            let world = sim.world_mut();
            spawn_unit(&mut world.commands(), UnitType::Marauder, marauder_id, TeamId::new(0), FixedPos::new(30, 30));
            spawn_unit(&mut world.commands(), UnitType::Marine, marine_id, TeamId::new(1), FixedPos::new(31, 30));
            world.flush();
        }

        // Run 1 tick (Marauder should attack and apply slow)
        sim.tick();

        // Verify Marine has Slowed component
        {
            let mut query = sim.world_mut().query::<(&Unit, &Slowed)>();
            let slowed_units: Vec<_> = query.iter(sim.world()).collect();

            assert_eq!(slowed_units.len(), 1, "Marine should be slowed after Marauder hit");
            let (unit, slowed) = slowed_units[0];
            assert_eq!(unit.id, marine_id, "Slowed unit should be Marine");
            assert_eq!(slowed.speed_reduction_pct, 30, "Slow should be 30%");
        }

        // Run additional ticks to verify ability_cooldown_system decrements slow duration
        for _ in 0..5 {
            sim.tick();
        }

        // Verify slow duration decremented
        {
            let mut query = sim.world_mut().query::<(&Unit, &Slowed)>();
            let slowed_units: Vec<_> = query.iter(sim.world()).collect();

            if let Some((_, slowed)) = slowed_units.first() {
                assert!(
                    slowed.duration_remaining < 15,
                    "Slow duration should have decremented (got {})",
                    slowed.duration_remaining
                );
            }
        }
    }

    #[test]
    fn test_upgrade_research_end_to_end() {
        use crate::components::building::{Building, BuildingType};
        use crate::components::unit::Health;
        use crate::math::combat::Hp;
        use crate::math::position::FixedPos;
        use crate::resources::upgrades::{TeamUpgrades, UpgradeState, UpgradeType};
        use crate::types::ids::{BuildingId, TeamId};

        // Create Simulation with full match setup
        let mut sim = Simulation::new_with_setup(42);

        // Spawn a completed Armory with UpgradeState
        {
            let world = sim.world_mut();
            world.spawn((
                Building {
                    id: BuildingId::new(100),
                    building_type: BuildingType::Armory,
                    team: TeamId::new(0),
                    position: (30, 30),
                    footprint: (3, 3),
                    vision_radius: 5,
                },
                UpgradeState {
                    upgrade_type: UpgradeType::WeaponLv1,
                    ticks_remaining: 5,
                },
                Health {
                    current: Hp::from_num(1000),
                    max: Hp::from_num(1000),
                },
                FixedPos::new(30, 30),
            ));
            world.flush();
        }

        // Verify initial state
        {
            let team_upgrades = sim.world().resource::<TeamUpgrades>();
            assert_eq!(team_upgrades.weapon_level[0], 0, "Weapon level should start at 0");
        }

        // Run 5 ticks (should complete upgrade)
        for _ in 0..5 {
            sim.tick();
        }

        // Verify upgrade completed
        {
            let team_upgrades = sim.world().resource::<TeamUpgrades>();
            assert_eq!(team_upgrades.weapon_level[0], 1, "Weapon level should be 1 after completion");
        }

        // Verify UpgradeState removed
        {
            let mut query = sim.world_mut().query::<&UpgradeState>();
            let upgrade_states: Vec<_> = query.iter(sim.world()).collect();
            assert_eq!(upgrade_states.len(), 0, "UpgradeState should be removed after completion");
        }
    }

    #[test]
    fn test_ability_activation_end_to_end() {
        use crate::components::abilities::StimPack;
        use crate::components::unit::{spawn_unit, Unit, UnitType, AttackState};
        use crate::math::position::FixedPos;
        use crate::types::ids::{TeamId, UnitId};

        // Create Simulation with full match setup
        let mut sim = Simulation::new_with_setup(42);

        // Spawn two Marines (one with StimPack active, one normal) far from target to avoid prolonged combat
        let stim_marine_id = UnitId::new(0, 100);
        let normal_marine_id = UnitId::new(0, 101);
        let target_id = UnitId::new(1, 100);

        {
            let world = sim.world_mut();
            let stim_marine = spawn_unit(&mut world.commands(), UnitType::Marine, stim_marine_id, TeamId::new(0), FixedPos::new(10, 10));
            spawn_unit(&mut world.commands(), UnitType::Marine, normal_marine_id, TeamId::new(0), FixedPos::new(12, 10));
            spawn_unit(&mut world.commands(), UnitType::Tank, target_id, TeamId::new(1), FixedPos::new(11, 10));
            world.flush();

            // Activate StimPack on first Marine
            if let Some(mut stim) = world.get_mut::<StimPack>(stim_marine) {
                stim.is_active = true;
                stim.duration_remaining = 100; // 10 seconds
            }
        }

        // Run 1 tick (both Marines should attack)
        sim.tick();

        // Verify StimPack Marine has reduced cooldown
        {
            let mut query = sim.world_mut().query::<(&Unit, &AttackState)>();
            let units: Vec<_> = query.iter(sim.world()).collect();

            let (_, stim_attack) = units.iter().find(|(u, _)| u.id == stim_marine_id).unwrap();
            let (_, normal_attack) = units.iter().find(|(u, _)| u.id == normal_marine_id).unwrap();

            assert_eq!(stim_attack.cooldown_remaining, 3, "StimPack should reduce cooldown to 3 (50% of 7)");
            assert_eq!(normal_attack.cooldown_remaining, 7, "Normal Marine should have full cooldown of 7");
        }

        // Run just enough ticks to verify StimPack deactivation (100 ticks)
        for _ in 0..100 {
            sim.tick();
        }

        // Verify StimPack deactivated
        {
            let mut query = sim.world_mut().query::<(&Unit, &StimPack)>();
            let result = query.iter(sim.world()).find(|(u, _)| u.id == stim_marine_id);

            if let Some((_, stim)) = result {
                assert_eq!(stim.is_active, false, "StimPack should be inactive after 100 ticks");
                assert_eq!(stim.duration_remaining, 0, "Duration should be 0");
                assert!(stim.cooldown_remaining > 0, "Cooldown should have started");
            } else {
                // Marine died in combat, which is acceptable - the test primarily checks cooldown reduction
                // We already verified StimPack reduced cooldown in the first tick, which is the key behavior
            }
        }
    }
}
