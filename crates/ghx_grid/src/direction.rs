//! What the directions of every coordinate system have in common.

use std::fmt;

#[cfg(doc)]
use crate::coordinate_system::CoordinateSystem;

/// The position of a direction in the
/// [list of its coordinate system](CoordinateSystem::directions).
///
/// [`GridDirection::index`] returns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DirectionIndex(usize);

impl DirectionIndex {
    /// Creates an index, without checking that a coordinate system has a direction there. The first
    /// direction has the index 0.
    #[inline]
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the index as a number, for example to read a `Vec` of your own that has a value for
    /// each direction.
    #[inline]
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl fmt::Display for DirectionIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A direction in a grid.
pub trait GridDirection: Copy {
    /// Returns the position of this direction in the
    /// [list of its coordinate system](CoordinateSystem::directions).
    ///
    /// A direction that leads to no cell in 2D, such as `ZForward` or `Up`, is not in the list. Its
    /// index is then not less than [`directions_count`](CoordinateSystem::directions_count).
    #[must_use]
    fn index(self) -> DirectionIndex;

    /// Returns the direction that points the other way.
    #[must_use]
    fn opposite(&self) -> Self;

    /// Returns the directions around this one, in the order of a counter-clockwise rotation seen
    /// from the side that this direction points to. The list is empty if the cells do not stay
    /// aligned with the grid when they turn around this direction, such as a side of a hex cell.
    #[must_use]
    fn rotation_basis(&self) -> &'static [Self];
}
