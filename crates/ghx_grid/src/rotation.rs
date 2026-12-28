//! What the rotations of every coordinate system have in common.

use std::fmt::Debug;
use std::hash::Hash;

/// A counter-clockwise rotation that keeps the cells aligned with the grid.
///
/// The default value is no rotation.
pub trait Rotation: Copy + Debug + Default + Eq + Hash + Send + Sync + 'static {
    /// Every rotation. It starts with no rotation, and each one turns one step more than the
    /// previous one.
    const ALL: &'static [Self];

    /// Returns the position of this rotation in [`ALL`](Self::ALL).
    #[must_use]
    fn index(self) -> usize;

    /// Returns this rotation followed by the rotation `by`.
    #[must_use]
    fn rotated(self, by: Self) -> Self;

    /// Returns this rotation, turned one step more.
    #[must_use]
    fn next(self) -> Self;

    /// Returns this rotation, turned half a turn more.
    #[must_use]
    fn opposite(self) -> Self;

    /// Returns the angle in radians, from 0 to a full turn.
    #[must_use]
    fn rad(self) -> f32;
}
