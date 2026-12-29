//! The rotations of hex grids.

use std::f32::consts::FRAC_PI_3;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rotation::{Rotation, RotationIndex};

/// A counter-clockwise rotation by a number of sixths of a turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum HexRotation {
    /// No rotation.
    #[default]
    Rot0,
    /// 60°
    Rot60,
    /// 120°
    Rot120,
    /// 180°
    Rot180,
    /// 240°
    Rot240,
    /// 300°
    Rot300,
}

impl Rotation for HexRotation {
    const ALL: &'static [Self] = &[
        Self::Rot0,
        Self::Rot60,
        Self::Rot120,
        Self::Rot180,
        Self::Rot240,
        Self::Rot300,
    ];

    fn index(self) -> RotationIndex {
        RotationIndex::new(self as usize)
    }

    fn rotated(self, by: Self) -> Self {
        (0..by.index().get()).fold(self, |rotation, _| rotation.next())
    }

    fn next(self) -> Self {
        match self {
            Self::Rot0 => Self::Rot60,
            Self::Rot60 => Self::Rot120,
            Self::Rot120 => Self::Rot180,
            Self::Rot180 => Self::Rot240,
            Self::Rot240 => Self::Rot300,
            Self::Rot300 => Self::Rot0,
        }
    }

    fn opposite(self) -> Self {
        self.rotated(Self::Rot180)
    }

    fn rad(self) -> f32 {
        self.index().get() as f32 * FRAC_PI_3
    }
}
