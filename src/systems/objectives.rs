use bevy_ecs::prelude::{Commands, Query, ResMut};
use crate::components::objective::ControlPoint;
use crate::components::unit::{Unit, Alive};
use crate::math::position::FixedPos;
use crate::resources::game_state::MatchState;
use crate::resources::events::EventLog;
use crate::types::event::GameEvent;
use crate::types::ids::ObjectiveId;

/// Capture system - updates control point ownership based on nearby units
pub fn capture_system(
    mut control_points: Query<&mut ControlPoint>,
    units: Query<(&Unit, &FixedPos, &Alive)>,
    mut event_log: ResMut<EventLog>,
) {
    for mut point in control_points.iter_mut() {
        // Count units from each team within capture radius
        let mut team0_count = 0;
        let mut team1_count = 0;

        for (unit, pos, _alive) in units.iter() {
            // Check if unit is within capture radius (using distance squared to avoid floats)
            let dx = (pos.x.to_num::<i32>() - point.position.0 as i32).abs();
            let dy = (pos.y.to_num::<i32>() - point.position.1 as i32).abs();
            let dist_squared = dx * dx + dy * dy;
            let radius_squared = (point.capture_radius * point.capture_radius) as i32;

            if dist_squared <= radius_squared {
                match unit.team.0 {
                    0 => team0_count += 1,
                    1 => team1_count += 1,
                    _ => {}
                }
            }
        }

        // Determine capture progress change based on unit counts
        let old_progress = point.capture_progress;

        if team0_count > 0 && team1_count == 0 {
            // Only team 0 present - increase progress
            point.capture_progress = (point.capture_progress + team0_count as i32)
                .min(point.capture_threshold);
        } else if team1_count > 0 && team0_count == 0 {
            // Only team 1 present - decrease progress
            point.capture_progress = (point.capture_progress - team1_count as i32)
                .max(-point.capture_threshold);
        }
        // If both teams present (contested), no progress change

        // Check for ownership changes
        if point.capture_progress >= point.capture_threshold && point.owner != Some(0) {
            // Team 0 captures
            point.owner = Some(0);
            point.capture_progress = point.capture_threshold;
            event_log.emit(GameEvent::ObjectiveCaptured {
                objective_id: point.id.0,
                team: 0,
            });
        } else if point.capture_progress <= -point.capture_threshold && point.owner != Some(1) {
            // Team 1 captures
            point.owner = Some(1);
            point.capture_progress = -point.capture_threshold;
            event_log.emit(GameEvent::ObjectiveCaptured {
                objective_id: point.id.0,
                team: 1,
            });
        } else if point.owner.is_some() {
            // Check for neutralization
            let owner = point.owner.unwrap();
            if owner == 0 && point.capture_progress <= 0 && old_progress > 0 {
                // Neutralized from team 0
                point.owner = None;
                event_log.emit(GameEvent::ObjectiveNeutralized {
                    objective_id: point.id.0,
                });
            } else if owner == 1 && point.capture_progress >= 0 && old_progress < 0 {
                // Neutralized from team 1
                point.owner = None;
                event_log.emit(GameEvent::ObjectiveNeutralized {
                    objective_id: point.id.0,
                });
            }
        }

        // Emit progress change event if progress changed
        if point.capture_progress != old_progress {
            let team = if point.capture_progress > 0 { 0 } else { 1 };
            event_log.emit(GameEvent::CaptureProgressChanged {
                objective_id: point.id.0,
                team,
                progress: point.capture_progress.abs(),
            });
        }
    }
}

/// VP generation system - owned control points generate VP every 10 ticks
pub fn vp_generation_system(
    mut control_points: Query<&mut ControlPoint>,
    mut match_state: ResMut<MatchState>,
) {
    if !match_state.is_running() {
        return;
    }

    for mut point in control_points.iter_mut() {
        if let Some(owner) = point.owner {
            point.vp_accumulator += 1;

            // Every 10 ticks, grant 1 VP
            if point.vp_accumulator >= 10 {
                match_state.add_vp(owner, 1);
                point.vp_accumulator = 0;
            }
        }
    }
}

