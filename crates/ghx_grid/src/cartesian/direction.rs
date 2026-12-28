//! The directions of square grids.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::direction::{DirectionIndex, GridDirection};

/// One of the two ways along an axis of a square grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum CartesianDirection {
    /// X+
    #[default]
    XForward = 0,
    /// Y+
    YForward = 1,
    /// X-
    XBackward = 2,
    /// Y-
    YBackward = 3,
    /// Z+
    ZForward = 4,
    /// Z-
    ZBackward = 5,
}

impl GridDirection for CartesianDirection {
    fn opposite(&self) -> Self {
        match self {
            Self::XForward => Self::XBackward,
            Self::XBackward => Self::XForward,
            Self::YForward => Self::YBackward,
            Self::YBackward => Self::YForward,
            Self::ZForward => Self::ZBackward,
            Self::ZBackward => Self::ZForward,
        }
    }

    fn rotation_basis(&self) -> &'static [Self] {
        match self {
            Self::XForward => &[
                Self::YForward,
                Self::ZForward,
                Self::YBackward,
                Self::ZBackward,
            ],
            Self::XBackward => &[
                Self::ZForward,
                Self::YForward,
                Self::ZBackward,
                Self::YBackward,
            ],
            Self::YForward => &[
                Self::ZForward,
                Self::XForward,
                Self::ZBackward,
                Self::XBackward,
            ],
            Self::YBackward => &[
                Self::XForward,
                Self::ZForward,
                Self::XBackward,
                Self::ZBackward,
            ],
            Self::ZForward => &[
                Self::XForward,
                Self::YForward,
                Self::XBackward,
                Self::YBackward,
            ],
            Self::ZBackward => &[
                Self::YForward,
                Self::XForward,
                Self::YBackward,
                Self::XBackward,
            ],
        }
    }
}

impl From<CartesianDirection> for DirectionIndex {
    fn from(direction: CartesianDirection) -> Self {
        direction as Self
    }
}
