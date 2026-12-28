//! Conversions from the position of a cell of a square grid to the center of this cell, relative to
//! the grid.
//!
//! The origin is the corner of the cell at position 0. The `Transform` of the grid is not applied.
//! `cell_size` is the size of a cell on each axis.

use bevy::math::{Vec2, Vec3};
use ghx_grid::position::GridPosition;

/// Returns the center of the cell at this position, in 3D.
#[inline]
#[must_use]
pub fn get_translation_from_grid_pos_3d(grid_pos: &GridPosition, cell_size: &Vec3) -> Vec3 {
    get_translation_from_grid_coords_3d(grid_pos.x, grid_pos.y, grid_pos.z, cell_size)
}

/// Returns the center of the cell at these coordinates, in 3D.
#[inline]
#[must_use]
pub fn get_translation_from_grid_coords_3d(x: u32, y: u32, z: u32, cell_size: &Vec3) -> Vec3 {
    Vec3 {
        x: (x as f32 + 0.5) * cell_size.x,
        y: (y as f32 + 0.5) * cell_size.y,
        z: (z as f32 + 0.5) * cell_size.z,
    }
}

/// Returns the center of the cell at this position, in 2D.
#[inline]
#[must_use]
pub fn get_translation_from_grid_pos_2d(grid_pos: &GridPosition, cell_size: &Vec2) -> Vec2 {
    get_translation_from_grid_coords_2d(grid_pos.x, grid_pos.y, cell_size)
}

/// Returns the center of the cell at these coordinates, in 2D.
#[inline]
#[must_use]
pub fn get_translation_from_grid_coords_2d(x: u32, y: u32, cell_size: &Vec2) -> Vec2 {
    Vec2 {
        x: (x as f32 + 0.5) * cell_size.x,
        y: (y as f32 + 0.5) * cell_size.y,
    }
}
