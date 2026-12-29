//! The exact places of cells and corners, in whole numbers.

use std::cmp::Ordering;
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

/// The difference between two points of a grid, in units that give whole numbers for the centres
/// and the corners of the cells.
///
/// | | Square | Hex |
/// | --- | --- | --- |
/// | `x` | 2 for each column | 2 for each column, 1 for the shift of a row |
/// | `y` | 2 for each row | 3 for each row |
/// | `up` | 2 for each layer | 2 for each layer |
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

    /// Returns whether this can lead from the centre of a cell to one of its corners, on a square
    /// or a hex grid.
    #[cfg(feature = "serde")]
    pub(crate) fn is_corner(self) -> bool {
        // In these units, the corners of a hex include those of a square.
        self.up == 0 && HEX_CORNERS.contains(&(self.x, self.y))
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
const HEX_CORNERS: [(i64, i64); 6] = [(0, 2), (1, 1), (1, -1), (0, -2), (-1, -1), (-1, 1)];

/// Two parallel sides of a cell.
struct Sides {
    /// A direction across them.
    across: ExactOffset,
    /// How far they are from the centre in this direction.
    distance: i64,
}

impl Sides {
    const fn new(x: i64, y: i64, up: i64, distance: i64) -> Self {
        Self {
            across: ExactOffset { x, y, up },
            distance,
        }
    }
}

const SQUARE_SIDES: [Sides; 3] = [
    Sides::new(1, 0, 0, 1),
    Sides::new(0, 1, 0, 1),
    Sides::new(0, 0, 1, 1),
];
const HEX_SIDES: [Sides; 4] = [
    Sides::new(1, 0, 0, 1),
    Sides::new(1, 1, 0, 2),
    Sides::new(1, -1, 0, 2),
    Sides::new(0, 0, 1, 1),
];

/// How far a point is from the centre of a cell on the same layer.
pub(crate) enum LayerDistance {
    Square { columns: u64, rows: u64 },
    Hex { steps: u64 },
}

impl Tiling {
    fn sides(self) -> &'static [Sides] {
        match self {
            Self::Square => &SQUARE_SIDES,
            Self::Hex => &HEX_SIDES,
        }
    }

    /// Returns the dot product. With [`squared_cell`](Self::squared_cell), it gives real lengths
    /// and angles. A layer is as high as a cell is wide.
    pub(crate) fn dot(self, a: ExactOffset, b: ExactOffset) -> i128 {
        let product = |a: i64, b: i64| i128::from(a) * i128::from(b);
        let (x, y, up) = (product(a.x, b.x), product(a.y, b.y), product(a.up, b.up));
        match self {
            Self::Square => x + y + up,
            Self::Hex => 3 * x + y + 3 * up,
        }
    }

    /// Returns the squared distance between the centres of two neighbours, in the units of
    /// [`dot`](Self::dot).
    pub(crate) fn squared_cell(self) -> i128 {
        match self {
            Self::Square => 4,
            Self::Hex => 12,
        }
    }

    /// Returns whether an offset on a layer leads from the centre of a cell to another centre.
    fn is_centre(self, x: i64, y: i64) -> bool {
        match self {
            Self::Square => x % 2 == 0 && y % 2 == 0,
            Self::Hex => y % 3 == 0 && (x - y / 3) % 2 == 0,
        }
    }

    /// Returns how far a point is from the centre of a cell on the same layer. The point is the
    /// centre or the corner of a cell. A corner is one column and one row, or one step, away from
    /// the cells around it.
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
                let centres = HEX_CORNERS.iter().map(|(dx, dy)| (x - dx, y - dy));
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
    let r = y / 3;
    let q = (x - r) / 2;
    q.unsigned_abs()
        .max(r.unsigned_abs())
        .max((q + r).unsigned_abs())
}

/// The part of a line that is in a cell, from 0 at the start of the line to 1 at its end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LinePart {
    pub(crate) enter: Fraction,
    pub(crate) leave: Fraction,
}

impl LinePart {
    /// Returns whether the line only touches the cell at one point.
    pub(crate) fn is_point(&self) -> bool {
        self.enter == self.leave
    }
}

/// A line between two points. Its results are exact.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ExactLine {
    pub(crate) tiling: Tiling,
    pub(crate) start: ExactOffset,
    pub(crate) end: ExactOffset,
}

impl ExactLine {
    pub(crate) fn change(&self) -> ExactOffset {
        self.end - self.start
    }

    /// Returns the part of the line that is in the cell whose centre is at `centre`, or `None` if
    /// the line does not touch this cell. The sides of a cell belong to it.
    pub(crate) fn part_in(&self, centre: ExactOffset) -> Option<LinePart> {
        let (start, change) = (self.start - centre, self.change());
        let mut enter = Fraction {
            numerator: 0,
            denominator: 1,
        };
        let mut leave = Fraction {
            numerator: 1,
            denominator: 1,
        };
        for sides in self.tiling.sides() {
            let distance = sides.distance;
            let position = project(sides.across, start);
            let slope = project(sides.across, change);
            if slope == 0 {
                if position.abs() > distance {
                    return None;
                }
                continue;
            }
            // Seen from the direction of the line, its slope is positive.
            let position = position * slope.signum();
            let denominator = slope.abs();
            enter = enter.max(Fraction {
                numerator: -distance - position,
                denominator,
            });
            leave = leave.min(Fraction {
                numerator: distance - position,
                denominator,
            });
        }
        (enter <= leave).then_some(LinePart { enter, leave })
    }
}

/// A fraction with a positive denominator.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fraction {
    numerator: i64,
    denominator: i64,
}

impl Ord for Fraction {
    fn cmp(&self, other: &Self) -> Ordering {
        let product = |a: i64, b: i64| i128::from(a) * i128::from(b);
        let left = product(self.numerator, other.denominator);
        left.cmp(&product(other.numerator, self.denominator))
    }
}

impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Fraction {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Fraction {}

/// Returns the dot product with a direction of [`Tiling::sides`], which only has small numbers.
fn project(across: ExactOffset, point: ExactOffset) -> i64 {
    across.x * point.x + across.y * point.y + across.up * point.up
}
