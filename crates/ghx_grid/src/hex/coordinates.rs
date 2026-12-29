//! The coordinate systems of hex grids.
//!
//! The cells have a pointy top. Each layer is a rectangle of cells. Rows and columns are counted
//! from 0, and the odd rows are shifted by half a cell to the right.
//!
//! This is the bottom left of a [`Hex2D`] grid, with the column and the row of each cell:
//!
//! ```text
//! 0,2   1,2   2,2
//!    0,1   1,1   2,1
//! 0,0   1,0   2,0
//! ```
//!
//! This is the top left of a layer of a [`Hex3D`] grid, seen from above:
//!
//! ```text
//! 0,0   1,0   2,0
//!    0,1   1,1   2,1
//! 0,2   1,2   2,2
//! ```
//!
//! A cell has up to six neighbours in its layer: the previous and the next cell of its row, and
//! two cells in each of the two rows next to it. For a cell on an even row, these two cells are in
//! the same column and in the previous one. For a cell on an odd row, they are in the same column
//! and in the next one.
//!
//! To get cells with a flat top, turn the grid by 90° clockwise when you draw it.
//! [`Side0`](HexDirection::Side0) then points down.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::axial_position::AxialPosition;
use super::direction::HexDirection;
use super::rotation::HexRotation;
use super::row_axis::{self, RowAxis};
use crate::cell_geometry::{ExactOffset, Tiling};
use crate::coordinate_system::CoordinateSystem;
use crate::position::{GridDelta, GridPosition};
use crate::regular_grid::{OddRowCountError, RegularGrid};

/// The directions of a [`Hex2D`] grid.
pub const HEX_2D_DIRECTIONS: &[HexDirection] = &[
    HexDirection::Side0,
    HexDirection::Side1,
    HexDirection::Side2,
    HexDirection::Side3,
    HexDirection::Side4,
    HexDirection::Side5,
];

/// The directions of a [`Hex3D`] grid.
pub const HEX_3D_DIRECTIONS: &[HexDirection] = &[
    HexDirection::Side0,
    HexDirection::Side1,
    HexDirection::Side2,
    HexDirection::Side3,
    HexDirection::Side4,
    HexDirection::Side5,
    HexDirection::Up,
    HexDirection::Down,
];

/// The coordinate system of a hex grid, for code that works in 2D and in 3D but not on other kinds
/// of grids.
pub trait HexCoordinates:
    CoordinateSystem<Direction = HexDirection, Rotation = HexRotation>
{
    /// Converts a position into axial coordinates.
    ///
    /// An axial coordinate above `i32::MAX`, which no valid grid has, is replaced by `i32::MAX`.
    #[must_use]
    fn axial_from_pos(&self, pos: GridPosition) -> AxialPosition;

    /// Converts axial coordinates into a position, or returns `None` if a coordinate of the
    /// position would be negative.
    #[must_use]
    fn pos_from_axial(&self, axial: AxialPosition) -> Option<GridPosition>;
}

/// The right-handed coordinate system of 2D hex grids. A cell has up to 6 neighbours.
///
/// `x` is the column and `y` is the row. The next row is higher.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Hex2D;

impl HexCoordinates for Hex2D {
    #[inline]
    fn axial_from_pos(&self, pos: GridPosition) -> AxialPosition {
        axial_from_pos(RowAxis::Y, pos)
    }

    #[inline]
    fn pos_from_axial(&self, axial: AxialPosition) -> Option<GridPosition> {
        pos_from_axial(RowAxis::Y, axial)
    }
}

impl CoordinateSystem for Hex2D {
    type Direction = HexDirection;
    type Rotation = HexRotation;

