//! Hex grids: their coordinate systems, directions, rotations and axial coordinates.
//!
//! ```
//! use ghx_grid::hex::direction::HexDirection;
//! use ghx_grid::position::CellPosition;
//! use ghx_grid::regular_grid::RegularGrid;
//!
//! // Row 1 is shifted by half a cell to the right.
//! let grid = RegularGrid::new_hex_2d(4, 3);
//! let start = CellPosition::new_xy(1, 0);
//! let above: Vec<_> = [HexDirection::Side2, HexDirection::Side1]
//!     .into_iter()
//!     .filter_map(|side| grid.step(start, side))
//!     .collect();
//! assert_eq!(above, [CellPosition::new_xy(0, 1), CellPosition::new_xy(1, 1)]);
//! ```

pub mod axial_position;
pub mod coordinates;
pub mod direction;
pub mod rotation;

mod row_axis;
