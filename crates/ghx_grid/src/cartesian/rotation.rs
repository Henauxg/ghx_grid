//! The rotations of square grids.

use std::f32::consts::FRAC_PI_2;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rotation::{Rotation, RotationIndex};

/// A counter-clockwise rotation by a number of quarter turns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum CartesianRotation {
    /// No rotation.
    #[default]
    Rot0,
    /// 90°
    Rot90,
    /// 180°
    Rot180,
    /// 270°
    Rot270,
}

impl Rotation for CartesianRotation {
    const ALL: &'static [Self] = &[Self::Rot0, Self::Rot90, Self::Rot180, Self::Rot270];

    fn index(self) -> RotationIndex {
        RotationIndex::new(self as usize)
    }

    fn rotated(self, by: Self) -> Self {
        match by {
            Self::Rot0 => self,
            Self::Rot90 => self.next(),
            Self::Rot180 => self.opposite(),
            Self::Rot270 => self.opposite().next(),
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Rot0 => Self::Rot90,
            Self::Rot90 => Self::Rot180,
            Self::Rot180 => Self::Rot270,
            Self::Rot270 => Self::Rot0,
        }
    }

    fn opposite(self) -> Self {
        self.next().next()
    }

    fn rad(self) -> f32 {
        match self {
            Self::Rot0 => 0.0,
            Self::Rot90 => FRAC_PI_2,
            Self::Rot180 => 2.0 * FRAC_PI_2,
            Self::Rot270 => 3.0 * FRAC_PI_2,
        }
    }
}