    #[inline]
    fn directions(&self) -> &'static [HexDirection] {
        HEX_2D_DIRECTIONS
    }

    #[inline]
    fn directions_count(&self) -> usize {
        HEX_2D_DIRECTIONS.len()
    }

    #[inline]
    fn up(&self) -> HexDirection {
        HexDirection::Up
    }

    fn check_looping(&self, grid: &RegularGrid<Self>) -> Result<(), OddRowCountError> {
        check_row_count(grid.size_y(), grid.is_looping_y())
    }

    #[inline]
    fn delta(&self, from: GridPosition, direction: HexDirection, units: i32) -> GridDelta {
        RowAxis::Y.delta(from, direction, units)
    }

    #[inline]
    fn distance(&self, from: GridPosition, delta: GridDelta) -> u32 {
        RowAxis::Y.distance(from, delta)
    }

    #[inline]
    fn tiling(&self) -> Tiling {
        Tiling::Hex
    }

    #[inline]
    fn exact_offset(&self, from: GridPosition, delta: GridDelta) -> ExactOffset {
        RowAxis::Y.exact_offset(from, delta)
    }

    #[inline]
    fn rotate(&self, offset: GridDelta, axis: HexDirection, rotation: HexRotation) -> GridDelta {
        RowAxis::Y.rotate(offset, axis, rotation)
    }

    #[inline]
    fn offset_at(&self, anchor: GridPosition, offset: GridDelta) -> GridDelta {
        RowAxis::Y.offset_at(anchor, offset)
    }
}

/// The right-handed coordinate system of 3D hex grids. A cell has up to 8 neighbours.
///
/// `x` is the column, `y` is the layer and `z` is the row. Seen from above with `x` to
/// the right, the next row is closer to the bottom of the view.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Hex3D;

impl HexCoordinates for Hex3D {
    #[inline]
    fn axial_from_pos(&self, pos: GridPosition) -> AxialPosition {
        axial_from_pos(RowAxis::Z, pos)
    }

    #[inline]
    fn pos_from_axial(&self, axial: AxialPosition) -> Option<GridPosition> {
        pos_from_axial(RowAxis::Z, axial)
    }
}

impl CoordinateSystem for Hex3D {
    type Direction = HexDirection;
    type Rotation = HexRotation;

    #[inline]
    fn directions(&self) -> &'static [HexDirection] {
        HEX_3D_DIRECTIONS
    }

    #[inline]
    fn directions_count(&self) -> usize {
        HEX_3D_DIRECTIONS.len()
    }

    #[inline]
    fn up(&self) -> HexDirection {
        HexDirection::Up
    }

    fn check_looping(&self, grid: &RegularGrid<Self>) -> Result<(), OddRowCountError> {
        check_row_count(grid.size_z(), grid.is_looping_z())
    }

    #[inline]
    fn delta(&self, from: GridPosition, direction: HexDirection, units: i32) -> GridDelta {
        RowAxis::Z.delta(from, direction, units)
    }

    #[inline]
    fn distance(&self, from: GridPosition, delta: GridDelta) -> u32 {
        RowAxis::Z.distance(from, delta)
    }

    #[inline]
    fn tiling(&self) -> Tiling {
        Tiling::Hex
    }

    #[inline]
    fn exact_offset(&self, from: GridPosition, delta: GridDelta) -> ExactOffset {
        RowAxis::Z.exact_offset(from, delta)
    }

    #[inline]
    fn rotate(&self, offset: GridDelta, axis: HexDirection, rotation: HexRotation) -> GridDelta {
        RowAxis::Z.rotate(offset, axis, rotation)
    }

    #[inline]
    fn offset_at(&self, anchor: GridPosition, offset: GridDelta) -> GridDelta {
        RowAxis::Z.offset_at(anchor, offset)
    }
}

/// The first and the last row must have a different shift to fit together.
fn check_row_count(row_count: u32, is_looping: bool) -> Result<(), OddRowCountError> {
    if is_looping && !row_count.is_multiple_of(2) {
        return Err(OddRowCountError { row_count });
    }
    Ok(())
}

fn axial_from_pos(axis: RowAxis, pos: GridPosition) -> AxialPosition {
    let pos = axis.swap_rows(pos);
    AxialPosition {
        q: row_axis::to_i32(i64::from(pos.x) - i64::from(pos.y / 2)),
        r: row_axis::to_i32(i64::from(pos.y)),
        layer: row_axis::to_i32(i64::from(pos.z)),
    }
}

fn pos_from_axial(axis: RowAxis, axial: AxialPosition) -> Option<GridPosition> {
    let column = i64::from(axial.q) + i64::from(axial.r >> 1);
    Some(axis.swap_rows(GridPosition {
        x: u32::try_from(column).ok()?,
        y: u32::try_from(axial.r).ok()?,
        z: u32::try_from(axial.layer).ok()?,
    }))
}