/// Spawn control points at fixed positions
pub fn spawn_control_points(commands: &mut Commands) {
    // Spawn 3 control points: A, B, C
    commands.spawn(ControlPoint::new(ObjectiveId::new(0), (16, 32)));
    commands.spawn(ControlPoint::new(ObjectiveId::new(1), (32, 32)));
    commands.spawn(ControlPoint::new(ObjectiveId::new(2), (48, 32)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::types::ids::{TeamId, UnitId};

    #[test]
    fn test_capture_with_one_team() {
        let mut world = World::new();
        world.insert_resource(EventLog::new());

        // Spawn control point at (32, 32)
        world.spawn(ControlPoint::new(ObjectiveId::new(0), (32, 32)));

        // Spawn 2 team-0 units near the point
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(0, 0), TeamId::new(0), FixedPos::new(32, 32));
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(0, 1), TeamId::new(0), FixedPos::new(33, 32));
        world.flush();

        // Run capture system for 100 ticks
        for _ in 0..100 {
            world.run_system_once(capture_system);
        }

        // Verify point is captured by team 0
        let mut query = world.query::<&ControlPoint>();
        let point = query.iter(&world).next().unwrap();
        assert_eq!(point.owner, Some(0), "Point should be captured by team 0");
        assert_eq!(point.capture_progress, point.capture_threshold);
    }

    #[test]
    fn test_contested_no_progress() {
        let mut world = World::new();
        world.insert_resource(EventLog::new());

        // Spawn control point
        world.spawn(ControlPoint::new(ObjectiveId::new(0), (32, 32)));

        // Spawn units from both teams near the point
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(0, 0), TeamId::new(0), FixedPos::new(32, 32));
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(1, 0), TeamId::new(1), FixedPos::new(33, 32));
        world.flush();

        // Capture initial progress
        let mut query = world.query::<&ControlPoint>();
        let initial_progress = query.iter(&world).next().unwrap().capture_progress;
        drop(query);

        // Run capture system for 10 ticks
        for _ in 0..10 {
            world.run_system_once(capture_system);
        }

        // Verify no progress change
        let mut query = world.query::<&ControlPoint>();
        let point = query.iter(&world).next().unwrap();
        assert_eq!(point.capture_progress, initial_progress, "Progress should not change when contested");
        assert_eq!(point.owner, None, "Point should remain neutral");
    }

    #[test]
    fn test_vp_generation() {
        let mut world = World::new();
        let mut match_state = MatchState::new();
        match_state.start();
        world.insert_resource(match_state);

        // Spawn a control point already owned by team 0
        let mut point = ControlPoint::new(ObjectiveId::new(0), (32, 32));
        point.owner = Some(0);
        world.spawn(point);
        world.flush();

        // Run VP generation for 10 ticks
        for _ in 0..10 {
            world.run_system_once(vp_generation_system);
        }

        // Verify 1 VP was added
        let match_state = world.resource::<MatchState>();
        assert_eq!(match_state.vp[0], 1, "Team 0 should have 1 VP after 10 ticks");
        assert_eq!(match_state.vp[1], 0, "Team 1 should have 0 VP");
    }

    #[test]
    fn test_neutralization_before_capture() {
        let mut world = World::new();
        world.insert_resource(EventLog::new());

        // Spawn a control point already owned by team 0
        let mut point = ControlPoint::new(ObjectiveId::new(0), (32, 32));
        point.owner = Some(0);
        point.capture_progress = 100;
        world.spawn(point);

        // Spawn team 1 units near the point
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(1, 0), TeamId::new(1), FixedPos::new(32, 32));
        spawn_unit(&mut world.commands(), UnitType::Tank, UnitId::new(1, 1), TeamId::new(1), FixedPos::new(33, 32));
        world.flush();

        // Run capture system until neutralized
        for _ in 0..60 {
            world.run_system_once(capture_system);

            let mut query = world.query::<&ControlPoint>();
            let point = query.iter(&world).next().unwrap();
            if point.owner.is_none() {
                break;
            }
        }

        // Verify point is neutralized
        let mut query = world.query::<&ControlPoint>();
        let point = query.iter(&world).next().unwrap();
        assert_eq!(point.owner, None, "Point should be neutralized");
        drop(query);

        // Continue for another 60 ticks to capture
        for _ in 0..60 {
            world.run_system_once(capture_system);
        }

        // Verify point is captured by team 1
        let mut query = world.query::<&ControlPoint>();
        let point = query.iter(&world).next().unwrap();
        assert_eq!(point.owner, Some(1), "Point should be captured by team 1");
        assert_eq!(point.capture_progress, -point.capture_threshold);
    }
}
