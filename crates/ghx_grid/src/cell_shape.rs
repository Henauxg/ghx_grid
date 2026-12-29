//! Sets of cells that move and turn together, such as the body of an actor.

use std::collections::HashSet;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::cartesian::coordinates::{Cartesian2D, Cartesian3D, CartesianCoordinates};
use crate::cartesian::direction::CartesianDirection;
use crate::coordinate_system::CoordinateSystem;
use crate::hex::coordinates::{Hex2D, Hex3D};
use crate::position::{CellPosition, GridDelta};
use crate::rotation::Rotation;

/// A set of cells around an anchor, such as the body of an actor, the cells of a spell or the brush
/// of an editor.
///
/// The anchor is the cell that says where the shape is. The shape does not have to cover it: a cone
/// can start next to its caster. [`RegularGrid::place`](crate::regular_grid::RegularGrid::place)
/// returns the cells that the shape covers in a grid.
///
/// By default, a rectangle or a box turns around its centre, and any other shape turns around its
/// anchor. If a rotation swaps an odd and an even size, such as in a 2x3 rectangle, the turned
/// cells cannot have the same centre. The shape is then half a cell closer to the lowest
/// coordinates on both axes.
///
/// ```
/// use ghx_grid::cartesian::rotation::CartesianRotation;
/// use ghx_grid::cell_shape::CellShape;
/// use ghx_grid::position::CellPosition;
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(8, 8);
/// let horse = CellShape::rect(2, 1).pivot_on_anchor();
///
/// let anchor = CellPosition::new_xy(3, 0);
/// let cells = grid.place(anchor, &horse, CartesianRotation::Rot90);
/// let cells: Option<Vec<_>> = cells.map(Iterator::collect);
/// assert_eq!(cells, Some(vec![anchor, CellPosition::new_xy(3, 1)]));
///
/// // Its second cell would be below the grid.
/// assert!(grid.place(anchor, &horse, CartesianRotation::Rot270).is_none());
/// ```
///
/// A shape contains the offset of each of its cells for each rotation, so a large one takes a lot
/// of memory. Changing it through Bevy's reflection does not update the other rotations.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        from = "UnturnedShape<C>",
        into = "UnturnedShape<C>",
        bound(
            serialize = "C::Direction: Serialize",
            deserialize = "C::Direction: Deserialize<'de>"
        )
    )
)]
pub struct CellShape<C: CoordinateSystem> {
    /// The offsets of the cells for each rotation. They start from an anchor on an even row.
    offsets: Vec<Vec<GridDelta>>,
    pivot: Pivot,
    axis: C::Direction,
}

/// The point that a shape turns around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum Pivot {
    Anchor,
    Centre,
}

/// What a [`CellShape`] is made from.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        rename = "CellShape",
        bound(
            serialize = "C::Direction: Serialize",
            deserialize = "C::Direction: Deserialize<'de>"
        )
    )
)]
struct UnturnedShape<C: CoordinateSystem> {
    offsets: Vec<GridDelta>,
    pivot: Pivot,
    axis: C::Direction,
}

impl<C: CoordinateSystem> From<UnturnedShape<C>> for CellShape<C> {
    fn from(mut shape: UnturnedShape<C>) -> Self {
        let mut known = HashSet::new();
        shape.offsets.retain(|&offset| known.insert(offset));
        let rotations = C::Rotation::ALL.iter();
        Self {
            offsets: rotations.map(|&rotation| shape.turned(rotation)).collect(),
            pivot: shape.pivot,
            axis: shape.axis,
        }
    }
}

impl<C: CoordinateSystem> From<CellShape<C>> for UnturnedShape<C> {
    fn from(shape: CellShape<C>) -> Self {
        Self {
            offsets: shape.offsets.into_iter().next().unwrap_or_default(),
            pivot: shape.pivot,
            axis: shape.axis,
        }
    }
}

