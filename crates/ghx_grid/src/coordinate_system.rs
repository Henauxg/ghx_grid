//! What makes one kind of grid different from another.

use crate::cell_geometry::{ExactOffset, Tiling};
use crate::direction::GridDirection;
use crate::position::{CellPosition, GridDelta};
use crate::regular_grid::{OddRowCountError, RegularGrid};
use crate::rotation::Rotation;

/// The rules of a kind of grid: which cells touch each other, and how to move, measure and turn.
///
/// Only [`check_looping`](Self::check_looping) depends on the size of a grid.
/// [`RegularGrid`] adds the edges and the axes that loop.
///
/// An implementation must follow these rules, because
/// [`GridData::flood_fill`](crate::grid_data::GridData::flood_fill) relies on them:
///
/// - The next and the previous cell on the X axis are neighbours.
/// - A step in any direction changes `x` by 1 at most.
/// - [`delta`](Self::delta) does not depend on the column `x` of the cell.
pub trait CoordinateSystem: Default + Clone + Sync + Send + 'static {
    /// The directions of this system.
    type Direction: GridDirection;

    /// The rotations that keep the cells aligned with the grid.
    type Rotation: Rotation;

    /// Returns each direction that leads to a neighbour of a cell. The position of a direction in
    /// this list is its [index](GridDirection::index).
    #[must_use]
    fn directions(&self) -> &'static [Self::Direction];

    /// Returns the number of directions, which is the largest number of neighbours of a cell.
    #[must_use]
    fn directions_count(&self) -> usize;

    /// Returns the default rotation axis: Z in 2D, Y in 3D.
    #[must_use]
    fn up(&self) -> Self::Direction;

    /// Checks that the axes of `grid` that loop can do so. By default, every axis can.
    ///
    /// Reading a grid with `serde` calls this method. The methods that make the rows of a hex grid
    /// loop also call it. The other `looping_*` methods do not.
    ///
    /// # Errors
    ///
    /// Returns an error if the rows of a hex grid loop and their number is odd.
    fn check_looping(&self, _grid: &RegularGrid<Self>) -> Result<(), OddRowCountError> {
        Ok(())
    }

    /// Returns the change in position when moving `units` cells in `direction` from `from`.
    ///
    /// In some systems, it depends on the row of `from`, but never on its column `x`.
    ///
    /// `i32::MIN` has no opposite, so a move by `i32::MIN` units can end one cell too early.
    #[must_use]
    fn delta(&self, from: CellPosition, direction: Self::Direction, units: i32) -> GridDelta;

    /// Returns the number of steps needed to move by `delta` from `from`, without obstacles.
    #[must_use]
    fn distance(&self, from: CellPosition, delta: GridDelta) -> u32;

    /// Returns how the cells of a layer fit together.
    #[must_use]
    fn tiling(&self) -> Tiling;

    /// Returns the exact difference between the centre of the cell `from` and the centre of the
    /// cell at `delta` from it.
    #[must_use]
    fn exact_offset(&self, from: CellPosition, delta: GridDelta) -> ExactOffset;

    /// Turns `offset` around `axis`, counter-clockwise when seen from the side that `axis` points
    /// to. It does not change if `axis` has an empty
    /// [`rotation_basis`](GridDirection::rotation_basis).
    ///
    /// The offset starts from a cell on an even row. Use [`offset_at`](Self::offset_at) to apply
    /// the result to another cell.
    #[must_use]
    fn rotate(
        &self,
        offset: GridDelta,
        axis: Self::Direction,
        rotation: Self::Rotation,
    ) -> GridDelta;

    /// Converts an offset that starts from a cell on an even row into the same offset from
    /// `anchor`.
    #[must_use]
    fn offset_at(&self, anchor: CellPosition, offset: GridDelta) -> GridDelta;
}
