use bevy_ecs::prelude::{Entity, Resource};
use std::collections::HashMap;

/// Spatial hash mapping integer tiles to alive entities occupying them.
/// Rebuilt every tick by `rebuild_occupancy_grid_system`.
/// Used by pathfinding (Plan 02) and auto-attack target selection (Plan 03).
#[derive(Resource)]
pub struct OccupancyGrid {
    cells: HashMap<(usize, usize), Vec<Entity>>,
}

impl OccupancyGrid {
    /// Create an empty occupancy grid
    pub fn new() -> Self {
        Self {
            cells: HashMap::new(),
        }
    }

    /// Clear all cells (called at the start of each tick before reinsertion)
    pub fn clear(&mut self) {
        self.cells.clear();
    }

    /// Insert an entity into the bucket for the given tile
    pub fn insert(&mut self, tile: (usize, usize), entity: Entity) {
        self.cells.entry(tile).or_default().push(entity);
    }

    /// Return the number of entities on the given tile
    pub fn count_at(&self, tile: (usize, usize)) -> usize {
        self.cells.get(&tile).map_or(0, |v| v.len())
    }

    /// Return the slice of entities on the given tile (empty slice if none)
    pub fn entities_at(&self, tile: (usize, usize)) -> &[Entity] {
        self.cells.get(&tile).map_or(&[], |v| v.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::world::World;

    #[test]
    fn test_occupancy_grid_basic() {
        let mut world = World::new();
        // Spawn a few dummy entities
        let e1 = world.spawn_empty().id();
        let e2 = world.spawn_empty().id();
        let e3 = world.spawn_empty().id();

        let mut grid = OccupancyGrid::new();

        // Empty grid
        assert_eq!(grid.count_at((0, 0)), 0);
        assert!(grid.entities_at((0, 0)).is_empty());

        // Insert entities
        grid.insert((5, 5), e1);
        grid.insert((5, 5), e2);
        grid.insert((10, 10), e3);

        // count_at
        assert_eq!(grid.count_at((5, 5)), 2);
        assert_eq!(grid.count_at((10, 10)), 1);
        assert_eq!(grid.count_at((0, 0)), 0);

        // entities_at
        let entities = grid.entities_at((5, 5));
        assert_eq!(entities.len(), 2);
        assert!(entities.contains(&e1));
        assert!(entities.contains(&e2));

        let entities = grid.entities_at((10, 10));
        assert_eq!(entities.len(), 1);
        assert!(entities.contains(&e3));

        // clear
        grid.clear();
        assert_eq!(grid.count_at((5, 5)), 0);
        assert_eq!(grid.count_at((10, 10)), 0);
        assert!(grid.entities_at((5, 5)).is_empty());
    }
}
