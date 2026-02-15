use bevy_ecs::prelude::Resource;
use pathfinding::prelude::astar;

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
    pub fn neighbors(&self, pos: (usize, usize)) -> Vec<(usize, usize)> {
        let (x, y) = pos;
        let mut result = Vec::with_capacity(4);

        // Up
        if y > 0 && self.is_walkable(x, y - 1) {
            result.push((x, y - 1));
        }
        // Down
        if y + 1 < self.height && self.is_walkable(x, y + 1) {
            result.push((x, y + 1));
        }
        // Left
        if x > 0 && self.is_walkable(x - 1, y) {
            result.push((x - 1, y));
        }
        // Right
        if x + 1 < self.width && self.is_walkable(x + 1, y) {
            result.push((x + 1, y));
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
}
