//! Where a cell is in a grid, and how far another one is from it.

use std::fmt;
use std::ops::Mul;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// The position of a cell on each axis. Each coordinate starts at 0.
///
/// In 2D, `z` is 0.
#[derive(Default, Hash, Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component, Hash))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CellPosition {
    /// The position on the X axis.
    pub x: u32,
    /// The position on the Y axis.
    pub y: u32,
    /// The position on the Z axis.
    pub z: u32,
}

impl CellPosition {
    /// Creates a position in 3D.
    #[inline]
    #[must_use]
    pub fn new(x: u32, y: u32, z: u32) -> Self {
        Self { x, y, z }
    }

    /// Creates a position in 2D, where `z` is 0.
    #[inline]
    #[must_use]
    pub fn new_xy(x: u32, y: u32) -> Self {
        Self { x, y, z: 0 }
    }
}

impl From<(u32, u32)> for CellPosition {
    fn from((x, y): (u32, u32)) -> Self {
        Self::new_xy(x, y)
    }
}

impl From<(u32, u32, u32)> for CellPosition {
    fn from((x, y, z): (u32, u32, u32)) -> Self {
        Self::new(x, y, z)
    }
}

impl fmt::Display for CellPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "x: {}, y: {}, z: {}", self.x, self.y, self.z)
    }
}

/// The difference between two positions.
#[derive(Default, Hash, Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component, Hash))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct GridDelta {
    /// The difference on the X axis.
    pub dx: i32,
    /// The difference on the Y axis.
    pub dy: i32,
    /// The difference on the Z axis.
    pub dz: i32,
}

impl GridDelta {
    /// Creates a difference between two positions.
    #[inline]
    #[must_use]
    pub fn new(dx: i32, dy: i32, dz: i32) -> Self {
        Self { dx, dy, dz }
    }
}

/// Each difference stops at the limits of `i32` instead of overflowing.
impl Mul<i32> for GridDelta {
    type Output = Self;

    fn mul(self, factor: i32) -> Self {
        Self {
            dx: self.dx.saturating_mul(factor),
            dy: self.dy.saturating_mul(factor),
            dz: self.dz.saturating_mul(factor),
        }
    }
}
