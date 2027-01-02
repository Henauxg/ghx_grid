//! The exact places of cells and corners, in whole numbers.

use std::ops::{Add, Sub};

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// How the cells of a layer fit together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tiling {
    /// Squares.
    Square,
    /// Hexes. [`HexTop`](crate::layout::HexTop) says whether they have a pointy or a flat top.
    Hex,
}

/// The difference between two points of a grid, in units that give whole numbers for the centres,
/// the corners and the middles of the sides of the cells.
///
/// | | Square | Hex |
/// | --- | --- | --- |
/// | `x` | 2 for each column | 4 for each column, 2 for the shift of a row |
/// | `y` | 2 for each row | 6 for each row |
/// | `up` | 2 for each layer | 4 for each layer |
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ExactOffset {
    /// The difference along the rows.
    pub x: i64,
    /// The difference across the rows of a layer.
    pub y: i64,
    /// The difference in height.
    pub up: i64,
}

impl ExactOffset {
    /// Creates a difference between two points.
    #[inline]
    #[must_use]
    pub fn new(x: i64, y: i64, up: i64) -> Self {
        Self { x, y, up }
    }

    /// Returns whether this can lead from the centre of a cell to itself, to a corner, or to the
    /// middle of a side, on a square or a hex grid.
    #[cfg(feature = "serde")]
    pub(crate) fn is_point_of_cell(self) -> bool {
        let is_on_hex =
            HEX_CORNERS.contains(&(self.x, self.y)) || HEX_SIDES.contains(&(self.x, self.y));
        let is_on_square = (-1..=1).contains(&self.x) && (-1..=1).contains(&self.y);
        self.up == 0 && (is_on_hex || is_on_square)
    }
}

/// Each difference stops at the limits of `i64` instead of overflowing.
impl Add for ExactOffset {
    type Output = Self;

    #[inline]
    fn add(self, other: Self) -> Self {
        Self::new(
            self.x.saturating_add(other.x),
            self.y.saturating_add(other.y),
            self.up.saturating_add(other.up),
        )
    }
}

/// Each difference stops at the limits of `i64` instead of overflowing.
impl Sub for ExactOffset {
    type Output = Self;

    #[inline]
    fn sub(self, other: Self) -> Self {
        Self::new(
            self.x.saturating_sub(other.x),
            self.y.saturating_sub(other.y),
            self.up.saturating_sub(other.up),
        )
    }
}

/// The corners of a hex, from its centre.
const HEX_CORNERS: [(i64, i64); 6] = [(0, 4), (2, 2), (2, -2), (0, -4), (-2, -2), (-2, 2)];

/// The middles of the sides of a hex, from its centre.
const HEX_SIDES: [(i64, i64); 6] = [(2, 0), (1, 3), (-1, 3), (-2, 0), (-1, -3), (1, -3)];

/// Two parallel sides of a cell.
pub(crate) struct Sides {
    /// A direction across them.
    across: ExactOffset,
    /// How far they are from the centre in this direction.
    pub(crate) distance: i64,
}

/// The number of pairs of sides of a cell, for the tiling that has the most.
pub(crate) const SIDE_PAIRS_COUNT: usize = 4;

impl Sides {
    const fn new(x: i64, y: i64, up: i64, distance: i64) -> Self {
        Self {
            across: ExactOffset { x, y, up },
            distance,
        }
    }

    /// Returns how far an offset goes across these sides, in the units of [`distance`](Self::distance).
    #[inline]
    pub(crate) fn project(&self, offset: ExactOffset) -> i64 {
        // The numbers of a direction are small.
        self.across.x * offset.x + self.across.y * offset.y + self.across.up * offset.up
    }
}

const SQUARE_SIDE_PAIRS: [Sides; SIDE_PAIRS_COUNT] = [
    Sides::new(1, 0, 0, 1),
    Sides::new(0, 1, 0, 1),
    Sides::new(0, 0, 1, 1),
    // A square has one pair less than a hex. No line goes across this one.
    Sides::new(0, 0, 0, 1),
];
const HEX_SIDE_PAIRS: [Sides; SIDE_PAIRS_COUNT] = [
    Sides::new(1, 0, 0, 2),
    Sides::new(1, 1, 0, 4),
    Sides::new(1, -1, 0, 4),
    Sides::new(0, 0, 1, 2),
];

/// How far a point is from the centre of a cell on the same layer.
pub(crate) enum LayerDistance {
    Square { columns: u64, rows: u64 },
    Hex { steps: u64 },
}

