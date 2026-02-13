use bevy_ecs::prelude::Resource;
use pathfinding::prelude::astar;

/// Grid-based game map with pathfinding support
#[derive(Resource)]
pub struct GameMap {
    width: usize,
    height: usize,
    /// Flat array indexed by y * width + x, true = walkable
    walkable: Vec<bool>,
}

impl GameMap {
    /// Create a new map with all cells walkable
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            walkable: vec![true; width * height],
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
}
