use bevy_ecs::prelude::Resource;
use crate::math::position::FixedPos;

/// Per-team visibility grids
#[derive(Resource, Debug)]
pub struct TeamVisibility {
    pub grids: [VisibilityGrid; 2],  // One per team
}

impl TeamVisibility {
    /// Creates two visibility grids for both teams
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            grids: [
                VisibilityGrid::new(width, height),
                VisibilityGrid::new(width, height),
            ],
        }
    }
}

/// Per-team visibility grid - tracks which cells are visible this tick
#[derive(Debug, Clone)]
pub struct VisibilityGrid {
    width: usize,
    height: usize,
    visible: Vec<bool>,  // Flat array: true = visible this tick
}

impl VisibilityGrid {
    /// Creates a new visibility grid with all cells hidden
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            visible: vec![false; width * height],
        }
    }

    /// Resets all cells to hidden (called at start of each tick)
    pub fn clear(&mut self) {
        for cell in &mut self.visible {
            *cell = false;
        }
    }

    /// Marks all cells within radius as visible
    /// Uses r^2 check (dx*dx + dy*dy <= r*r) for circular vision
    /// Clamps to grid bounds
    pub fn reveal_circle(&mut self, center_x: usize, center_y: usize, radius: u32) {
        let radius_sq = (radius * radius) as i32;
        let radius_i32 = radius as i32;

        // Calculate bounding box
        let min_x = (center_x as i32 - radius_i32).max(0) as usize;
        let max_x = (center_x as i32 + radius_i32).min((self.width - 1) as i32) as usize;
        let min_y = (center_y as i32 - radius_i32).max(0) as usize;
        let max_y = (center_y as i32 + radius_i32).min((self.height - 1) as i32) as usize;

        // Check each cell in bounding box
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dx = x as i32 - center_x as i32;
                let dy = y as i32 - center_y as i32;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq <= radius_sq {
                    let index = y * self.width + x;
                    self.visible[index] = true;
                }
            }
        }
    }

    /// Hides all cells within radius (used by smoke clouds)
    pub fn hide_circle(&mut self, center_x: usize, center_y: usize, radius: u32) {
        let radius_sq = (radius * radius) as i32;
        let radius_i32 = radius as i32;

        // Calculate bounding box
        let min_x = (center_x as i32 - radius_i32).max(0) as usize;
        let max_x = (center_x as i32 + radius_i32).min((self.width - 1) as i32) as usize;
        let min_y = (center_y as i32 - radius_i32).max(0) as usize;
        let max_y = (center_y as i32 + radius_i32).min((self.height - 1) as i32) as usize;

        // Check each cell in bounding box
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dx = x as i32 - center_x as i32;
                let dy = y as i32 - center_y as i32;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq <= radius_sq {
                    let index = y * self.width + x;
                    self.visible[index] = false;
                }
            }
        }
    }

    /// Checks if a single cell is visible
    pub fn is_visible(&self, x: usize, y: usize) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }

        let index = y * self.width + x;
        self.visible[index]
    }

    /// Checks if a unit at FixedPos is visible
    pub fn is_unit_visible(&self, pos: &FixedPos) -> bool {
        // Convert FixedPos to grid coords (integer truncation)
        let x = pos.x.to_num::<i32>().max(0) as usize;
        let y = pos.y.to_num::<i32>().max(0) as usize;
        self.is_visible(x, y)
    }

    /// Returns visibility data as a flat Vec<u8> (0=hidden, 1=visible)
    /// Row-major order: index = y * width + x
    pub fn as_u8_vec(&self) -> Vec<u8> {
        self.visible.iter().map(|&v| v as u8).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_visibility_grid_new() {
        let grid = VisibilityGrid::new(64, 64);
        assert_eq!(grid.width, 64);
        assert_eq!(grid.height, 64);
        assert_eq!(grid.visible.len(), 64 * 64);

        // All cells should be hidden initially
        for cell in &grid.visible {
            assert!(!cell);
        }
    }

    #[test]
    fn test_reveal_circle() {
        let mut grid = VisibilityGrid::new(64, 64);

        // Reveal circle at (32, 32) with radius 5
        grid.reveal_circle(32, 32, 5);

        // Center should be visible
        assert!(grid.is_visible(32, 32));

        // Cells within radius should be visible
        assert!(grid.is_visible(32, 27)); // 5 cells away vertically
        assert!(grid.is_visible(32, 37)); // 5 cells away vertically
        assert!(grid.is_visible(27, 32)); // 5 cells away horizontally
        assert!(grid.is_visible(37, 32)); // 5 cells away horizontally

        // Cells at exact radius (on circle edge) should be visible
        assert!(grid.is_visible(32 + 3, 32 + 4)); // 3^2 + 4^2 = 25 = 5^2

        // Cells outside radius should be hidden
        assert!(!grid.is_visible(32, 26)); // 6 cells away vertically
        assert!(!grid.is_visible(32, 38)); // 6 cells away vertically
        assert!(!grid.is_visible(26, 32)); // 6 cells away horizontally
        assert!(!grid.is_visible(38, 32)); // 6 cells away horizontally
    }

    #[test]
    fn test_clear() {
        let mut grid = VisibilityGrid::new(64, 64);

        // Reveal some cells
        grid.reveal_circle(32, 32, 5);
        assert!(grid.is_visible(32, 32));

        // Clear
        grid.clear();
        assert!(!grid.is_visible(32, 32));
        assert!(!grid.is_visible(32, 27));
    }

    #[test]
    fn test_is_unit_visible() {
        let mut grid = VisibilityGrid::new(64, 64);
        grid.reveal_circle(32, 32, 5);

        // Unit at (32, 32) should be visible
        let pos = FixedPos::new(32, 32);
        assert!(grid.is_unit_visible(&pos));

        // Unit at (50, 50) should be hidden
        let pos = FixedPos::new(50, 50);
        assert!(!grid.is_unit_visible(&pos));
    }

    #[test]
    fn test_hide_circle() {
        let mut grid = VisibilityGrid::new(64, 64);

        // Reveal large area
        grid.reveal_circle(32, 32, 10);
        assert!(grid.is_visible(32, 32));
        assert!(grid.is_visible(32, 35));

        // Hide smaller area in center
        grid.hide_circle(32, 32, 3);
        assert!(!grid.is_visible(32, 32));
        assert!(!grid.is_visible(32, 35)); // 3 cells away, should be hidden

        // Cells outside hide radius should still be visible
        assert!(grid.is_visible(32, 37)); // 5 cells away, should still be visible
    }

    #[test]
    fn test_team_visibility_new() {
        let team_vis = TeamVisibility::new(64, 64);
        assert_eq!(team_vis.grids.len(), 2);
        assert_eq!(team_vis.grids[0].width, 64);
        assert_eq!(team_vis.grids[1].width, 64);
    }
}