impl<C: CoordinateSystem> UnturnedShape<C> {
    fn turned(&self, rotation: C::Rotation) -> Vec<GridDelta> {
        let system = C::default();
        let mut turned: Vec<_> = self
            .offsets
            .iter()
            .map(|&offset| system.rotate(offset, self.axis, rotation))
            .collect();
        if self.pivot == Pivot::Centre {
            if let (Some(before), Some(after)) = (Bounds::new(&self.offsets), Bounds::new(&turned))
            {
                let shift = before.shift_to_same_centre(after);
                for offset in &mut turned {
                    *offset = add(*offset, shift);
                }
            }
        }
        turned
    }
}

impl CellShape<Cartesian2D> {
    /// Creates a rectangle. Its anchor is its cell with the lowest coordinates.
    #[must_use]
    pub fn rect(size_x: u32, size_y: u32) -> Self {
        Self::new_box(size_x, size_y, 1)
    }
}

impl CellShape<Cartesian3D> {
    /// Creates a box. Its anchor is its cell with the lowest coordinates.
    #[must_use]
    pub fn cuboid(size_x: u32, size_y: u32, size_z: u32) -> Self {
        Self::new_box(size_x, size_y, size_z)
    }

    /// Makes the shape turn around this axis. By default, it is `YForward`.
    #[must_use]
    pub fn with_rotation_axis(self, axis: CartesianDirection) -> Self {
        UnturnedShape {
            axis,
            ..self.into()
        }
        .into()
    }
}

impl<C: CartesianCoordinates> CellShape<C> {
    /// Makes a box turn around its anchor instead of its centre. Other shapes already do.
    #[must_use]
    pub fn pivot_on_anchor(self) -> Self {
        UnturnedShape {
            pivot: Pivot::Anchor,
            ..self.into()
        }
        .into()
    }

    fn new_box(size_x: u32, size_y: u32, size_z: u32) -> Self {
        let mut offsets = Vec::new();
        for dz in 0..to_i32(size_z) {
            for dy in 0..to_i32(size_y) {
                offsets.extend((0..to_i32(size_x)).map(|dx| GridDelta::new(dx, dy, dz)));
            }
        }
        Self::new(offsets, Pivot::Centre)
    }
}

impl CellShape<Hex2D> {
    /// Creates a shape with the cells up to `radius` steps away from its anchor.
    #[must_use]
    pub fn radius(radius: u32) -> Self {
        let radius = to_i32(radius);
        let mut offsets = Vec::new();
        for dy in -radius..=radius {
            offsets.extend((-radius..=radius).map(|dx| GridDelta::new(dx, dy, 0)));
        }
        Self::new(within(&Hex2D, radius, offsets), Pivot::Anchor)
    }
}

impl CellShape<Hex3D> {
    /// Creates a shape with the cells up to `radius` steps away from its anchor on the same layer,
    /// repeated on `height` layers. The anchor is on the lowest one.
    #[must_use]
    pub fn radius(radius: u32, height: u32) -> Self {
        let radius = to_i32(radius);
        let mut layer = Vec::new();
        for dz in -radius..=radius {
            layer.extend((-radius..=radius).map(|dx| GridDelta::new(dx, 0, dz)));
        }
        let layer = within(&Hex3D, radius, layer);
        let mut offsets = Vec::new();
        for dy in 0..to_i32(height) {
            offsets.extend(layer.iter().map(|&offset| GridDelta { dy, ..offset }));
        }
        Self::new(offsets, Pivot::Anchor)
    }
}

impl<C: CoordinateSystem> CellShape<C> {
    /// Creates a shape from the offset between the anchor and each cell. It turns around its
    /// anchor. An offset that is given twice counts once.
    ///
    /// On a hex grid, the offsets start from an anchor on an even row.
    /// [`CoordinateSystem::delta`] returns such an offset for a direction, if `from` is on row 0.
    #[must_use]
    pub fn from_offsets(offsets: impl IntoIterator<Item = GridDelta>) -> Self {
        Self::new(offsets.into_iter().collect(), Pivot::Anchor)
    }

    /// Moves the anchor to the cell at the offset `anchor` from the current one. Without a
    /// rotation, the shape covers the same cells as before if you place it on that cell.
    ///
    /// A shape that turns around its anchor now turns around the new one. A box that turns around
    /// its centre still does.
    ///
    /// On a hex grid, this offset starts from an even row, like those of
    /// [`from_offsets`](Self::from_offsets).
    #[must_use]
    pub fn with_anchor(self, anchor: GridDelta) -> Self {
        let mut shape = UnturnedShape::from(self);
        for offset in &mut shape.offsets {
            *offset = offset_between::<C>(anchor, *offset);
        }
        shape.into()
    }

