//! What every grid can do, whatever the position of its cells.

use std::fmt::Debug;

use crate::coordinate_system::CoordinateSystem;

/// The position of a cell in the linear buffer of a grid.
pub type GridIndex = usize;

/// A set of cells, each with an index and a position.
pub trait Grid<C: CoordinateSystem>: Clone {
    /// The position of a cell. If the cells of a grid have no position, use [`GridIndex`].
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

    /// Writes the neighbour of a cell in each direction into `neighbours`, at the index of the
    /// direction, or `None` if there is no cell.
    ///
    /// `neighbours` should have [`directions_count`](Self::directions_count) elements. The
    /// directions that do not fit are left out.
    fn neighbours_by_direction(&self, index: GridIndex, neighbours: &mut [Option<GridIndex>]);

    /// Returns the index of the cell at this position, or `None` outside the grid.
    #[must_use]
    fn index_from_pos(&self, pos: Self::Position) -> Option<GridIndex>;

    /// Returns the position of the cell at this index, or `None` outside the grid.
    #[must_use]
    fn pos_from_index(&self, index: GridIndex) -> Option<Self::Position>;
}

/// What can name a cell of a grid: its index, its position or its coordinates.
pub trait CellRef<C: CoordinateSystem, G: Grid<C>> {
    /// Returns the index of the cell, or `None` if a position or coordinates are outside the grid.
    ///
    /// An index is returned without a check.
    #[must_use]
    fn to_index(&self, grid: &G) -> Option<GridIndex>;

    /// Returns the position of the cell, or `None` if it is outside the grid.
    #[inline]
    #[must_use]
    fn to_pos(&self, grid: &G) -> Option<G::Position> {
        grid.pos_from_index(self.to_index(grid)?)
    }
}

impl<C: CoordinateSystem, G: Grid<C>> CellRef<C, G> for GridIndex {
    #[inline]
    fn to_index(&self, _grid: &G) -> Option<GridIndex> {
        Some(*self)
    }
}
