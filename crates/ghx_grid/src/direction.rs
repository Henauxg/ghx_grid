//! What the directions of every coordinate system have in common.

/// The position of a direction in the list of its coordinate system.
pub type DirectionIndex = usize;

/// A direction in a grid.
pub trait GridDirection: Into<DirectionIndex> + Copy {
    /// Returns the direction that points the other way.
    #[must_use]
    fn opposite(&self) -> Self;

    /// Returns the directions around this one, in the order of a counter-clockwise rotation seen
    /// from the side that this direction points to. The list is empty if the cells do not stay
    /// aligned with the grid when they turn around this direction, such as a side of a hex cell.
    #[must_use]
    fn rotation_basis(&self) -> &'static [Self];
}
