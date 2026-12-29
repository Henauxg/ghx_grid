//! Coordinates that make the maths of hex grids simple.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// The position of a cell of a hex grid, in axial coordinates.
///
/// In a [`CellPosition`](crate::position::CellPosition), a step in the same direction changes the
/// column of a cell in a different way on odd and even rows. In axial coordinates, it always adds
/// the same values. <https://www.redblobgames.com/grids/hexagons/#coordinates-axial> describes
/// these coordinates. In its drawings, the next row is lower, as in `Hex3D`.
///
/// [`HexCoordinates`](super::coordinates::HexCoordinates) converts between the two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component, Hash))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct AxialPosition {
    /// The column minus `row / 2`, where the division rounds down. It is negative for some cells of
    /// a grid.
    pub q: i32,
    /// The row.
    pub r: i32,
    /// The layer. It is 0 in 2D.
    pub layer: i32,
}

impl AxialPosition {
    /// Creates a position in axial coordinates.
    #[inline]
    #[must_use]
    pub fn new(q: i32, r: i32, layer: i32) -> Self {
        Self { q, r, layer }
    }
}
