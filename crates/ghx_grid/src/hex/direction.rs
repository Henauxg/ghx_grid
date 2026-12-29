//! The directions of hex grids.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::direction::{DirectionIndex, GridDirection};

/// One of the sides of a cell of a hex grid, or the layer above or below it.
///
/// Seen from above, `Side0` points to the right, and each next side points 60° further
/// counter-clockwise. These angles are for cells with a pointy top.
/// [`HexTop::Flat`](crate::layout::HexTop::Flat) turns all of them by 90° clockwise. In 2D, "above"
/// is the side of the viewer.
///
/// `Side1` and `Side2` lead to the next row in 2D and to the previous row in 3D. `Side4` and
/// `Side5` lead to the other one. [`coordinates`](super::coordinates) shows how the rows are
/// placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum HexDirection {
    /// 0°, to the next column.
    #[default]
    Side0 = 0,
    /// 60°
    Side1 = 1,
    /// 120°
    Side2 = 2,
    /// 180°, to the previous column.
    Side3 = 3,
    /// 240°
    Side4 = 4,
    /// 300°
    Side5 = 5,
    /// To the next layer. In 2D, it leads to no cell and is only a rotation axis, which points
    /// towards the viewer.
    Up = 6,
    /// To the previous layer. In 2D, it leads to no cell and is only a rotation axis, which points
    /// away from the viewer.
    Down = 7,
}

impl GridDirection for HexDirection {
    fn opposite(&self) -> Self {
        match self {
            Self::Side0 => Self::Side3,
            Self::Side1 => Self::Side4,
            Self::Side2 => Self::Side5,
            Self::Side3 => Self::Side0,
            Self::Side4 => Self::Side1,
            Self::Side5 => Self::Side2,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    fn rotation_basis(&self) -> &'static [Self] {
        match self {
            Self::Up => &[
                Self::Side0,
                Self::Side1,
                Self::Side2,
                Self::Side3,
                Self::Side4,
                Self::Side5,
            ],
            Self::Down => &[
                Self::Side5,
                Self::Side4,
                Self::Side3,
                Self::Side2,
                Self::Side1,
                Self::Side0,
            ],
            _ => &[],
        }
    }
}

impl From<HexDirection> for DirectionIndex {
    fn from(direction: HexDirection) -> Self {
        direction as Self
    }
}
