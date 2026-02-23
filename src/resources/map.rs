use bevy_ecs::prelude::Resource;
use pathfinding::prelude::astar;

use crate::resources::occupancy::OccupancyGrid;

/// Grid-based game map with pathfinding support
#[derive(Resource)]
pub struct GameMap {
    pub width: usize,
    pub height: usize,
    /// Flat array indexed by y * width + x, true = walkable
    walkable: Vec<bool>,
    /// Elevation levels: 0 = low ground, 1 = high ground, 2+ = cliff (impassable by movement)
    elevation: Vec<u8>,
}

impl GameMap {
    /// Create a new map with all cells walkable
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            walkable: vec![true; width * height],
            elevation: vec![0; width * height],
        }
    }

    /// Check if a cell is within bounds
    pub fn in_bounds(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.height
    }

    /// Check if a cell is walkable (bounds-checked)
    pub fn is_walkable(&self, x: usize, y: usize) -> bool {
        if !self.in_bounds(x, y) {
            return false;
        }
        self.walkable[y * self.width + x]
    }

    /// Mark a cell as non-walkable (obstacle)
    pub fn set_obstacle(&mut self, x: usize, y: usize) {
        if self.in_bounds(x, y) {
            self.walkable[y * self.width + x] = false;
        }
    }

    /// Mark a cell as walkable (restore after obstacle removal)
    pub fn set_walkable(&mut self, x: usize, y: usize) {
        if self.in_bounds(x, y) {
            self.walkable[y * self.width + x] = true;
        }
    }

    /// Get elevation level for a cell (0 = low ground, 1+ = elevated)
    pub fn get_elevation(&self, x: usize, y: usize) -> u8 {
        if !self.in_bounds(x, y) {
            return 0;
        }
        self.elevation[y * self.width + x]
    }

    /// Set elevation level for a cell
    pub fn set_elevation(&mut self, x: usize, y: usize, level: u8) {
        if self.in_bounds(x, y) {
            self.elevation[y * self.width + x] = level;
        }
    }

    /// Mark a rectangular footprint as non-walkable (building placed)
    pub fn register_building(&mut self, top_left_x: usize, top_left_y: usize, width: usize, height: usize) {
        for dy in 0..height {
            for dx in 0..width {
                self.set_obstacle(top_left_x + dx, top_left_y + dy);
            }
        }
    }

    /// Restore walkability for a building footprint (building destroyed)
    pub fn deregister_building(&mut self, top_left_x: usize, top_left_y: usize, width: usize, height: usize) {
        for dy in 0..height {
            for dx in 0..width {
                let x = top_left_x + dx;
                let y = top_left_y + dy;
                if self.in_bounds(x, y) {
                    self.walkable[y * self.width + x] = true;
                }
            }
        }
    }

    /// Get walkable 4-directional neighbors (up/down/left/right, no diagonals)
    /// Respects elevation constraints: only allows movement between tiles with elevation difference <= 1
    pub fn neighbors(&self, pos: (usize, usize)) -> Vec<(usize, usize)> {
        let (x, y) = pos;
        let mut result = Vec::with_capacity(4);
        let current_elev = self.get_elevation(x, y);

        // Up
        if y > 0 && self.is_walkable(x, y - 1) {
            let neighbor_elev = self.get_elevation(x, y - 1);
            if current_elev.abs_diff(neighbor_elev) <= 1 {
                result.push((x, y - 1));
            }
        }
        // Down
        if y + 1 < self.height && self.is_walkable(x, y + 1) {
            let neighbor_elev = self.get_elevation(x, y + 1);
            if current_elev.abs_diff(neighbor_elev) <= 1 {
                result.push((x, y + 1));
            }
        }
        // Left
        if x > 0 && self.is_walkable(x - 1, y) {
            let neighbor_elev = self.get_elevation(x - 1, y);
            if current_elev.abs_diff(neighbor_elev) <= 1 {
                result.push((x - 1, y));
            }
        }
        // Right
        if x + 1 < self.width && self.is_walkable(x + 1, y) {
            let neighbor_elev = self.get_elevation(x + 1, y);
            if current_elev.abs_diff(neighbor_elev) <= 1 {
                result.push((x + 1, y));
            }
        }

        result
    }

    /// Find path from start to goal using A* pathfinding
    /// Returns Some((path, cost)) if path exists, None otherwise
    /// Cost is total number of steps
    pub fn find_path(
        &self,
        start: (usize, usize),
        goal: (usize, usize),
    ) -> Option<(Vec<(usize, usize)>, usize)> {
        // Check if start and goal are walkable
        if !self.is_walkable(start.0, start.1) || !self.is_walkable(goal.0, goal.1) {
            return None;
        }

        astar(
            &start,
            |&pos| {
                // Generate successors with cost 1 per step
                self.neighbors(pos)
                    .into_iter()
                    .map(|neighbor| (neighbor, 1))
                    .collect::<Vec<_>>()
            },
            |&(x, y)| {
                // Manhattan distance heuristic
                let dx = if x > goal.0 { x - goal.0 } else { goal.0 - x };
                let dy = if y > goal.1 { y - goal.1 } else { goal.1 - y };
                dx + dy
            },
            |&pos| pos == goal,
        )
    }

    /// Find path from start to goal using A* with occupancy-weighted tile costs.
    /// Tiles with units on them cost more: `1 + count * 5` per occupant.
    /// Empty tiles still cost 1 (identical to `find_path`).
    /// Returns Some((path, cost)) if path exists, None otherwise.
    pub fn find_path_weighted(
        &self,
        start: (usize, usize),
        goal: (usize, usize),
        occupancy: &OccupancyGrid,
    ) -> Option<(Vec<(usize, usize)>, usize)> {
        // Check if start and goal are walkable
        if !self.is_walkable(start.0, start.1) || !self.is_walkable(goal.0, goal.1) {
            return None;
        }

        astar(
            &start,
            |&pos| {
                // Generate successors with occupancy-weighted cost
                self.neighbors(pos)
                    .into_iter()
                    .map(|neighbor| {
                        let cost = 1 + occupancy.count_at(neighbor) * 5;
                        (neighbor, cost)
                    })
                    .collect::<Vec<_>>()
            },
            |&(x, y)| {
                // Manhattan distance heuristic — still admissible because
                // occupancy only increases actual costs (min cost per tile = 1)
                let dx = if x > goal.0 { x - goal.0 } else { goal.0 - x };
                let dy = if y > goal.1 { y - goal.1 } else { goal.1 - y };
                dx + dy
            },
            |&pos| pos == goal,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_open_grid() {
        let map = GameMap::new(10, 10);
        let result = map.find_path((0, 0), (9, 9));

        assert!(result.is_some(), "Path should exist on open grid");
        let (path, cost) = result.unwrap();
        assert!(!path.is_empty(), "Path should not be empty");
        assert_eq!(path[0], (0, 0), "Path should start at start position");
        assert_eq!(path[path.len() - 1], (9, 9), "Path should end at goal position");
        // Manhattan distance from (0,0) to (9,9) is 18, which is the minimum cost
        assert_eq!(cost, 18, "Cost should be Manhattan distance for optimal path");
    }

    #[test]
    fn test_path_around_obstacle() {
        let mut map = GameMap::new(10, 10);

        // Place a wall across the middle (y=5) from x=0 to x=8
        for x in 0..9 {
            map.set_obstacle(x, 5);
        }

        // Path from (5, 0) to (5, 9) should go around the wall
        let result = map.find_path((5, 0), (5, 9));

        assert!(result.is_some(), "Path should exist around obstacle");
        let (path, _) = result.unwrap();

        // Verify no path point crosses the wall at y=5 for x < 9
        for &(x, y) in &path {
            if y == 5 {
                assert_eq!(x, 9, "Path should only cross at the gap at x=9");
            }
        }
    }

    #[test]
    fn test_path_blocked() {
        let mut map = GameMap::new(10, 10);

        // Create a box around (5, 5) to fully block it
        for x in 4..=6 {
            map.set_obstacle(x, 4);
            map.set_obstacle(x, 6);
        }
        map.set_obstacle(4, 5);
        map.set_obstacle(6, 5);

        // Try to path into the blocked cell
        let result = map.find_path((0, 0), (5, 5));

        assert!(result.is_none(), "Path should not exist to fully blocked destination");
    }

    #[test]
    fn test_neighbors_corners() {
        let map = GameMap::new(10, 10);

        // Corner (0, 0) should have 2 neighbors
        let corner_neighbors = map.neighbors((0, 0));
        assert_eq!(corner_neighbors.len(), 2, "Corner should have 2 neighbors");

        // Edge cell (5, 0) should have 3 neighbors
        let edge_neighbors = map.neighbors((5, 0));
        assert_eq!(edge_neighbors.len(), 3, "Edge should have 3 neighbors");

        // Center cell (5, 5) should have 4 neighbors
        let center_neighbors = map.neighbors((5, 5));
        assert_eq!(center_neighbors.len(), 4, "Center should have 4 neighbors");

        // Verify corner neighbors are correct
        assert!(corner_neighbors.contains(&(1, 0)), "Corner should have right neighbor");
        assert!(corner_neighbors.contains(&(0, 1)), "Corner should have down neighbor");
    }

    #[test]
    fn test_register_building_blocks_pathfinding() {
        let mut map = GameMap::new(10, 10);

        // All cells initially walkable
        assert!(map.is_walkable(5, 5));
        assert!(map.is_walkable(6, 5));
        assert!(map.is_walkable(5, 6));
        assert!(map.is_walkable(6, 6));

        // Register a 2x2 building at (5, 5)
        map.register_building(5, 5, 2, 2);

        // All footprint cells now blocked
        assert!(!map.is_walkable(5, 5));
        assert!(!map.is_walkable(6, 5));
        assert!(!map.is_walkable(5, 6));
        assert!(!map.is_walkable(6, 6));

        // Adjacent cells still walkable
        assert!(map.is_walkable(4, 5));
        assert!(map.is_walkable(7, 5));
        assert!(map.is_walkable(5, 4));
        assert!(map.is_walkable(5, 7));
    }

    #[test]
    fn test_deregister_building_restores_walkability() {
        let mut map = GameMap::new(10, 10);

        // Register then deregister building
        map.register_building(3, 3, 3, 2);
        assert!(!map.is_walkable(3, 3));
        assert!(!map.is_walkable(4, 3));
        assert!(!map.is_walkable(5, 3));
        assert!(!map.is_walkable(3, 4));

        map.deregister_building(3, 3, 3, 2);

        // All cells walkable again
        assert!(map.is_walkable(3, 3));
        assert!(map.is_walkable(4, 3));
        assert!(map.is_walkable(5, 3));
        assert!(map.is_walkable(3, 4));
        assert!(map.is_walkable(4, 4));
        assert!(map.is_walkable(5, 4));
    }

    #[test]
    fn test_building_blocks_pathfinding_through_footprint() {
        let mut map = GameMap::new(10, 10);

        // Place a 3x3 building in the center
        map.register_building(4, 4, 3, 3);

        // Path from left to right must go around
        let result = map.find_path((2, 5), (8, 5));
        assert!(result.is_some(), "Path should exist around building");

        let (path, _) = result.unwrap();

        // Verify no path point crosses through building footprint
        for &(x, y) in &path {
            let in_building_x = x >= 4 && x <= 6;
            let in_building_y = y >= 4 && y <= 6;
            assert!(!(in_building_x && in_building_y), "Path should not cross building at ({}, {})", x, y);
        }
    }

    #[test]
    fn test_elevation_default_zero() {
        let map = GameMap::new(10, 10);

        // All cells should have elevation 0 by default
        for y in 0..10 {
            for x in 0..10 {
                assert_eq!(map.get_elevation(x, y), 0, "Cell ({}, {}) should have elevation 0", x, y);
            }
        }
    }

    #[test]
    fn test_set_get_elevation() {
        let mut map = GameMap::new(10, 10);

        // Set and verify elevation
        map.set_elevation(5, 5, 1);
        assert_eq!(map.get_elevation(5, 5), 1, "Elevation should be 1 after set");

        // Set different value
        map.set_elevation(3, 7, 2);
        assert_eq!(map.get_elevation(3, 7), 2, "Elevation should be 2 after set");

        // Original cell unchanged
        assert_eq!(map.get_elevation(5, 5), 1, "Original cell should still be 1");
    }

    #[test]
    fn test_elevation_out_of_bounds() {
        let mut map = GameMap::new(10, 10);

        // get_elevation on out-of-bounds returns 0
        assert_eq!(map.get_elevation(100, 100), 0, "Out of bounds should return 0");
        assert_eq!(map.get_elevation(10, 5), 0, "Out of bounds should return 0");

        // set_elevation out-of-bounds doesn't panic
        map.set_elevation(100, 100, 5);  // Should not panic
        map.set_elevation(10, 5, 3);     // Should not panic
    }

    #[test]
    fn test_ramp_allows_movement() {
        let mut map = GameMap::new(10, 10);

        // Set up a ramp: elevation 0 at (5,5) and elevation 1 at (5,6)
        map.set_elevation(5, 5, 0);
        map.set_elevation(5, 6, 1);

        // neighbors() from (5,5) should include (5,6) because abs_diff(0,1) = 1 <= 1
        let neighbors = map.neighbors((5, 5));
        assert!(neighbors.contains(&(5, 6)), "Ramp tile should be in neighbors (elevation diff = 1)");

        // Reverse direction should also work
        let neighbors_up = map.neighbors((5, 6));
        assert!(neighbors_up.contains(&(5, 5)), "Ramp should allow movement down (elevation diff = 1)");
    }

    #[test]
    fn test_cliff_blocks_movement() {
        let mut map = GameMap::new(10, 10);

        // Set up a cliff: elevation 0 at (5,5) and elevation 2 at (5,6)
        map.set_elevation(5, 5, 0);
        map.set_elevation(5, 6, 2);

        // Both tiles are walkable
        assert!(map.is_walkable(5, 5));
        assert!(map.is_walkable(5, 6));

        // But neighbors() should exclude the cliff tile because abs_diff(0,2) = 2 > 1
        let neighbors = map.neighbors((5, 5));
        assert!(!neighbors.contains(&(5, 6)), "Cliff tile should NOT be in neighbors (elevation diff = 2)");

        // Reverse direction should also be blocked
        let neighbors_up = map.neighbors((5, 6));
        assert!(!neighbors_up.contains(&(5, 5)), "Cliff should block movement down (elevation diff = 2)");
    }

    #[test]
    fn test_path_through_ramp() {
        let mut map = GameMap::new(10, 10);

        // Create a vertical ramp path from (5,0) to (5,9)
        // Low ground (0,0) to (5,4) - elevation 0
        // Ramp at (5,5) - elevation 1
        // High ground (5,6) to (5,9) - elevation 1
        for y in 0..5 {
            map.set_elevation(5, y, 0);
        }
        map.set_elevation(5, 5, 1);
        for y in 6..10 {
            map.set_elevation(5, y, 1);
        }

        // A* should find path from low ground through ramp to high ground
        let result = map.find_path((5, 0), (5, 9));
        assert!(result.is_some(), "Path should exist through ramp");

        let (path, _) = result.unwrap();
        assert_eq!(path[0], (5, 0), "Path should start at low ground");
        assert_eq!(path[path.len() - 1], (5, 9), "Path should end at high ground");

        // Path should go through the ramp tile (5,5)
        assert!(path.contains(&(5, 5)), "Path should go through ramp tile");
    }

    #[test]
    fn test_path_blocked_by_cliff() {
        let mut map = GameMap::new(10, 10);

        // Create a cliff barrier at x=5
        // Left side (x < 5) is elevation 0
        // Right side (x > 5) is elevation 2 (cliff)
        for y in 0..10 {
            for x in 0..5 {
                map.set_elevation(x, y, 0);
            }
            map.set_elevation(5, y, 2);  // Vertical cliff wall
            for x in 6..10 {
                map.set_elevation(x, y, 0);
            }
        }

        // Try to path from left side to right side
        let result = map.find_path((2, 5), (8, 5));

        // Path should NOT exist because crossing x=5 requires elevation diff of 2
        assert!(result.is_none(), "Path should not exist across cliff (elevation diff = 2)");
    }

    // ---- Weighted pathfinding tests ----

    #[test]
    fn test_weighted_path_avoids_occupied_tiles() {
        use bevy_ecs::world::World;

        let map = GameMap::new(10, 10);
        let mut world = World::new();
        let mut occupancy = OccupancyGrid::new();

        // Place 3 entities on each tile along the direct horizontal path y=5, x=3..7
        // This creates a costly cluster right across the middle
        for x in 3..=7 {
            for _ in 0..3 {
                let e = world.spawn_empty().id();
                occupancy.insert((x, 5), e);
            }
        }

        // Unweighted path from (0,5) to (9,5) goes straight through
        let unweighted = map.find_path((0, 5), (9, 5));
        assert!(unweighted.is_some());
        let (uw_path, uw_cost) = unweighted.unwrap();
        assert_eq!(uw_cost, 9, "Unweighted path should be Manhattan distance 9");

        // Weighted path should route around the cluster
        let weighted = map.find_path_weighted((0, 5), (9, 5), &occupancy);
        assert!(weighted.is_some(), "Weighted path should still exist");
        let (w_path, w_cost) = weighted.unwrap();

        // The weighted path should have a higher step count (longer route)
        assert!(
            w_path.len() > uw_path.len(),
            "Weighted path should take a longer route ({} steps) than unweighted ({} steps)",
            w_path.len(),
            uw_path.len()
        );

        // Verify it avoids occupied tiles (most of them at least)
        let occupied_count: usize = w_path.iter()
            .filter(|&&(x, y)| x >= 3 && x <= 7 && y == 5)
            .count();
        let uw_occupied_count: usize = uw_path.iter()
            .filter(|&&(x, y)| x >= 3 && x <= 7 && y == 5)
            .count();
        assert!(
            occupied_count < uw_occupied_count,
            "Weighted path should traverse fewer occupied tiles ({}) than unweighted ({})",
            occupied_count,
            uw_occupied_count
        );
    }

    #[test]
    fn test_weighted_path_same_as_unweighted_on_empty_grid() {
        let map = GameMap::new(10, 10);
        let occupancy = OccupancyGrid::new();

        // With empty occupancy, weighted and unweighted paths should be identical
        let unweighted = map.find_path((0, 0), (9, 9));
        let weighted = map.find_path_weighted((0, 0), (9, 9), &occupancy);

        assert!(unweighted.is_some());
        assert!(weighted.is_some());

        let (uw_path, uw_cost) = unweighted.unwrap();
        let (w_path, w_cost) = weighted.unwrap();

        assert_eq!(uw_cost, w_cost, "Costs should be identical with empty occupancy");
        assert_eq!(uw_path, w_path, "Paths should be identical with empty occupancy");
    }

    #[test]
    fn test_weighted_path_still_uses_occupied_if_no_alternative() {
        use bevy_ecs::world::World;

        // Create a narrow corridor: only y=0 row is walkable
        let mut map = GameMap::new(10, 10);
        for y in 1..10 {
            for x in 0..10 {
                map.set_obstacle(x, y);
            }
        }

        let mut world = World::new();
        let mut occupancy = OccupancyGrid::new();

        // Place entities on the only available path
        for x in 3..=7 {
            let e = world.spawn_empty().id();
            occupancy.insert((x, 0), e);
        }

        // Weighted path must still go through occupied tiles — no alternative
        let result = map.find_path_weighted((0, 0), (9, 0), &occupancy);
        assert!(result.is_some(), "Path should still exist through occupied tiles when no alternative");

        let (path, _cost) = result.unwrap();
        assert_eq!(path[0], (0, 0));
        assert_eq!(path[path.len() - 1], (9, 0));

        // Verify it goes through occupied tiles (only option)
        let occupied_count: usize = path.iter()
            .filter(|&&(x, _y)| x >= 3 && x <= 7)
            .count();
        assert!(
            occupied_count > 0,
            "Path must go through occupied tiles when there's no alternative"
        );
    }
}
