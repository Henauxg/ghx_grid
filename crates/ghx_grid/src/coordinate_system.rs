//! What makes one kind of grid different from another.

use crate::direction::GridDirection;
use crate::position::{GridDelta, GridPosition};
use crate::rotation::Rotation;

/// The rules of a kind of grid: which cells touch each other, and how to move, measure and turn.
///
/// It does not depend on the size of a grid.
/// [`RegularGrid`](crate::regular_grid::RegularGrid) adds the edges and the axes that loop.
pub trait CoordinateSystem: Default + Clone + Sync + Send + 'static {
    /// The directions of this system.
    type Direction: GridDirection;

    /// The rotations that keep the cells aligned with the grid.
    type Rotation: Rotation;

    /// Returns each direction that leads to a neighbour of a cell. The position of a direction in
    /// this list is its [index](crate::direction::DirectionIndex).
    #[must_use]
    fn directions(&self) -> &'static [Self::Direction];

    /// Returns the number of directions, which is the largest number of neighbours of a cell.
    #[must_use]
    fn directions_count(&self) -> usize;

    /// Returns the default rotation axis: Z in 2D, Y in 3D.
    #[must_use]
    fn up(&self) -> Self::Direction;

    /// Returns the change in position when moving `units` cells in `direction` from `from`.
    ///
    /// In some systems, it depends on `from`. `i32::MIN` has no opposite, so a move by `i32::MIN`
    /// units can end one cell too early.
    #[must_use]
    fn delta(&self, from: GridPosition, direction: Self::Direction, units: i32) -> GridDelta;

    /// Returns the number of steps needed to move by `delta` from `from`, without obstacles.
    #[must_use]
    fn distance(&self, from: GridPosition, delta: GridDelta) -> u32;

    /// Turns `offset` around `axis`, counter-clockwise when seen from the side that `axis` points
    /// to.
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
    fn offset_at(&self, anchor: GridPosition, offset: GridDelta) -> GridDelta;
}
