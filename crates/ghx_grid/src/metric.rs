//! Ways to count the distance between cells.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::cell_geometry::{ExactOffset, LayerDistance, Tiling};
use crate::coordinate_system::CoordinateSystem;
use crate::position::CellPosition;
use crate::regular_grid::RegularGrid;

/// What a diagonal costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Diagonals {
    /// Each one costs 1, like a straight step.
    One,
    /// The first one costs 1, the second one 2, the third one 1, and so on.
    Alternating,
    /// Each one costs 2. If the cells are on one layer, or `vertical` has the same value, the
    /// distance is the number of steps between cells that share a side.
    Two,
    /// Each one costs its real length. If the cells are on one layer, or `vertical` has the same
    /// value, the distance is the length of the straight line between the centres of the cells,
    /// rounded up.
    StraightLine,
}

/// How to count the distance between two cells.
///
/// ```
/// use ghx_grid::metric::{Diagonals, Metric};
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(8, 8);
/// let (from, to) = ((0, 0).into(), (5, 3).into());
/// let distance = |diagonals| Metric::new(diagonals).distance(&grid, from, to);
/// assert_eq!(distance(Diagonals::One), 5);
/// assert_eq!(distance(Diagonals::Alternating), 6);
/// assert_eq!(distance(Diagonals::Two), 8);
/// // The square root of 34 is 5.8.
/// assert_eq!(distance(Diagonals::StraightLine), 6);
/// ```
///
/// A layer of a hex grid has no diagonals, so [`Diagonals::One`], [`Diagonals::Alternating`] and
/// [`Diagonals::Two`] all count the steps between two of its cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Metric {
    /// What a diagonal of a layer costs.
    pub diagonals: Diagonals,
    /// What a diagonal between layers costs, or `None` to ignore the height.
    ///
    /// The distance on the layer and the number of layers are combined in the same way as the
    /// columns and the rows of a square layer.
    pub vertical: Option<Diagonals>,
}

impl Metric {
    /// Creates a metric where the diagonals between layers cost the same as those of a layer.
    #[must_use]
    pub fn new(diagonals: Diagonals) -> Self {
        Self {
            diagonals,
            vertical: Some(diagonals),
        }
    }

    /// Changes what a diagonal between layers costs. `None` ignores the height.
    #[must_use]
    pub fn with_vertical(self, vertical: Option<Diagonals>) -> Self {
        Self { vertical, ..self }
    }

    /// Returns the distance between two cells. The shortest way can go around an axis that loops.
    ///
    /// Both cells must be in the grid. Otherwise, the result means nothing.
    #[must_use]
    pub fn distance<C: CoordinateSystem>(
        self,
        grid: &RegularGrid<C>,
        from: CellPosition,
        to: CellPosition,
    ) -> u32 {
        let system = grid.coord_system();
        let offsets = grid.deltas(from, to);
        let distances =
            offsets.map(|delta| self.measure(system.tiling(), system.exact_offset(from, delta)));
        distances.min().unwrap_or(u32::MAX)
    }

    /// Returns the distance between the closest cells of two bodies, or `None` if a body has no
    /// cell.
    ///
    /// Two bodies that overlap are at a distance of 0. On one layer, two bodies that share a side
    /// are at a distance of 1. If they only touch at a corner, they are at a distance of 1 or 2,
    /// which depends on what a diagonal costs.
    #[must_use]
    pub fn body_distance<C: CoordinateSystem>(
        self,
        grid: &RegularGrid<C>,
        a: impl IntoIterator<Item = CellPosition>,
        b: impl IntoIterator<Item = CellPosition, IntoIter: Clone>,
    ) -> Option<u32> {
        let b = b.into_iter();
        let distances = a.into_iter().flat_map(|from| {
            let to_each = b.clone();
            to_each.map(move |to| self.distance(grid, from, to))
        });
        distances.min()
    }

    /// Returns the distance from the centre or the corner of a cell to the centre of another one.
    pub(crate) fn measure(self, tiling: Tiling, offset: ExactOffset) -> u32 {
        let layers = offset.up.unsigned_abs() / 2;
        let is_straight = self.diagonals == Diagonals::StraightLine;
        if is_straight && self.vertical == Some(Diagonals::StraightLine) {
            return straight_length(tiling, offset);
        }
        let on_layer = if is_straight {
            straight_length(tiling, ExactOffset { up: 0, ..offset })
        } else {
            let distance = match tiling.distance_on_layer(offset.x, offset.y) {
                LayerDistance::Square { columns, rows } => self.diagonals.combine(columns, rows),
                LayerDistance::Hex { steps } => u32::try_from(steps).unwrap_or(u32::MAX),
            };
            // The step from a corner to a cell around it costs 1, even if a diagonal costs 2.
            let is_corner = tiling == Tiling::Square && offset.x % 2 != 0;
            if is_corner && self.diagonals == Diagonals::Two {
                distance - 1
            } else {
                distance
            }
        };
        match self.vertical {
            Some(vertical) => vertical.combine(on_layer.into(), layers),
            None => on_layer,
        }
    }
}

impl Diagonals {
    /// Returns the length of a move by `a` cells along an axis and by `b` cells along another one.
    fn combine(self, a: u64, b: u64) -> u32 {
        let (long, short) = (a.max(b), a.min(b));
        let length = match self {
            Self::One => long,
            Self::Alternating => long.saturating_add(short / 2),
            Self::Two => long.saturating_add(short),
            Self::StraightLine => {
                let square = |side: u64| u128::from(side) * u128::from(side);
                return round_up_root(square(long).saturating_add(square(short)));
            }
        };
        u32::try_from(length).unwrap_or(u32::MAX)
    }
}

/// Returns the number of cells in a straight line, rounded up.
fn straight_length(tiling: Tiling, offset: ExactOffset) -> u32 {
    let squared_length = tiling.dot(offset, offset).unsigned_abs();
    // A whole number of cells is long enough for a line if its square is large enough for the
    // rounded square of the line.
    round_up_root(squared_length.div_ceil(tiling.squared_cell().unsigned_abs()))
}

/// Returns the square root, rounded up. It stops at the limit of a `u32`.
pub(crate) fn round_up_root(square: u128) -> u32 {
    let root = square.isqrt();
    let rounded = if root * root < square { root + 1 } else { root };
    u32::try_from(rounded).unwrap_or(u32::MAX)
}