impl Tiling {
    /// Returns each pair of sides. A square has fewer than a hex, so its last pair is one that no
    /// line crosses.
    pub(crate) fn sides(self) -> &'static [Sides; SIDE_PAIRS_COUNT] {
        match self {
            Self::Square => &SQUARE_SIDE_PAIRS,
            Self::Hex => &HEX_SIDE_PAIRS,
        }
    }

    /// Returns the dot product. With [`squared_cell`](Self::squared_cell), it gives real lengths
    /// and angles. A layer is as high as a cell is wide.
    #[inline]
    pub(crate) fn dot(self, a: ExactOffset, b: ExactOffset) -> i128 {
        let product = |a: i64, b: i64| i128::from(a) * i128::from(b);
        let (x, y, up) = (product(a.x, b.x), product(a.y, b.y), product(a.up, b.up));
        match self {
            Self::Square => x + y + up,
            Self::Hex => 3 * x + y + 3 * up,
        }
    }

    /// Returns how many units of an [`ExactOffset`] a column or a layer has.
    #[inline]
    pub(crate) fn units_per_cell(self) -> i64 {
        match self {
            Self::Square => 2,
            Self::Hex => 4,
        }
    }

    /// Returns how many units of an [`ExactOffset`] a row has.
    #[inline]
    pub(crate) fn units_per_row(self) -> i64 {
        match self {
            Self::Square => 2,
            Self::Hex => 6,
        }
    }

    /// Returns the squared distance between the centres of two neighbours, in the units of
    /// [`dot`](Self::dot).
    pub(crate) fn squared_cell(self) -> i128 {
        match self {
            Self::Square => 4,
            Self::Hex => 48,
        }
    }

    /// Returns the place of a cell on three axes, where each step to a neighbour changes a
    /// coordinate by at most 1. `centre` leads to it from the centre of another cell.
    #[inline]
    pub(crate) fn coordinates(self, centre: ExactOffset) -> [i64; 3] {
        let ExactOffset { x, y, up } = centre;
        match self {
            Self::Square => [x / 2, y / 2, up / 2],
            Self::Hex => {
                let row = y / 6;
                [(x - 2 * row) / 4, row, up / 4]
            }
        }
    }

    /// Returns the number of steps to the centre of a cell, from the centre of another one. On a
    /// square grid, `way` can also start at a corner, which is one column and one row away from the
    /// cells around it, or in the middle of a side, which is one column or one row away from them.
    #[inline]
    pub(crate) fn steps_away(self, way: ExactOffset) -> u64 {
        let on_layer = match self {
            Self::Square => way.x.unsigned_abs().div_ceil(2) + way.y.unsigned_abs().div_ceil(2),
            Self::Hex => hex_steps(way.x, way.y),
        };
        on_layer + (way.up / self.units_per_cell()).unsigned_abs()
    }

    /// Returns the number of neighbours of a cell from which a step to this cell goes away from the
    /// start of `way`, as [`steps_away`](Self::steps_away) measures it.
    #[inline]
    pub(crate) fn last_steps_count(self, way: ExactOffset) -> u8 {
        let (x, y) = (way.x.abs(), way.y.abs());
        let on_layer = match self {
            Self::Square => u8::from(x > 1) + u8::from(y > 1),
            Self::Hex if x == 0 && y == 0 => 0,
            // The cells in a straight line from the start.
            Self::Hex if y == 0 || y == 3 * x => 1,
            Self::Hex => 2,
        };
        on_layer + u8::from(way.up != 0)
    }

    /// Returns whether an offset on a layer leads from the centre of a cell to another centre.
    fn is_centre(self, x: i64, y: i64) -> bool {
        match self {
            Self::Square => x % 2 == 0 && y % 2 == 0,
            Self::Hex => y % 6 == 0 && (x - y / 3) % 4 == 0,
        }
    }

    /// Returns how far a point is from the centre of a cell on the same layer. The point is the
    /// centre or the corner of a cell, or the middle of a side. On a square grid, a corner is one
    /// column and one row away from the cells around it, and the middle of a side is one column or
    /// one row away from its two cells. On a hex grid, both are one step away from these cells.
    pub(crate) fn distance_on_layer(self, x: i64, y: i64) -> LayerDistance {
        match self {
            Self::Square => LayerDistance::Square {
                columns: x.unsigned_abs().div_ceil(2),
                rows: y.unsigned_abs().div_ceil(2),
            },
            Self::Hex if self.is_centre(x, y) => LayerDistance::Hex {
                steps: hex_steps(x, y),
            },
            Self::Hex => {
                let edge = HEX_CORNERS.iter().chain(&HEX_SIDES);
                let centres = edge.map(|(dx, dy)| (x - dx, y - dy));
                let steps = centres
                    .filter(|&(x, y)| self.is_centre(x, y))
                    .map(|(x, y)| hex_steps(x, y) + 1);
                LayerDistance::Hex {
                    steps: steps.min().unwrap_or(u64::MAX),
                }
            }
        }
    }

    /// Returns the corner between two sides of a cell, from its centre, or `None` if these sides do
    /// not touch each other. `a` and `b` lead to the centres of the neighbours on these sides.
    pub(crate) fn corner_between(self, a: ExactOffset, b: ExactOffset) -> Option<ExactOffset> {
        let is_on_layer = a.up == 0 && b.up == 0;
        let (is_corner, cells) = match self {
            Self::Square => (self.dot(a, b) == 0, 2),
            Self::Hex => (a != b && self.dot(a, b) > 0, 3),
        };
        (is_on_layer && is_corner)
            .then(|| ExactOffset::new((a.x + b.x) / cells, (a.y + b.y) / cells, 0))
    }
}

fn hex_steps(x: i64, y: i64) -> u64 {
    let r = y / 6;
    let q = (x - 2 * r) / 4;
    q.unsigned_abs()
        .max(r.unsigned_abs())
        .max((q + r).unsigned_abs())
}
