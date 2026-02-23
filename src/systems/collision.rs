use bevy_ecs::prelude::{Entity, Query, Res, ResMut, With};
use std::collections::HashMap;

use crate::components::unit::{Alive, Unit};
use crate::math::position::{FixedPos, Pos};
use crate::resources::map::GameMap;
use crate::resources::occupancy::OccupancyGrid;

/// Rebuild the OccupancyGrid each tick from alive unit positions.
/// Runs early in the schedule (after fog) to provide a fresh spatial lookup
/// for pathfinding and auto-attack systems in later plans.
pub fn rebuild_occupancy_grid_system(
    query: Query<(Entity, &Unit, &FixedPos), With<Alive>>,
    mut grid: ResMut<OccupancyGrid>,
) {
    grid.clear();
    for (entity, _unit, pos) in query.iter() {
        let tile_x = pos.x.to_num::<i32>().max(0) as usize;
        let tile_y = pos.y.to_num::<i32>().max(0) as usize;
        grid.insert((tile_x, tile_y), entity);
    }
}

/// Post-movement collision separation — nudges overlapping units apart each tick.
///
/// Determinism is guaranteed by sorting all units by UnitId before processing.
/// Displacement is capped at 0.5 tiles per tick to prevent visual teleportation.
/// Units are never pushed into unwalkable tiles.
pub fn collision_separation_system(
    mut units: Query<(Entity, &Unit, &mut FixedPos), With<Alive>>,
    map: Res<GameMap>,
) {
    // 1. Collect into snapshot sorted by UnitId for determinism
    let mut snapshot: Vec<(Entity, crate::types::ids::UnitId, Pos, Pos)> = units
        .iter()
        .map(|(e, u, p)| (e, u.id, p.x, p.y))
        .collect();
    snapshot.sort_by_key(|&(_, id, _, _)| id);

    // 2. Group units by integer tile
    let mut tile_groups: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (idx, &(_, _, x, y)) in snapshot.iter().enumerate() {
        let tile_x = x.to_num::<i32>().max(0) as usize;
        let tile_y = y.to_num::<i32>().max(0) as usize;
        tile_groups.entry((tile_x, tile_y)).or_default().push(idx);
    }

    // 3. Compute displacements for overlapping units
    let min_dist = Pos::from_num(0.8_f32);
    let min_dist_sq = min_dist * min_dist; // 0.64
    let max_displacement = Pos::from_num(0.5_f32);
    let nudge_offset = Pos::from_num(0.1_f32);
    let zero = Pos::from_num(0);

    let mut displacements: Vec<(Pos, Pos)> = vec![(zero, zero); snapshot.len()];

    for (_tile, indices) in &tile_groups {
        if indices.len() < 2 {
            continue;
        }

        // Pairwise separation within tile group
        for i in 0..indices.len() {
            for j in (i + 1)..indices.len() {
                let idx_a = indices[i];
                let idx_b = indices[j];

                let (_, id_a, ax, ay) = snapshot[idx_a];
                let (_, id_b, bx, by) = snapshot[idx_b];

                let dx = bx - ax;
                let dy = by - ay;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq >= min_dist_sq {
                    continue; // Far enough apart
                }

                if dist_sq > zero {
                    // Units are close but not exactly overlapping
                    let dist = dist_sq.sqrt();
                    let overlap = min_dist - dist;
                    let half_overlap = overlap / Pos::from_num(2);

                    // Normalized direction from A to B
                    let nx = dx / dist;
                    let ny = dy / dist;

                    // A moves away from B (negative direction), B moves away from A (positive)
                    displacements[idx_a].0 -= nx * half_overlap;
                    displacements[idx_a].1 -= ny * half_overlap;
                    displacements[idx_b].0 += nx * half_overlap;
                    displacements[idx_b].1 += ny * half_overlap;
                } else {
                    // Exactly overlapping: deterministic tiebreak by UnitId
                    // Lower UnitId gets (+0.1, 0), higher gets (-0.1, 0)
                    if id_a < id_b {
                        displacements[idx_a].0 += nudge_offset;
                        displacements[idx_b].0 -= nudge_offset;
                    } else {
                        displacements[idx_a].0 -= nudge_offset;
                        displacements[idx_b].0 += nudge_offset;
                    }
                }
            }
        }
    }

    // 4. Cap displacement magnitude and apply
    for (idx, (ref mut ddx, ref mut ddy)) in displacements.iter_mut().enumerate() {
        if *ddx == zero && *ddy == zero {
            continue;
        }

        // Cap magnitude at max_displacement (0.5)
        let mag_sq = *ddx * *ddx + *ddy * *ddy;
        let max_sq = max_displacement * max_displacement;
        if mag_sq > max_sq {
            let mag = mag_sq.sqrt();
            *ddx = *ddx * max_displacement / mag;
            *ddy = *ddy * max_displacement / mag;
        }

        let (entity, _, ox, oy) = snapshot[idx];
        let new_x = ox + *ddx;
        let new_y = oy + *ddy;

        // Walkability check on target tile
        let tile_x = new_x.to_num::<i32>().max(0) as usize;
        let tile_y = new_y.to_num::<i32>().max(0) as usize;

        if !map.is_walkable(tile_x, tile_y) {
            continue; // Don't push into unwalkable tile
        }

        // Apply displacement
        if let Ok((_, _, mut pos)) = units.get_mut(entity) {
            pos.x = new_x;
            pos.y = new_y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::math::position::Pos;
    use crate::resources::map::GameMap;
    use crate::resources::occupancy::OccupancyGrid;
    use crate::types::ids::{TeamId, UnitId};

    /// Helper: create a test world with required resources
    fn create_test_world() -> World {
        let mut world = World::new();
        world.insert_resource(GameMap::new(64, 64));
        world.insert_resource(OccupancyGrid::new());
        world.insert_resource(crate::resources::events::EventLog::new());
        world
    }

    #[test]
    fn test_collision_nudges_overlapping_units() {
        let mut world = create_test_world();

        // Spawn two units at exactly the same position
        let id_a = UnitId::new(0, 0);
        let id_b = UnitId::new(0, 1);
        let team = TeamId::new(0);
        let pos = FixedPos::new(30, 30);

        spawn_unit(&mut world.commands(), UnitType::Marine, id_a, team, pos);
        spawn_unit(&mut world.commands(), UnitType::Marine, id_b, team, pos);
        world.flush();

        // Record positions before
        let positions_before: Vec<_> = {
            let mut q = world.query::<(&Unit, &FixedPos)>();
            q.iter(&world).map(|(u, p)| (u.id, p.x, p.y)).collect()
        };

        // Run collision system
        world.run_system_once(collision_separation_system).unwrap();

        // Check positions after
        let mut q = world.query::<(&Unit, &FixedPos)>();
        let positions_after: Vec<_> = q.iter(&world).map(|(u, p)| (u.id, p.x, p.y)).collect();

        // Units should no longer be at the same position
        let pos_a = positions_after.iter().find(|(id, _, _)| *id == id_a).unwrap();
        let pos_b = positions_after.iter().find(|(id, _, _)| *id == id_b).unwrap();

        assert!(
            pos_a.1 != pos_b.1 || pos_a.2 != pos_b.2,
            "Units should have been nudged apart. A=({}, {}), B=({}, {})",
            pos_a.1, pos_a.2, pos_b.1, pos_b.2
        );

        // Verify they actually moved from original position
        let orig_a = positions_before.iter().find(|(id, _, _)| *id == id_a).unwrap();
        assert!(
            pos_a.1 != orig_a.1 || pos_a.2 != orig_a.2,
            "Unit A should have moved"
        );
    }

    #[test]
    fn test_collision_respects_walkability() {
        let mut world = World::new();
        let mut map = GameMap::new(64, 64);

        // Place obstacles around tile (1, 30) so nudging left would be unwalkable
        map.set_obstacle(0, 30);
        map.set_obstacle(0, 29);
        map.set_obstacle(0, 31);

        world.insert_resource(map);
        world.insert_resource(OccupancyGrid::new());
        world.insert_resource(crate::resources::events::EventLog::new());

        // Spawn two units near the edge: one at (1, 30) exactly overlapping
        let id_a = UnitId::new(0, 0);
        let id_b = UnitId::new(0, 1);
        let team = TeamId::new(0);

        // Place both at (1, 30), exactly the same position
        let pos = FixedPos::new(1, 30);
        spawn_unit(&mut world.commands(), UnitType::Marine, id_a, team, pos);
        spawn_unit(&mut world.commands(), UnitType::Marine, id_b, team, pos);
        world.flush();

        // Run collision
        world.run_system_once(collision_separation_system).unwrap();

        // Verify no unit was pushed into unwalkable tile
        // Collect positions first to avoid borrow conflicts
        let positions: Vec<(Pos, Pos)> = {
            let mut q = world.query::<(&Unit, &FixedPos)>();
            q.iter(&world).map(|(_, p)| (p.x, p.y)).collect()
        };
        let map = world.resource::<GameMap>();
        for (px, py) in &positions {
            let tx = px.to_num::<i32>().max(0) as usize;
            let ty = py.to_num::<i32>().max(0) as usize;
            assert!(
                map.is_walkable(tx, ty),
                "Unit pushed to unwalkable tile ({}, {})",
                tx, ty
            );
        }
    }

    #[test]
    fn test_collision_deterministic() {
        // Run the collision system twice with identical setup, verify same results
        fn run_collision_test() -> Vec<(crate::types::ids::UnitId, Pos, Pos)> {
            let mut world = World::new();
            world.insert_resource(GameMap::new(64, 64));
            world.insert_resource(OccupancyGrid::new());
            world.insert_resource(crate::resources::events::EventLog::new());

            let team = TeamId::new(0);
            let pos = FixedPos::new(30, 30);
            spawn_unit(&mut world.commands(), UnitType::Marine, UnitId::new(0, 0), team, pos);
            spawn_unit(&mut world.commands(), UnitType::Marine, UnitId::new(0, 1), team, pos);
            spawn_unit(&mut world.commands(), UnitType::Marine, UnitId::new(0, 2), team, pos);
            world.flush();

            world.run_system_once(collision_separation_system).unwrap();

            let mut q = world.query::<(&Unit, &FixedPos)>();
            let mut results: Vec<_> = q.iter(&world).map(|(u, p)| (u.id, p.x, p.y)).collect();
            results.sort_by_key(|(id, _, _)| *id);
            results
        }

        let run1 = run_collision_test();
        let run2 = run_collision_test();

        assert_eq!(run1, run2, "Collision system must be deterministic: same inputs produce same outputs");
    }

    #[test]
    fn test_no_collision_when_units_separated() {
        let mut world = create_test_world();

        // Spawn two units on different tiles
        let id_a = UnitId::new(0, 0);
        let id_b = UnitId::new(0, 1);
        let team = TeamId::new(0);

        let pos_a = FixedPos::new(10, 10);
        let pos_b = FixedPos::new(20, 20);

        spawn_unit(&mut world.commands(), UnitType::Marine, id_a, team, pos_a);
        spawn_unit(&mut world.commands(), UnitType::Marine, id_b, team, pos_b);
        world.flush();

        // Run collision
        world.run_system_once(collision_separation_system).unwrap();

        // Verify positions unchanged
        let mut q = world.query::<(&Unit, &FixedPos)>();
        for (u, p) in q.iter(&world) {
            if u.id == id_a {
                assert_eq!(p.x, pos_a.x, "Unit A x should be unchanged");
                assert_eq!(p.y, pos_a.y, "Unit A y should be unchanged");
            } else if u.id == id_b {
                assert_eq!(p.x, pos_b.x, "Unit B x should be unchanged");
                assert_eq!(p.y, pos_b.y, "Unit B y should be unchanged");
            }
        }
    }
}
