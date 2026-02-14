use bevy_ecs::prelude::{Entity, Query, ResMut, With};
use crate::components::economy::{GasGeyser, HarvestState, MineralPatch, Worker};
use crate::components::unit::Unit;
use crate::math::position::FixedPos;
use crate::resources::events::EventLog;
use crate::types::event::GameEvent;

/// Depletion system - detects and marks depleted mineral patches, emits events
pub fn depletion_system(
    mut mineral_patches: Query<(Entity, &mut MineralPatch)>,
    mut event_log: ResMut<EventLog>,
) {
    for (_, mut patch) in mineral_patches.iter_mut() {
        // Check if patch just became depleted
        if patch.remaining == 0 && !patch.depleted {
            // Mark as depleted to prevent duplicate events
            patch.depleted = true;

            // Emit MineralPatchDepleted event (LOD1)
            event_log.emit(GameEvent::MineralPatchDepleted {
                position: (patch.position.0 as u16, patch.position.1 as u16),
            });
        }
    }
}

/// Worker reassignment system - reassigns workers from depleted patches to Idle
pub fn worker_reassignment_system(
    mut workers: Query<(Entity, &Unit, &FixedPos, &mut HarvestState), With<Worker>>,
    mineral_patches: Query<(Entity, &MineralPatch)>,
    _gas_geysers: Query<(Entity, &GasGeyser)>,
    mut event_log: ResMut<EventLog>,
) {
    for (_, unit, worker_pos, mut state) in workers.iter_mut() {
        let should_reassign = match &*state {
            HarvestState::MoveToResource { target } => {
                // Check if target is depleted
                if let Ok((_, patch)) = mineral_patches.get(*target) {
                    patch.is_depleted()
                } else {
                    false
                }
            }
            HarvestState::Harvesting { target, .. } => {
                // Check if target is depleted
                if let Ok((_, patch)) = mineral_patches.get(*target) {
                    patch.is_depleted()
                } else {
                    false
                }
            }
            _ => false,
        };

        if should_reassign {
            // Emit WorkerReassigned event
            event_log.emit(GameEvent::WorkerReassigned {
                unit_id: unit.id,
                new_target_pos: (worker_pos.x.to_num::<u16>(), worker_pos.y.to_num::<u16>()),
            });

            // Transition to Idle
            *state = HarvestState::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::system::RunSystemOnce;
    use bevy_ecs::world::World;
    use crate::components::unit::UnitType;
    use crate::types::ids::{TeamId, UnitId};
    use crate::components::economy::{Worker, CarriedCargo};
    use crate::resources::economy::TeamResources;

    use crate::resources::balance::BalanceConfig;

    /// Helper to set up test world with all required resources
    fn setup_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(EventLog::new());
        world.insert_resource(BalanceConfig::load());
        world.insert_resource(TeamResources::default());
        world
    }

    #[test]
    fn test_depleted_patch_triggers_event() {
        let mut world = setup_test_world();

        // Spawn a depleted mineral patch
        world.spawn((
            MineralPatch::new(0, (10, 10)),  // remaining = 0
            FixedPos::new(10, 10),
        ));

        // Run depletion system
        world.run_system_once(depletion_system).unwrap();

        // Verify event was emitted
        let event_log = world.resource::<EventLog>();
        let events = event_log.all_events();
        assert_eq!(events.len(), 1, "Should emit exactly one depletion event");

        match &events[0].event {
            GameEvent::MineralPatchDepleted { position } => {
                assert_eq!(*position, (10, 10), "Event should have correct position");
            }
            _ => panic!("Expected MineralPatchDepleted event"),
        }

        // Run depletion system again - should NOT emit duplicate event
        world.run_system_once(depletion_system).unwrap();
        let event_log = world.resource::<EventLog>();
        let events = event_log.all_events();
        assert_eq!(events.len(), 1, "Should not emit duplicate depletion event");
    }

    #[test]
    fn test_worker_reassigned_from_depleted() {
        let mut world = setup_test_world();

        // Spawn a depleted mineral patch
        let patch_entity = world.spawn((
            MineralPatch::new(0, (15, 10)),  // remaining = 0, will be marked depleted
            FixedPos::new(15, 10),
        )).id();

        // Mark it as depleted manually (simulates depletion_system already ran)
        {
            let mut query = world.query::<&mut MineralPatch>();
            let mut patch = query.get_mut(&mut world, patch_entity).unwrap();
            patch.depleted = true;
        }

        // Spawn worker in MoveToResource state targeting the depleted patch
        let worker_id = UnitId::new(0, 0);
        let team = TeamId::new(0);
        world.spawn((
            Unit {
                unit_type: UnitType::Worker,
                id: worker_id,
                team,
            },
            Worker,
            FixedPos::new(10, 10),
            HarvestState::MoveToResource { target: patch_entity },
            CarriedCargo::default(),
        ));

        // Run worker reassignment system
        world.run_system_once(worker_reassignment_system).unwrap();

        // Verify worker was reassigned to Idle
        let mut query = world.query::<&HarvestState>();
        let state = query.iter(&world).next().unwrap();
        assert!(
            matches!(state, HarvestState::Idle),
            "Worker should be reassigned to Idle, got {:?}",
            state
        );

        // Verify WorkerReassigned event was emitted
        let event_log = world.resource::<EventLog>();
        let events = event_log.all_events();
        assert_eq!(events.len(), 1, "Should emit WorkerReassigned event");

        match &events[0].event {
            GameEvent::WorkerReassigned { unit_id, .. } => {
                assert_eq!(*unit_id, worker_id, "Event should reference correct worker");
            }
            _ => panic!("Expected WorkerReassigned event"),
        }
    }

    #[test]
    fn test_worker_harvesting_depleted_reassigned() {
        let mut world = setup_test_world();

        // Spawn a depleted mineral patch
        let patch_entity = world.spawn((
            MineralPatch::new(0, (15, 10)),
            FixedPos::new(15, 10),
        )).id();

        // Mark it as depleted
        {
            let mut query = world.query::<&mut MineralPatch>();
            let mut patch = query.get_mut(&mut world, patch_entity).unwrap();
            patch.depleted = true;
        }

        // Spawn worker in Harvesting state targeting the depleted patch
        let worker_id = UnitId::new(0, 0);
        let team = TeamId::new(0);
        world.spawn((
            Unit {
                unit_type: UnitType::Worker,
                id: worker_id,
                team,
            },
            Worker,
            FixedPos::new(15, 10),
            HarvestState::Harvesting {
                target: patch_entity,
                ticks_remaining: 5,
            },
            CarriedCargo::default(),
        ));

        // Run worker reassignment system
        world.run_system_once(worker_reassignment_system).unwrap();

        // Verify worker was reassigned to Idle
        let mut query = world.query::<&HarvestState>();
        let state = query.iter(&world).next().unwrap();
        assert!(
            matches!(state, HarvestState::Idle),
            "Worker in Harvesting state should be reassigned to Idle when patch depletes"
        );
    }

    #[test]
    fn test_non_depleted_patch_no_reassignment() {
        let mut world = setup_test_world();

        // Spawn a NON-depleted mineral patch
        let patch_entity = world.spawn((
            MineralPatch::new(500, (15, 10)),  // remaining = 500
            FixedPos::new(15, 10),
        )).id();

        // Spawn worker in MoveToResource state targeting the patch
        let worker_id = UnitId::new(0, 0);
        let team = TeamId::new(0);
        world.spawn((
            Unit {
                unit_type: UnitType::Worker,
                id: worker_id,
                team,
            },
            Worker,
            FixedPos::new(10, 10),
            HarvestState::MoveToResource { target: patch_entity },
            CarriedCargo::default(),
        ));

        // Run worker reassignment system
        world.run_system_once(worker_reassignment_system).unwrap();

        // Verify worker stays in MoveToResource state
        let mut query = world.query::<&HarvestState>();
        let state = query.iter(&world).next().unwrap();
        assert!(
            matches!(state, HarvestState::MoveToResource { .. }),
            "Worker should stay in MoveToResource for non-depleted patch"
        );

        // Verify no events emitted
        let event_log = world.resource::<EventLog>();
        assert_eq!(event_log.all_events().len(), 0, "Should not emit any events");
    }
}
