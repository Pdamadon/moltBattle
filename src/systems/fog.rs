use bevy_ecs::prelude::{Commands, Entity, Query, ResMut, With, Without};
use crate::components::building::{Building, ConstructionState};
use crate::components::fog::{SmokeCloud, VisionRadius};
use crate::components::unit::{Alive, Unit};
use crate::math::position::FixedPos;
use crate::resources::visibility::TeamVisibility;
use crate::systems::tactics::ScanBuff;

/// Fog-of-war system - updates per-team visibility grids each tick
///
/// Logic:
/// 1. Clear both team visibility grids
/// 2. For each alive unit, reveal cells within vision radius (plus ScanBuff bonus)
/// 3. For each completed building, reveal cells within building's vision radius
/// 4. For each under-construction building, reveal cells within radius 2
/// 5. Apply smoke clouds (hide cells for both teams)
/// 6. Decrement smoke cloud timers and despawn expired clouds
pub fn fog_system(
    mut commands: Commands,
    alive_units: Query<(&FixedPos, &VisionRadius, &Unit, Option<&ScanBuff>), With<Alive>>,
    completed_buildings: Query<(&Building, &FixedPos), Without<ConstructionState>>,
    under_construction: Query<(&Building, &FixedPos), With<ConstructionState>>,
    mut smoke_clouds: Query<(Entity, &mut SmokeCloud)>,
    mut team_visibility: ResMut<TeamVisibility>,
) {
    // Step 1: Clear both team visibility grids
    team_visibility.grids[0].clear();
    team_visibility.grids[1].clear();

    // Step 2: Reveal cells around each alive unit
    for (pos, vision, unit, scan_buff) in alive_units.iter() {
        // Convert FixedPos to grid coords (integer truncation)
        let grid_x = pos.x.to_num::<i32>().max(0) as usize;
        let grid_y = pos.y.to_num::<i32>().max(0) as usize;

        // Calculate effective vision radius (base + scan buff bonus)
        let effective_radius = vision.radius + scan_buff.map_or(0, |b| b.extra_vision);

        // Reveal circular area for this unit's team
        let team_index = unit.team.0 as usize;
        team_visibility.grids[team_index].reveal_circle(grid_x, grid_y, effective_radius);
    }

    // Step 3: Reveal cells around completed buildings
    for (building, pos) in completed_buildings.iter() {
        // Calculate building center position
        let center_x = pos.x.to_num::<i32>().max(0) as usize + building.footprint.0 / 2;
        let center_y = pos.y.to_num::<i32>().max(0) as usize + building.footprint.1 / 2;

        // Reveal circular area for this building's team
        let team_index = building.team.0 as usize;
        team_visibility.grids[team_index].reveal_circle(center_x, center_y, building.vision_radius);
    }

    // Step 4: Reveal cells around under-construction buildings (reduced radius 2)
    for (building, pos) in under_construction.iter() {
        // Calculate building center position
        let center_x = pos.x.to_num::<i32>().max(0) as usize + building.footprint.0 / 2;
        let center_y = pos.y.to_num::<i32>().max(0) as usize + building.footprint.1 / 2;

        // Reveal with reduced radius for construction sites
        let team_index = building.team.0 as usize;
        team_visibility.grids[team_index].reveal_circle(center_x, center_y, 2);
    }

    // Step 5: Apply smoke clouds - hide cells for BOTH teams
    for (_entity, smoke) in smoke_clouds.iter() {
        team_visibility.grids[0].hide_circle(smoke.position.0, smoke.position.1, smoke.radius);
        team_visibility.grids[1].hide_circle(smoke.position.0, smoke.position.1, smoke.radius);
    }

    // Step 6: Decrement smoke timers and despawn expired clouds
    for (entity, mut smoke) in smoke_clouds.iter_mut() {
        smoke.ticks_remaining -= 1;

        if smoke.ticks_remaining == 0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::prelude::*;
    use bevy_ecs::system::RunSystemOnce;
    use crate::components::unit::{spawn_unit, UnitType};
    use crate::types::ids::{TeamId, UnitId};

    #[test]
    fn test_unit_reveals_area() {
        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Spawn unit at (32, 32) with vision radius 5
        spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(32, 32),
        );
        world.flush();

        // Add VisionRadius component
        let mut query = world.query::<Entity>();
        let entity = query.iter(&world).next().unwrap();
        world.commands().entity(entity).insert(VisionRadius { radius: 5 });
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Verify cells within radius are visible
        let team_vis = world.resource::<TeamVisibility>();
        assert!(team_vis.grids[0].is_visible(32, 32), "Center should be visible");
        assert!(team_vis.grids[0].is_visible(32, 27), "5 cells away should be visible");
        assert!(team_vis.grids[0].is_visible(37, 32), "5 cells away should be visible");

        // Verify cells outside radius are hidden
        assert!(!team_vis.grids[0].is_visible(32, 26), "6 cells away should be hidden");
        assert!(!team_vis.grids[0].is_visible(38, 32), "6 cells away should be hidden");
    }

    #[test]
    fn test_scout_sees_further() {
        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Spawn Tank with vision 5 at (20, 20)
        spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(20, 20),
        );

        // Spawn Scout with vision 8 at (40, 40)
        spawn_unit(
            &mut world.commands(),
            UnitType::Scout,
            UnitId::new(0, 1),
            TeamId::new(0),
            FixedPos::new(40, 40),
        );
        world.flush();

        // Add VisionRadius components
        let mut query = world.query::<(Entity, &Unit)>();
        let entities: Vec<_> = query.iter(&world).map(|(e, u)| (e, u.unit_type)).collect();
        drop(query);

        for (entity, unit_type) in entities {
            if unit_type == UnitType::Tank {
                world.commands().entity(entity).insert(VisionRadius { radius: 5 });
            } else if unit_type == UnitType::Scout {
                world.commands().entity(entity).insert(VisionRadius { radius: 8 });
            }
        }
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Check cell at distance 7 from Scout (40, 40) -> (40, 47)
        let team_vis = world.resource::<TeamVisibility>();
        assert!(
            team_vis.grids[0].is_visible(40, 47),
            "Scout with vision 8 should see cell at distance 7"
        );

        // Check cell at distance 6 from Tank (20, 20) -> (20, 26)
        assert!(
            !team_vis.grids[0].is_visible(20, 26),
            "Tank with vision 5 should NOT see cell at distance 6"
        );
    }

    #[test]
    fn test_dead_unit_no_vision() {
        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Spawn unit
        spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(32, 32),
        );
        world.flush();

        // Add VisionRadius and remove Alive marker (unit is dead)
        let mut query = world.query::<Entity>();
        let entity = query.iter(&world).next().unwrap();
        world.commands().entity(entity).insert(VisionRadius { radius: 5 });
        world.commands().entity(entity).remove::<Alive>();
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Verify no cells revealed (dead unit provides no vision)
        let team_vis = world.resource::<TeamVisibility>();
        assert!(
            !team_vis.grids[0].is_visible(32, 32),
            "Dead unit should not reveal cells"
        );
    }

    #[test]
    fn test_smoke_blocks_vision() {
        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Spawn unit at (32, 32) with vision 10
        spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(32, 32),
        );
        world.flush();

        // Add VisionRadius
        let mut query = world.query::<Entity>();
        let entity = query.iter(&world).next().unwrap();
        world.commands().entity(entity).insert(VisionRadius { radius: 10 });
        world.flush();

        // Spawn smoke at (35, 32) with radius 2
        world.spawn(SmokeCloud {
            position: (35, 32),
            radius: 2,
            ticks_remaining: 50,
        });
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Verify cells within smoke are hidden (even though unit has vision 10)
        let team_vis = world.resource::<TeamVisibility>();
        assert!(
            !team_vis.grids[0].is_visible(35, 32),
            "Smoke should hide cells"
        );
        assert!(
            !team_vis.grids[0].is_visible(36, 32),
            "Cells within smoke radius should be hidden"
        );

        // Verify cells outside smoke but within vision are still visible
        assert!(
            team_vis.grids[0].is_visible(32, 32),
            "Cells outside smoke should be visible"
        );
        assert!(
            team_vis.grids[0].is_visible(30, 32),
            "Cells outside smoke should be visible"
        );
    }

    #[test]
    fn test_per_team_visibility() {
        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Team 0 unit at (10, 10)
        spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(10, 10),
        );

        // Team 1 unit at (50, 50)
        spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(1, 0),
            TeamId::new(1),
            FixedPos::new(50, 50),
        );
        world.flush();

        // Add VisionRadius to both units
        let mut query = world.query::<Entity>();
        let entities: Vec<_> = query.iter(&world).collect();
        for entity in entities {
            world.commands().entity(entity).insert(VisionRadius { radius: 5 });
        }
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Verify team 0 sees cells near (10, 10) but not (50, 50)
        let team_vis = world.resource::<TeamVisibility>();
        assert!(
            team_vis.grids[0].is_visible(10, 10),
            "Team 0 should see its own unit area"
        );
        assert!(
            !team_vis.grids[0].is_visible(50, 50),
            "Team 0 should NOT see team 1's area"
        );

        // Verify team 1 sees cells near (50, 50) but not (10, 10)
        assert!(
            team_vis.grids[1].is_visible(50, 50),
            "Team 1 should see its own unit area"
        );
        assert!(
            !team_vis.grids[1].is_visible(10, 10),
            "Team 1 should NOT see team 0's area"
        );
    }

    #[test]
    fn test_completed_building_reveals_area() {
        use crate::components::building::{Building, BuildingType};
        use crate::types::ids::{BuildingId, TeamId};

        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Spawn a completed TownHall (vision radius 8) at position (20, 20) with footprint 3x3
        world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::TownHall,
                team: TeamId::new(0),
                position: (20, 20),
                footprint: (3, 3),
                vision_radius: 8,
            },
            FixedPos::new(20, 20),
        ));
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Building center is at (20 + 3/2, 20 + 3/2) = (21, 21)
        let team_vis = world.resource::<TeamVisibility>();

        // Center should be visible
        assert!(team_vis.grids[0].is_visible(21, 21), "Building center should be visible");

        // Cells within radius 8 should be visible
        assert!(team_vis.grids[0].is_visible(21, 13), "8 cells away should be visible");
        assert!(team_vis.grids[0].is_visible(29, 21), "8 cells away should be visible");

        // Cells beyond radius 8 should not be visible
        assert!(!team_vis.grids[0].is_visible(21, 12), "9 cells away should not be visible");
        assert!(!team_vis.grids[0].is_visible(30, 21), "9 cells away should not be visible");
    }

    #[test]
    fn test_under_construction_building_reduced_vision() {
        use crate::components::building::{Building, BuildingType, ConstructionState};
        use crate::types::ids::{BuildingId, TeamId};

        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        let worker = world.spawn_empty().id();

        // Spawn an under-construction Barracks at (30, 30) with footprint 3x2
        world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::Barracks,
                team: TeamId::new(0),
                position: (30, 30),
                footprint: (3, 2),
                vision_radius: 5, // Normal vision would be 5, but construction reduces to 2
            },
            ConstructionState {
                progress: 50,
                constructor: worker,
                build_rate: 10,
            },
            FixedPos::new(30, 30),
        ));
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Building center is at (30 + 3/2, 30 + 2/2) = (31, 31)
        let team_vis = world.resource::<TeamVisibility>();

        // Center should be visible
        assert!(team_vis.grids[0].is_visible(31, 31), "Building center should be visible");

        // Cells within radius 2 should be visible
        assert!(team_vis.grids[0].is_visible(31, 29), "2 cells away should be visible");

        // Cells beyond radius 2 should not be visible (even though building's normal vision is 5)
        assert!(!team_vis.grids[0].is_visible(31, 26), "5 cells away should not be visible during construction");
    }

    #[test]
    fn test_building_vision_per_team() {
        use crate::components::building::{Building, BuildingType};
        use crate::types::ids::{BuildingId, TeamId};

        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Team 0 TownHall at (10, 10)
        world.spawn((
            Building {
                id: BuildingId(0),
                building_type: BuildingType::TownHall,
                team: TeamId::new(0),
                position: (10, 10),
                footprint: (3, 3),
                vision_radius: 8,
            },
            FixedPos::new(10, 10),
        ));

        // Team 1 Watchtower at (50, 50)
        world.spawn((
            Building {
                id: BuildingId(1),
                building_type: BuildingType::Watchtower,
                team: TeamId::new(1),
                position: (50, 50),
                footprint: (2, 2),
                vision_radius: 10,
            },
            FixedPos::new(50, 50),
        ));
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        let team_vis = world.resource::<TeamVisibility>();

        // Team 0 should see near (11, 11) but not (51, 51)
        assert!(team_vis.grids[0].is_visible(11, 11), "Team 0 should see its own building");
        assert!(!team_vis.grids[0].is_visible(51, 51), "Team 0 should NOT see team 1's building");

        // Team 1 should see near (51, 51) but not (11, 11)
        assert!(team_vis.grids[1].is_visible(51, 51), "Team 1 should see its own building");
        assert!(!team_vis.grids[1].is_visible(11, 11), "Team 1 should NOT see team 0's building");
    }

    #[test]
    fn test_scan_increases_vision_radius() {
        let mut world = World::new();
        world.insert_resource(TeamVisibility::new(64, 64));

        // Spawn unit with base vision radius 5
        spawn_unit(
            &mut world.commands(),
            UnitType::Tank,
            UnitId::new(0, 0),
            TeamId::new(0),
            FixedPos::new(32, 32),
        );
        world.flush();

        // Add VisionRadius and ScanBuff (+5 extra vision)
        let mut query = world.query::<Entity>();
        let entity = query.iter(&world).next().unwrap();
        world.commands().entity(entity).insert(VisionRadius { radius: 5 });
        world.commands().entity(entity).insert(ScanBuff {
            extra_vision: 5,
            ticks_remaining: 10,
        });
        world.flush();

        // Run fog system
        world.run_system_once(fog_system);

        // Verify effective vision is 10 (base 5 + scan 5)
        let team_vis = world.resource::<TeamVisibility>();

        // Cell at distance 8 should be visible (within 10 radius)
        assert!(
            team_vis.grids[0].is_visible(32, 24),
            "Cell at distance 8 should be visible with scan buff"
        );

        // Cell at distance 11 should NOT be visible (beyond 10 radius)
        assert!(
            !team_vis.grids[0].is_visible(32, 21),
            "Cell at distance 11 should NOT be visible"
        );
    }
}