    fn new(offsets: Vec<GridDelta>, pivot: Pivot) -> Self {
        UnturnedShape {
            offsets,
            pivot,
            axis: C::default().up(),
        }
        .into()
    }

    /// Returns the offsets of the cells for a rotation. They start from an anchor on an even row.
    #[inline]
    pub(crate) fn offsets(&self, rotation: C::Rotation) -> &[GridDelta] {
        self.offsets
            .get(rotation.index().get())
            .map_or(&[], Vec::as_slice)
    }
}

/// The lowest and the highest offset on each axis.
#[derive(Clone, Copy)]
struct Bounds {
    min: GridDelta,
    max: GridDelta,
}

impl Bounds {
    /// Returns `None` if there are no offsets.
    fn new(offsets: &[GridDelta]) -> Option<Self> {
        let (&first, others) = offsets.split_first()?;
        let start = Self {
            min: first,
            max: first,
        };
        Some(others.iter().fold(start, |Self { min, max }, offset| Self {
            min: GridDelta::new(
                min.dx.min(offset.dx),
                min.dy.min(offset.dy),
                min.dz.min(offset.dz),
            ),
            max: GridDelta::new(
                max.dx.max(offset.dx),
                max.dy.max(offset.dy),
                max.dz.max(offset.dz),
            ),
        }))
    }

    /// Returns the move that gives `other` the same centre as these bounds, or a centre half a cell
    /// lower on each axis where the size of only one of them is odd.
    fn shift_to_same_centre(self, other: Self) -> GridDelta {
        let shift = |min: i32, max: i32, other_min: i32, other_max: i32| {
            let doubled = i64::from(min) + i64::from(max);
            let other_doubled = i64::from(other_min) + i64::from(other_max);
            let shift = (doubled - other_doubled).div_euclid(2);
            shift.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
        };
        GridDelta::new(
            shift(self.min.dx, self.max.dx, other.min.dx, other.max.dx),
            shift(self.min.dy, self.max.dy, other.min.dy, other.max.dy),
            shift(self.min.dz, self.max.dz, other.min.dz, other.max.dz),
        )
    }
}

/// Keeps the offsets that are up to `radius` steps long.
fn within<C: CoordinateSystem>(
    system: &C,
    radius: i32,
    mut offsets: Vec<GridDelta>,
) -> Vec<GridDelta> {
    let start = CellPosition::default();
    offsets.retain(|&offset| system.distance(start, offset) <= radius.unsigned_abs());
    offsets
}

/// Returns the offset from the cell at `from` to the cell at `to`. All three offsets start from an
/// even row.
fn offset_between<C: CoordinateSystem>(from: GridDelta, to: GridDelta) -> GridDelta {
    let difference = GridDelta::new(
        to.dx.saturating_sub(from.dx),
        to.dy.saturating_sub(from.dy),
        to.dz.saturating_sub(from.dz),
    );
    // If `from` is on an odd row, this difference starts from an odd row. `offset_at` converts in
    // the other direction, and moves a whole row by the same number of columns.
    let parity = |delta: i32| u32::from(delta % 2 != 0);
    let start = CellPosition::new(0, parity(from.dy), parity(from.dz));
    let columns = C::default()
        .offset_at(start, difference)
        .dx
        .saturating_sub(difference.dx);
    GridDelta {
        dx: difference.dx.saturating_sub(columns),
        ..difference
    }
}

fn add(a: GridDelta, b: GridDelta) -> GridDelta {
    GridDelta::new(
        a.dx.saturating_add(b.dx),
        a.dy.saturating_add(b.dy),
        a.dz.saturating_add(b.dz),
    )
}

/// Converts a size. It stops at `i32::MAX`, because an offset is an `i32`.
fn to_i32(size: u32) -> i32 {
    i32::try_from(size).unwrap_or(i32::MAX)
}
