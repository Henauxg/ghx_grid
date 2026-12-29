//! What the rotations of every coordinate system have in common.

use std::fmt::{self, Debug};
use std::hash::Hash;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::cartesian::rotation::CartesianRotation;
use crate::hex::rotation::HexRotation;

/// The position of a rotation in [`Rotation::ALL`]. It is also the number of steps that the
/// rotation turns.
///
/// [`Rotation::index`] returns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RotationIndex(usize);

impl RotationIndex {
    /// Creates an index, without checking that a coordinate system has a rotation there. The index
    /// 0 is no rotation.
    #[inline]
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the index as a number, for example to read a `Vec` of your own that has a value for
    /// each rotation.
    #[inline]
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl fmt::Display for RotationIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A counter-clockwise rotation that keeps the cells aligned with the grid.
///
/// The default value is no rotation. Convert a rotation into a [`GridRotation`] to store it without
/// the type of its coordinate system.
pub trait Rotation:
    Copy + Debug + Default + Eq + Hash + Into<GridRotation> + Send + Sync + 'static
{
    /// Every rotation. It starts with no rotation, and each one turns one step more than the
    /// previous one.
    const ALL: &'static [Self];

    /// Returns the position of this rotation in [`ALL`](Self::ALL).
    #[must_use]
    fn index(self) -> RotationIndex;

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

/// A rotation on either kind of grid, for code that does not depend on the coordinate system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum GridRotation {
    /// A rotation on a square grid.
    Square(CartesianRotation),
    /// A rotation on a hex grid.
    Hex(HexRotation),
}

impl GridRotation {
    /// Returns the angle in radians, from 0 to a full turn.
    #[must_use]
    pub fn rad(self) -> f32 {
        match self {
            Self::Square(rotation) => rotation.rad(),
            Self::Hex(rotation) => rotation.rad(),
        }
    }
}

impl From<CartesianRotation> for GridRotation {
    fn from(rotation: CartesianRotation) -> Self {
        Self::Square(rotation)
    }
}

impl From<HexRotation> for GridRotation {
    fn from(rotation: HexRotation) -> Self {
        Self::Hex(rotation)
    }
}
