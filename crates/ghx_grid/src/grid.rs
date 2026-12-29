//! What every grid can do, whatever the position of its cells.

use std::fmt::{self, Debug};

#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(all(feature = "reflect", feature = "serde"))]
use bevy::reflect::{ReflectDeserialize, ReflectSerialize};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::coordinate_system::CoordinateSystem;

/// The index of a cell in the linear buffer of a grid.
///
/// The methods of a grid return it, such as
/// [`RegularGrid::index_from_pos`](crate::regular_grid::RegularGrid::index_from_pos).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Hash))]
#[cfg_attr(
    all(feature = "reflect", feature = "serde"),
    reflect(Serialize, Deserialize)
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct CellIndex(usize);

impl CellIndex {
    /// Creates an index, without checking that a grid has a cell there. The first cell has the
    /// index 0.
    #[inline]
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the index as a number, for example to read a `Vec` of your own that has a value for
    /// each cell.
    #[inline]
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl fmt::Display for CellIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A set of cells, each with an index and a position.
pub trait Grid<C: CoordinateSystem>: Clone {
    /// The position of a cell. If the cells of a grid have no position, use [`CellIndex`].
    type Position: Copy + Debug;

    /// Returns the coordinate system of this grid.
    #[must_use]
    fn coord_system(&self) -> &C;

    /// Returns the largest number of neighbours of a cell.
    #[must_use]
    fn directions_count(&self) -> usize;

    /// Returns the number of cells.
    #[must_use]
    fn cell_count(&self) -> usize;

    /// Writes the neighbour of a cell in each direction into `neighbours`, at the
    /// [index](crate::direction::GridDirection::index) of the direction, or `None` if there is no
    /// cell.
    ///
    /// `neighbours` should have [`directions_count`](Self::directions_count) elements. The
    /// directions that do not fit are left out.
    fn neighbours_by_direction(&self, index: CellIndex, neighbours: &mut [Option<CellIndex>]);

    /// Returns the index of the cell at this position, or `None` outside the grid.
    #[must_use]
    fn index_from_pos(&self, pos: Self::Position) -> Option<CellIndex>;

    /// Returns the position of the cell at this index, or `None` outside the grid.
    #[must_use]
    fn pos_from_index(&self, index: CellIndex) -> Option<Self::Position>;
}

/// What can name a cell of a grid: its index, its position or its coordinates.
pub trait CellRef<C: CoordinateSystem, G: Grid<C>> {
    /// Returns the index of the cell, or `None` if a position or coordinates are outside the grid.
    ///
    /// An index is returned without a check.
    #[must_use]
    fn to_index(&self, grid: &G) -> Option<CellIndex>;

    /// Returns the position of the cell, or `None` if it is outside the grid.
    #[inline]
    #[must_use]
    fn to_pos(&self, grid: &G) -> Option<G::Position> {
        grid.pos_from_index(self.to_index(grid)?)
    }
}

impl<C: CoordinateSystem, G: Grid<C>> CellRef<C, G> for CellIndex {
    #[inline]
    fn to_index(&self, _grid: &G) -> Option<CellIndex> {
        Some(*self)
    }
}
