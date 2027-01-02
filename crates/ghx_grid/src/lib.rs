//! Structures and algorithms for 2D and 3D grids, square or hex.
//!
//! A [`RegularGrid`](regular_grid::RegularGrid) describes a grid: its size, its coordinate system
//! and the axes that loop. A [`GridData`](grid_data::GridData) adds a value for each cell.
//!
//! ```
//! use ghx_grid::cartesian::direction::CartesianDirection;
//! use ghx_grid::position::CellPosition;
//! use ghx_grid::regular_grid::RegularGrid;
//!
//! // Leaving the grid on the left leads to its right side.
//! let grid = RegularGrid::new_cartesian_2d(8, 4).looping_x();
//! let corner = CellPosition::new_xy(0, 0);
//! let left = grid.step(corner, CartesianDirection::XBackward);
//! assert_eq!(left, Some(CellPosition::new_xy(7, 0)));
//! assert_eq!(grid.step(corner, CartesianDirection::YBackward), None);
//!
//! let mut heights = grid.new_grid_data(0);
//! assert!(heights.set(corner, 3));
//! assert_eq!(heights.get(corner), Some(&3));
//! assert_eq!(heights.get((8, 0)), None);
//! ```

pub mod area;
pub mod cartesian;
pub mod cell_geometry;
pub mod cell_point;
mod cell_set;
pub mod cell_shape;
pub mod coordinate_system;
pub mod direction;
pub mod edge_data;
mod field_of_view;
pub mod grid;
pub mod grid_data;
pub mod hex;
pub mod layout;
mod line_walk;
pub mod metric;
pub mod obstacles;
#[cfg(feature = "pathfinding")]
pub mod pathfinding;
pub mod position;
pub mod regular_grid;
pub mod rotation;
pub mod sight;

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
