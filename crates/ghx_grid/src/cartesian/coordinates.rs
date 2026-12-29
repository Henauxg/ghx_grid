//! The coordinate systems of square grids.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::cartesian::direction::CartesianDirection;
use crate::cartesian::rotation::CartesianRotation;
use crate::cell_geometry::{ExactOffset, Tiling};
use crate::coordinate_system::CoordinateSystem;
use crate::position::{CellPosition, GridDelta};

/// The directions of a [`Cartesian2D`] grid.
pub const CARTESIAN_2D_DIRECTIONS: &[CartesianDirection] = &[
    CartesianDirection::XForward,
    CartesianDirection::YForward,
    CartesianDirection::XBackward,
    CartesianDirection::YBackward,
];

/// The directions of a [`Cartesian3D`] grid.
pub const CARTESIAN_3D_DIRECTIONS: &[CartesianDirection] = &[
    CartesianDirection::XForward,
    CartesianDirection::YForward,
    CartesianDirection::XBackward,
    CartesianDirection::YBackward,
    CartesianDirection::ZForward,
    CartesianDirection::ZBackward,
];

/// The coordinate system of a square grid, for code that works in 2D and in 3D but not on other
/// kinds of grids.
pub trait CartesianCoordinates:
    CoordinateSystem<Direction = CartesianDirection, Rotation = CartesianRotation>
{
}

/// The right-handed coordinate system of 2D square grids. A cell has up to 4 neighbours.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Cartesian2D;

impl CartesianCoordinates for Cartesian2D {}

impl CoordinateSystem for Cartesian2D {
    type Direction = CartesianDirection;
    type Rotation = CartesianRotation;

    #[inline]
    fn directions(&self) -> &'static [CartesianDirection] {
        CARTESIAN_2D_DIRECTIONS
    }

    #[inline]
    fn directions_count(&self) -> usize {
        CARTESIAN_2D_DIRECTIONS.len()
    }

    #[inline]
    fn up(&self) -> CartesianDirection {
        CartesianDirection::ZForward
    }

    #[inline]
    fn delta(&self, _from: CellPosition, direction: CartesianDirection, units: i32) -> GridDelta {
        delta(direction, units)
    }

    #[inline]
    fn distance(&self, _from: CellPosition, delta: GridDelta) -> u32 {
        distance(delta)
    }

    #[inline]
    fn tiling(&self) -> Tiling {
        Tiling::Square
    }

    #[inline]
    fn exact_offset(&self, _from: CellPosition, delta: GridDelta) -> ExactOffset {
        exact_offset(delta.dx, delta.dy, delta.dz)
    }

    #[inline]
    fn rotate(
        &self,
        offset: GridDelta,
        axis: CartesianDirection,
        rotation: CartesianRotation,
    ) -> GridDelta {
        rotate(offset, axis, rotation)
    }

    #[inline]
    fn offset_at(&self, _anchor: CellPosition, offset: GridDelta) -> GridDelta {
        offset
    }
}

/// The right-handed coordinate system of 3D square grids. A cell has up to 6 neighbours.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Cartesian3D;

impl CartesianCoordinates for Cartesian3D {}

impl CoordinateSystem for Cartesian3D {
    type Direction = CartesianDirection;
    type Rotation = CartesianRotation;

    #[inline]
    fn directions(&self) -> &'static [CartesianDirection] {
        CARTESIAN_3D_DIRECTIONS
    }

    #[inline]
    fn directions_count(&self) -> usize {
        CARTESIAN_3D_DIRECTIONS.len()
    }

    #[inline]
    fn up(&self) -> CartesianDirection {
        CartesianDirection::YForward
    }

    #[inline]
    fn delta(&self, _from: CellPosition, direction: CartesianDirection, units: i32) -> GridDelta {
        delta(direction, units)
    }

    #[inline]
    fn distance(&self, _from: CellPosition, delta: GridDelta) -> u32 {
        distance(delta)
    }

    #[inline]
    fn tiling(&self) -> Tiling {
        Tiling::Square
    }

    #[inline]
    fn exact_offset(&self, _from: CellPosition, delta: GridDelta) -> ExactOffset {
        exact_offset(delta.dx, delta.dz, delta.dy)
    }

    #[inline]
    fn rotate(
        &self,
        offset: GridDelta,
        axis: CartesianDirection,
        rotation: CartesianRotation,
    ) -> GridDelta {
        rotate(offset, axis, rotation)
    }

    #[inline]
    fn offset_at(&self, _anchor: CellPosition, offset: GridDelta) -> GridDelta {
        offset
    }
}

#[inline]
fn delta(direction: CartesianDirection, units: i32) -> GridDelta {
    // `i32::MIN` has no opposite.
    let back = units.saturating_neg();
    match direction {
        CartesianDirection::XForward => GridDelta::new(units, 0, 0),
        CartesianDirection::YForward => GridDelta::new(0, units, 0),
        CartesianDirection::ZForward => GridDelta::new(0, 0, units),
        CartesianDirection::XBackward => GridDelta::new(back, 0, 0),
        CartesianDirection::YBackward => GridDelta::new(0, back, 0),
        CartesianDirection::ZBackward => GridDelta::new(0, 0, back),
    }
}

#[inline]
fn distance(GridDelta { dx, dy, dz }: GridDelta) -> u32 {
    dx.unsigned_abs()
        .saturating_add(dy.unsigned_abs())
        .saturating_add(dz.unsigned_abs())
}

fn exact_offset(columns: i32, rows: i32, layers: i32) -> ExactOffset {
    let double = |cells| 2 * i64::from(cells);
    ExactOffset::new(double(columns), double(rows), double(layers))
}

fn rotate(offset: GridDelta, axis: CartesianDirection, rotation: CartesianRotation) -> GridDelta {
    use crate::rotation::Rotation;

    let quarter_turn = |GridDelta { dx, dy, dz }| match axis {
        CartesianDirection::XForward => GridDelta::new(dx, dz.saturating_neg(), dy),
        CartesianDirection::XBackward => GridDelta::new(dx, dz, dy.saturating_neg()),
        CartesianDirection::YForward => GridDelta::new(dz, dy, dx.saturating_neg()),
        CartesianDirection::YBackward => GridDelta::new(dz.saturating_neg(), dy, dx),
        CartesianDirection::ZForward => GridDelta::new(dy.saturating_neg(), dx, dz),
        CartesianDirection::ZBackward => GridDelta::new(dy, dx.saturating_neg(), dz),
    };
    (0..rotation.index().get()).fold(offset, |turned, _| quarter_turn(turned))
}
