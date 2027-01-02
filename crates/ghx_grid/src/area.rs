//! Areas described by their geometry, such as an explosion, an aura or a breath.
//!
//! A [`CellShape`](crate::cell_shape::CellShape) is a fixed set of cells. An [`Area`] can aim at
//! any cell, or at any [`CellPoint`], and stop at obstacles.

use std::cell::OnceCell;
use std::num::NonZeroU8;
use std::slice;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize};

use crate::cell_geometry::{ExactOffset, Tiling};
use crate::cell_point::CellPoint;
use crate::cell_set::CellSet;
use crate::coordinate_system::CoordinateSystem;
use crate::field_of_view::FieldOfView;
use crate::metric::{self, Diagonals, Metric, StraightLine};
use crate::obstacles::Obstacles;
use crate::position::CellPosition;
use crate::regular_grid::RegularGrid;
use crate::sight::LinesOfSight;

/// The largest number of cells on an axis of a grid for which cones and lines are exact.
///
/// It is the same for every kind of grid. On an axis with more cells, a cone or a line can contain
/// wrong cells.
///
/// There is one exception, at any size. If [`Aim::measured_in`] gets a metric that uses
/// [`Diagonals::StraightLine`] only on a layer or only between layers, the length is rounded. The
/// end of a cone or a line can then contain a cell that is too far by a tiny fraction of a cell.
pub const MAX_EXACT_AXIS: u32 = 1 << 23;

/// The point or the body from which an [`Area`] starts.
///
/// A [`CellPoint`] converts into it. A [`CellPosition`] or its coordinates convert into the centre
/// of this cell, and a list of positions converts into a body.
///
/// The cells around a corner, and the two cells of a side, are at a distance of 1 from it. On a hex
/// grid, [`Diagonals::StraightLine`] also rounds the distance from a side to the two cells at its
/// ends to 1.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct AreaOrigin {
    kind: OriginKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum OriginKind {
    Body(Vec<CellPosition>),
    /// A corner or the middle of a side. The centre of a cell is a body, so that equal origins are
    /// always stored in the same way.
    Point(
        #[cfg_attr(
            feature = "serde",
            serde(deserialize_with = "read_point_beside_centre")
        )]
        CellPoint,
    ),
}

/// Reads the point of an [`OriginKind::Point`]. Fails if it is the centre of a cell.
#[cfg(feature = "serde")]
fn read_point_beside_centre<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<CellPoint, D::Error> {
    use serde::de::Error;

    let point = CellPoint::deserialize(deserializer)?;
    if point.is_centre() {
        return Err(D::Error::custom(
            "an area that starts at the centre of a cell must have this cell as its body",
        ));
    }
    Ok(point)
}

impl AreaOrigin {
    /// Starts at the centre of a cell.
    #[must_use]
    pub fn cell(cell: impl Into<CellPosition>) -> Self {
        Self::body([cell.into()])
    }

    /// Starts from the cells of a body. Distances start from its closest cell.
    #[must_use]
    pub fn body(cells: impl IntoIterator<Item = CellPosition>) -> Self {
        Self {
            kind: OriginKind::Body(cells.into_iter().collect()),
        }
    }

    /// Starts at a point of a cell. The centre is the same origin as the [`cell`](Self::cell).
    #[must_use]
    pub fn point(point: CellPoint) -> Self {
        if point.is_centre() {
            return Self::cell(point.cell);
        }
        Self {
            kind: OriginKind::Point(point),
        }
    }

    fn viewpoints<C: CoordinateSystem>(&self, grid: &RegularGrid<C>) -> Vec<CellPoint> {
        let is_inside = |viewpoint: &CellPoint| grid.contains(viewpoint.cell);
        match &self.kind {
            OriginKind::Body(cells) => {
                let centres = cells.iter().copied().map(CellPoint::centre);
                centres.filter(is_inside).collect()
            }
            OriginKind::Point(point) => Some(*point).filter(is_inside).into_iter().collect(),
        }
    }
}

impl From<CellPosition> for AreaOrigin {
    fn from(cell: CellPosition) -> Self {
        Self::cell(cell)
    }
}

impl From<(u32, u32)> for AreaOrigin {
    fn from(cell: (u32, u32)) -> Self {
        Self::cell(cell)
    }
}

impl From<(u32, u32, u32)> for AreaOrigin {
    fn from(cell: (u32, u32, u32)) -> Self {
        Self::cell(cell)
    }
}

impl From<CellPoint> for AreaOrigin {
    fn from(point: CellPoint) -> Self {
        Self::point(point)
    }
}

impl From<Vec<CellPosition>> for AreaOrigin {
    fn from(cells: Vec<CellPosition>) -> Self {
        Self::body(cells)
    }
}

/// Which cells an [`Area`] keeps behind the obstacles of a map.
///
/// A cell that blocks can be in the area itself. It only stops the area from reaching the cells
/// behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Spread {
    /// All of them.
    #[default]
    ThroughObstacles,
    /// Those that have a [line of sight](crate::sight::has_line_of_sight) to the origin.
    ///
    /// If an axis loops, a cone or a line looks in its own direction, even if the way around the
    /// other side of the grid is shorter.
    ///
    /// The cell of an origin never blocks its own sight. But the cells around a corner or a side
    /// can block. If an actor looks from there, leave its own cells out of the [`Obstacles`].
    ///
    /// A line of sight also stops where it leaves the grid. The edge of a hex grid is not straight,
    /// so from a corner or a side on this edge, some cells can be out of sight even if nothing
    /// blocks.
    InSight,
    /// Those in sight, and those that can be reached from them by going from neighbour to neighbour
    /// within the area.
    ///
    /// A ring also spreads through its inside. In a combination, each area spreads on its own, so
    /// it can go through cells that the combination leaves out.
    AroundCorners,
}

/// Where a [cone](Area::cone) or a [line](Area::line) goes, and how far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Aim {
    towards: CellPoint,
    length: u32,
    metric: Metric,
}

impl Aim {
    /// Aims at `towards`, which only gives the direction. It can be closer or further away than
    /// `length`, which is a number of cells in a straight line.
    ///
    /// The length counts from the point where the cone or the line starts. If this is a corner or a
    /// side of a cell, a slanted line can leave out another cell whose centre is exactly `length`
    /// away from the centre of this cell. To count from the centre, start there. On a square grid,
    /// [`Area::half_open_line`] can then still cover an even number of rows.
    #[must_use]
    pub fn new(towards: impl Into<CellPoint>, length: u32) -> Self {
        Self {
            towards: towards.into(),
            length,
            metric: Metric::new(Diagonals::StraightLine),
        }
    }

    /// Counts the length in a metric, such as with diagonals that cost 1. Along a row or a column
    /// of a square grid, every metric gives the same length as a straight line. On a layer of a hex
    /// grid, all of them except [`Diagonals::StraightLine`] count steps.
    ///
    /// The direction sets how much each cell of the length costs, and a diagonal can count in part.
    /// With [`Diagonals::Alternating`], each diagonal costs 1.5, instead of 1 and 2 in turn.
    ///
    /// Only the length changes: the width and the angle of the sides are still measured in a
    /// straight line, and a flat end is still at a right angle to the direction. A round end has
    /// the same distance from the origin everywhere, in a straight line.
    ///
    /// If the metric ignores the height, a cone or a line that goes straight up or down has no end.
    /// Some metrics round the length: see [`MAX_EXACT_AXIS`].
    ///
    /// ```
    /// use ghx_grid::area::{Aim, Area};
    /// use ghx_grid::metric::{Diagonals, Metric};
    /// use ghx_grid::regular_grid::RegularGrid;
    ///
    /// let grid = RegularGrid::new_cartesian_2d(20, 20);
    /// let diagonal = Aim::new((9, 9), 6);
    /// let count = |aim| Area::line((0, 0), aim, 1).cells(&grid).count();
    /// assert_eq!(count(diagonal), 4);
    /// assert_eq!(count(diagonal.measured_in(Metric::new(Diagonals::One))), 6);
    /// assert_eq!(count(diagonal.measured_in(Metric::new(Diagonals::Two))), 3);
    /// ```
    #[must_use]
    pub fn measured_in(self, metric: Metric) -> Self {
        Self { metric, ..self }
    }
}

/// The width of a [cone](Area::cone) and the shape of its end.
///
/// By default, the width of a cone at each distance from its origin is equal to this distance, and
/// its end is flat.
///
/// ```
/// use ghx_grid::area::{Aim, Area, ConeRatio, ConeShape};
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(20, 20);
/// let aim = Aim::new((1, 10), 6);
/// let count = |shape| Area::cone((0, 10), aim, shape).cells(&grid).count();
/// assert_eq!(count(ConeShape::default()), 24);
/// assert_eq!(count(ConeShape::RIGHT_ANGLE), 48);
/// assert_eq!(count(ConeShape::QUARTER_CIRCLE), 32);
///
/// // The compiler checks the numbers of a constant.
/// const NARROW: ConeShape =
///     ConeShape::new(ConeRatio { width: 1, length: 2 }).expect("no number is 0");
/// assert_eq!(count(NARROW), 12);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "SavedConeShape"))]
pub struct ConeShape {
    /// The width at the distance `length`. The fraction `width / length` is in its lowest terms, so
    /// that equal shapes have equal numbers.
    width: NonZeroU8,
    length: NonZeroU8,
    end: ConeEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum ConeEnd {
    /// The end is at a right angle to the direction of the cone.
    Flat,
    /// The end has the same distance from the origin everywhere.
    Round,
}

/// A [`ConeShape`] before its numbers are checked.
#[cfg(feature = "serde")]
#[derive(Deserialize)]
// Some formats, such as RON, can write the name of a struct and check it when they read it.
#[serde(rename = "ConeShape")]
struct SavedConeShape {
    width: u8,
    length: u8,
    end: ConeEnd,
}

#[cfg(feature = "serde")]
impl TryFrom<SavedConeShape> for ConeShape {
    type Error = &'static str;

    fn try_from(saved: SavedConeShape) -> Result<Self, Self::Error> {
        let SavedConeShape { width, length, end } = saved;
        let shape = Self::new(ConeRatio { width, length });
        let shape = shape.ok_or("the width and the length of the shape of a cone cannot be 0")?;
        Ok(Self { end, ..shape })
    }
}

/// How fast a cone gets wider: it is `width` cells wide at a distance of `length` cells from its
/// origin, and grows in this way over its whole length.
///
/// | Width | Length | Angle between the sides |
/// | --- | --- | --- |
/// | 1 | 2 | 28° |
/// | 1 | 1 | 53° |
/// | 2 | 1 | 90° |
/// | 4 | 1 | 127° |
///
/// The angle is always less than 180°.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConeRatio {
    /// The width of the cone at the distance `length`.
    pub width: u8,
    /// The distance from the origin at which the cone has this width. It is not the length of the
    /// cone.
    pub length: u8,
}

impl ConeShape {
    /// A cone whose width at each distance from its origin is twice this distance, with a flat end.
    /// Its sides are at a right angle.
    pub const RIGHT_ANGLE: Self = Self {
        width: NonZeroU8::MIN.saturating_add(1),
        length: NonZeroU8::MIN,
        end: ConeEnd::Flat,
    };

    /// A cone with a right angle between its sides, and a round end.
    pub const QUARTER_CIRCLE: Self = Self::RIGHT_ANGLE.with_round_end();

    /// Creates a shape with a flat end. Equal ratios, such as 4 / 2 and 2 / 1, give equal shapes.
    ///
    /// Returns `None` if one of the numbers is 0. In a constant, `expect` checks this when the
    /// program is compiled.
    #[must_use]
    pub const fn new(ratio: ConeRatio) -> Option<Self> {
        let ConeRatio { width, length } = ratio;
        let divisor = greatest_common_divisor(width, length);
        let Some(width) = divide(width, divisor) else {
            return None;
        };
        let Some(length) = divide(length, divisor) else {
            return None;
        };
        Some(Self {
            width,
            length,
            end: ConeEnd::Flat,
        })
    }

    /// Makes the end round: in a straight line, no cell is further away from the origin than the
    /// middle of the end. This distance is the length of the cone, unless [`Aim::measured_in`]
    /// counts the length in another metric.
    ///
    /// With a flat end, the cells at the sides of the end are further away than those in the
    /// middle.
    #[must_use]
    pub const fn with_round_end(self) -> Self {
        Self {
            end: ConeEnd::Round,
            ..self
        }
    }

    /// Returns the squared cosine of the angle on each side.
    fn squared_cosine(self) -> SquaredCosine {
        // The tangent is half the width divided by the length.
        let square = |number: NonZeroU8| u32::from(number.get()).pow(2);
        let forward = 4 * square(self.length);
        SquaredCosine {
            numerator: forward,
            denominator: forward + square(self.width),
        }
    }

    /// Returns the largest distance from the origin in a cone, in a straight line and rounded up.
    fn max_distance(self, length: u32) -> u32 {
        match self.end {
            ConeEnd::Round => length,
            // The sides are longer than the middle.
            ConeEnd::Flat => {
                let SquaredCosine {
                    numerator,
                    denominator,
                } = self.squared_cosine();
                let squared_length = u128::from(length) * u128::from(length);
                let squared_side = squared_length * u128::from(denominator);
                metric::round_up_root(squared_side.div_ceil(u128::from(numerator)))
            }
        }
    }
}

impl Default for ConeShape {
    /// At each distance from the origin, as wide as this distance, with a flat end.
    fn default() -> Self {
        Self {
            width: NonZeroU8::MIN,
            length: NonZeroU8::MIN,
            end: ConeEnd::Flat,
        }
    }
}

/// The squared cosine of an angle, as a fraction.
#[derive(Clone, Copy)]
struct SquaredCosine {
    numerator: u32,
    denominator: u32,
}

/// Returns 0 if both numbers are 0.
const fn greatest_common_divisor(mut a: u8, mut b: u8) -> u8 {
    while let Some(rest) = a.checked_rem(b) {
        (a, b) = (b, rest);
    }
    a
}

/// Returns `None` if the divisor or the result is 0.
const fn divide(number: u8, divisor: u8) -> Option<NonZeroU8> {
    match number.checked_div(divisor) {
        Some(result) => NonZeroU8::new(result),
        None => None,
    }
}

/// A set of cells described by its geometry.
///
/// An area is only a description: it does not contain a list of cells, and does not depend on a
/// grid. Its methods take the grid, or a map with [`Obstacles`]. They only use whole numbers, so
/// every computer finds the same cells.
///
/// ```
/// use ghx_grid::area::{Area, Spread};
/// use ghx_grid::metric::{Diagonals, Metric};
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(9, 9);
/// let caster = (4, 4);
/// let aura = Area::ball(caster, 2, Metric::new(Diagonals::Alternating));
/// assert_eq!(aura.cells(&grid).count(), 21);
///
/// let others = aura.clone().except(Area::cuboid(caster, caster));
/// assert!(!others.contains(&grid, caster.into()));
///
/// // A pillar on the right of the caster stops the aura, unless it can go around it.
/// let mut is_pillar = grid.new_grid_data(false);
/// assert!(is_pillar.set((5, 4), true));
/// let behind = (6, 4).into();
/// assert!(aura.contains(&is_pillar, behind));
/// assert!(!aura.clone().with_spread(Spread::InSight).contains(&is_pillar, behind));
/// assert!(aura.with_spread(Spread::AroundCorners).contains(&is_pillar, behind));
/// ```
///
/// Angles, and the widths of cones and lines, are measured between the centres of the cells. A
/// layer is as high as a cell is wide.
///
/// If the origin is outside the grid, the area is empty. A cone or a line is also empty if the cell
/// at which it aims is outside the grid, and it can contain wrong cells if an axis has more than
/// [`MAX_EXACT_AXIS`] cells.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(
    feature = "reflect",
    derive(Reflect),
    reflect(Component, no_field_bounds)
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Area {
    kind: AreaKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(no_field_bounds))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum AreaKind {
    Cuboid {
        min: CellPosition,
        max: CellPosition,
    },
    FromOrigin {
        origin: AreaOrigin,
        shape: Shape,
        spread: Spread,
    },
    /// The cells that are in at least one area.
    Any(Vec<Area>),
    /// The cells that are in every area of a list, and in no area of another one.
    All {
        included: Vec<Area>,
        excluded: Vec<Area>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum Shape {
    Ring {
        min: u32,
        max: u32,
        metric: Metric,
    },
    Cone {
        aim: Aim,
        shape: ConeShape,
    },
    Line {
        aim: Aim,
        width: u32,
        edges: LineEdges,
    },
}

/// Whether a line has the cells that are exactly on its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum LineEdges {
    Closed,
    /// Only those on one side, which does not depend on the way in which the line goes.
    HalfOpen,
}

impl Area {
    /// Creates an area with the cells up to `radius` away from `origin`. It contains the origin.
    #[must_use]
    pub fn ball(origin: impl Into<AreaOrigin>, radius: u32, metric: Metric) -> Self {
        Self::ring(origin, 0, radius, metric)
    }

    /// Creates an area with the cells that are at least `min` and at most `max` away from `origin`.
    #[must_use]
    pub fn ring(origin: impl Into<AreaOrigin>, min: u32, max: u32, metric: Metric) -> Self {
        Self::from_origin(origin, Shape::Ring { min, max, metric })
    }

    /// Creates a cone from `origin`. `shape` says how wide it is, and whether its end is flat or
    /// round. With the default shape, its width at each distance from the origin is equal to this
    /// distance, and its end is flat.
    ///
    /// On a 3D grid, the cone is round around its direction.
    ///
    /// The cone of a body starts at the centre of its cell that is the closest to the point at
    /// which it aims. It does not contain this cell. If it aims at the point where it starts, it is
    /// empty.
    ///
    /// Cells that are neighbours on a diagonal are more than 1 cell apart in a straight line. So a
    /// cone of length 1 with the default shape, from the centre of a cell in the direction of a
    /// diagonal, is empty, unless [`Aim::measured_in`] counts a diagonal as 1.
    ///
    /// On a square grid, a cone from a corner along a row or a column leaves out the cells that
    /// touch this corner, if the angle between its sides is less than 90°. A short line adds those
    /// that are in front of the corner. On a hex grid, this line can also have cells that do not
    /// touch the corner, so the example only keeps those in a ball of radius 1:
    ///
    /// ```
    /// use ghx_grid::area::{Aim, Area, ConeShape};
    /// use ghx_grid::cartesian::direction::CartesianDirection;
    /// use ghx_grid::cell_point::CellPoint;
    /// use ghx_grid::metric::{Diagonals, Metric};
    /// use ghx_grid::regular_grid::RegularGrid;
    ///
    /// let grid = RegularGrid::new_cartesian_2d(9, 9);
    /// let (right, top) = (CartesianDirection::XForward, CartesianDirection::YForward);
    /// let corner = |cell: (u32, u32)| CellPoint::corner(&grid, cell, right, top);
    /// let start = corner((2, 4)).ok_or("no corner")?;
    /// let target = corner((8, 4)).ok_or("no corner")?;
    /// let cone = Area::cone(start, Aim::new(target, 3), ConeShape::default());
    /// assert_eq!(cone.cells(&grid).count(), 4);
    /// let touching = Area::ball(start, 1, Metric::new(Diagonals::Two));
    /// let beside = Area::line(start, Aim::new(target, 1), 2).and(touching);
    /// assert_eq!(cone.or(beside).cells(&grid).count(), 6);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// A cone from the side of a hex can also leave out the cells at its start. If the side is
    /// between two rows and the cone goes along them, add the short line without the ball, because
    /// one of these cells does not touch the middle of the side. If the side is between two cells
    /// of the same row, a cone along this row already has the cell at its start.
    ///
    /// If an axis loops, the cone goes the shortest way to the point at which it aims. If its
    /// length or its width is about as long as this axis or longer, it goes around it about once,
    /// and its last cells can depend on which cell is given for a corner or a side.
    #[must_use]
    pub fn cone(origin: impl Into<AreaOrigin>, aim: Aim, shape: ConeShape) -> Self {
        Self::from_origin(origin, Shape::Cone { aim, shape })
    }

    /// Creates a line from `origin` that is `width` cells wide. On a 3D grid, it is round around
    /// its direction.
    ///
    /// A cell whose centre is exactly on the edge of the line is in it. So on a square grid, a line
    /// along a row can cover one more row than its width. On a hex grid, the rows are closer to
    /// each other than the cells of a row, so a wide line can cover several more:
    ///
    /// - From the centre of a cell, a width of 1 covers 1 row, and a width of 2 covers 3.
    /// - From a corner or a side between two rows, a width of 1 or 2 covers 2 rows, and a width of
    ///   3 covers 4. The example of [`CellPoint`] shows such a line.
    /// - The corner of a hex is closer to one of the two rows, so a width of 1 only covers this
    ///   row.
    ///
    /// On a square grid, [`half_open_line`](Self::half_open_line) leaves out the additional row.
    ///
    /// Cells that are neighbours on a diagonal are more than 1 cell apart in a straight line. From
    /// the centre of a cell, a line of length 1 in the direction of a diagonal does not reach the
    /// next cell on this diagonal, and is empty if its width is less than 2. To count a diagonal as
    /// 1, use [`Aim::measured_in`].
    ///
    /// The line of a body starts at the centre of its cell that is the closest to the point at
    /// which it aims. It does not contain this cell. If it aims at the point where it starts, it is
    /// empty.
    ///
    /// If an axis loops, the line goes the shortest way to the point at which it aims. If it is
    /// about as long as this axis or longer, it goes around it about once, and its last cells can
    /// depend on which cell is given for a corner or a side.
    #[must_use]
    pub fn line(origin: impl Into<AreaOrigin>, aim: Aim, width: u32) -> Self {
        let edges = LineEdges::Closed;
        Self::from_origin(origin, Shape::Line { aim, width, edges })
    }

    /// Creates a line like [`line`](Self::line), but leaves out the cells whose centre is exactly
    /// on one of its two edges. So on a 2D square grid, a line along a row or a column has its
    /// exact width, from a centre, a corner or a side.
    ///
    /// It leaves out the edge on the side of the smaller rows, or of the smaller columns if the
    /// line follows a column. A line that goes the opposite way leaves out the same side.
    ///
    /// On a 3D grid, where a line is round, each cell on the edge is compared with the closest
    /// point in the middle of the line. It is left out if its row is smaller. If the rows are
    /// equal, the columns decide, and then the layers. So on a square grid, a line along a row or a
    /// column has its exact width on its own layer.
    ///
    /// On a layer of a hex grid, no row is exactly on the edge of a line along the rows. From the
    /// centre of a cell, a width of 2 still covers 3 rows. To cover 2, start from a side between
    /// them.
    ///
    /// ```
    /// use ghx_grid::area::{Aim, Area};
    /// use ghx_grid::regular_grid::RegularGrid;
    ///
    /// let grid = RegularGrid::new_cartesian_2d(8, 8);
    /// let aim = Aim::new((6, 3), 2);
    /// assert_eq!(Area::line((1, 3), aim, 2).cells(&grid).count(), 6);
    /// let line = Area::half_open_line((1, 3), aim, 2);
    /// assert!(line.cells(&grid).eq([(2, 3), (3, 3), (2, 4), (3, 4)].map(Into::into)));
    /// ```
    #[must_use]
    pub fn half_open_line(origin: impl Into<AreaOrigin>, aim: Aim, width: u32) -> Self {
        let edges = LineEdges::HalfOpen;
        Self::from_origin(origin, Shape::Line { aim, width, edges })
    }

    /// Creates a box from the cells at two of its opposite ends. It contains both cells.
    ///
    /// It does not go around an axis that loops: the cells outside the grid are left out.
    ///
    /// It has no origin, so obstacles do not change it.
    #[must_use]
    pub fn cuboid(a: impl Into<CellPosition>, b: impl Into<CellPosition>) -> Self {
        let (a, b) = (a.into(), b.into());
        let min = CellPosition::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        let max = CellPosition::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
        Self {
            kind: AreaKind::Cuboid { min, max },
        }
    }

    fn from_origin(origin: impl Into<AreaOrigin>, shape: Shape) -> Self {
        Self {
            kind: AreaKind::FromOrigin {
                origin: origin.into(),
                shape,
                spread: Spread::default(),
            },
        }
    }

    /// Sets which cells the area keeps behind obstacles. By default, it keeps all of them.
    ///
    /// In a combination, it changes each area that is already part of it.
    #[must_use]
    pub fn with_spread(self, spread: Spread) -> Self {
        let change_all = |areas: Vec<Self>| -> Vec<Self> {
            let areas = areas.into_iter();
            areas.map(|area| area.with_spread(spread)).collect()
        };
        let kind = match self.kind {
            AreaKind::Cuboid { min, max } => AreaKind::Cuboid { min, max },
            AreaKind::FromOrigin { origin, shape, .. } => AreaKind::FromOrigin {
                origin,
                shape,
                spread,
            },
            AreaKind::Any(areas) => AreaKind::Any(change_all(areas)),
            AreaKind::All { included, excluded } => AreaKind::All {
                included: change_all(included),
                excluded: change_all(excluded),
            },
        };
        Self { kind }
    }

    /// Only keeps the cells that are also in `other`.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        let (mut included, mut excluded) = self.into_lists();
        let (others_included, others_excluded) = other.into_lists();
        included.extend(others_included);
        excluded.extend(others_excluded);
        Self {
            kind: AreaKind::All { included, excluded },
        }
    }

    /// Adds the cells of `other`.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        let mut areas = match self.kind {
            AreaKind::Any(areas) => areas,
            kind => vec![Self { kind }],
        };
        match other.kind {
            AreaKind::Any(others) => areas.extend(others),
            kind => areas.push(Self { kind }),
        }
        Self {
            kind: AreaKind::Any(areas),
        }
    }

    /// Removes the cells of `other`.
    #[must_use]
    pub fn except(self, other: Self) -> Self {
        let (included, mut excluded) = self.into_lists();
        excluded.push(other);
        Self {
            kind: AreaKind::All { included, excluded },
        }
    }

    /// Returns the lists of an [`AreaKind::All`] with the same cells. An area that is already an
    /// [`AreaKind::All`] is not nested in another one, because some saved formats limit the depth.
    fn into_lists(self) -> (Vec<Self>, Vec<Self>) {
        match self.kind {
            AreaKind::All { included, excluded } => (included, excluded),
            kind => (vec![Self { kind }], Vec::new()),
        }
    }

    /// Returns whether a cell is in the area. A cell outside the grid is not.
    ///
    /// It does not list the cells of the area, except to find a way
    /// [around corners](Spread::AroundCorners).
    #[must_use]
    pub fn contains<O: Obstacles>(&self, map: &O, cell: CellPosition) -> bool {
        self.touches(map, [cell])
    }

    /// Returns whether at least one cell of a body is in the area.
    #[must_use]
    pub fn touches<O: Obstacles>(
        &self,
        map: &O,
        body: impl IntoIterator<Item = CellPosition>,
    ) -> bool {
        let area = AreaOnMap::new(self, map.grid());
        // Only search a way around corners if no cell of the body gives the answer without it.
        let mut undecided = Vec::new();
        for cell in body {
            match area.find(map, cell, Search::InSight) {
                Some(true) => return true,
                Some(false) => (),
                None => undecided.push(cell),
            }
        }
        let mut undecided = undecided.into_iter();
        undecided.any(|cell| area.find(map, cell, Search::AroundCorners) == Some(true))
    }

    /// Returns the cells of the area, in the order of their index.
    pub fn cells<'map, O: Obstacles>(
        &self,
        map: &'map O,
    ) -> impl Iterator<Item = CellPosition> + use<'map, O> {
        self.list_cells(map).into_iter()
    }

    /// Lists the cells in the order of their index.
    fn list_cells<O: Obstacles>(&self, map: &O) -> Vec<CellPosition> {
        let grid = map.grid();
        match &self.kind {
            AreaKind::Cuboid { min, max } => {
                let end = |max: u32, size: u32| max.saturating_add(1).min(size);
                let mut cells = Vec::new();
                for z in min.z..end(max.z, grid.size_z()) {
                    for y in min.y..end(max.y, grid.size_y()) {
                        let xs = min.x..end(max.x, grid.size_x());
                        cells.extend(xs.map(|x| CellPosition::new(x, y, z)));
                    }
                }
                cells
            }
            AreaKind::FromOrigin {
                origin,
                shape,
                spread,
            } => shape_cells(map, origin, *shape, *spread),
            AreaKind::Any(areas) => {
                let mut cells: Vec<CellPosition> = Vec::new();
                for area in areas {
                    cells.extend(area.list_cells(map));
                }
                sort_cells(&mut cells);
                cells
            }
            AreaKind::All { included, excluded } => {
                let mut included = included.iter();
                let mut cells: Vec<CellPosition> = if let Some(area) = included.next() {
                    area.list_cells(map)
                } else {
                    grid.positions().collect()
                };
                for area in included {
                    let other = CellSet::new(&area.list_cells(map));
                    cells.retain(|&cell| other.contains(cell));
                }
                for area in excluded {
                    let other = CellSet::new(&area.list_cells(map));
                    cells.retain(|&cell| !other.contains(cell));
                }
                cells
            }
        }
    }
}

/// Sorts cells in the order of their index, and removes those that are there twice.
fn sort_cells(cells: &mut Vec<CellPosition>) {
    cells.sort_unstable_by_key(|cell| (cell.z, cell.y, cell.x));
    cells.dedup();
}

fn is_in_box(cell: CellPosition, min: CellPosition, max: CellPosition) -> bool {
    let is_between = |value, min, max| min <= value && value <= max;
    is_between(cell.x, min.x, max.x)
        && is_between(cell.y, min.y, max.y)
        && is_between(cell.z, min.z, max.z)
}

/// How far to search for the answer to whether a cell is in an area.
#[derive(Clone, Copy)]
enum Search {
    /// Does not search around corners, which is much slower.
    InSight,
    AroundCorners,
}

/// An area on the grid of a map. It keeps what it calculates for the next cells.
enum AreaOnMap<'area, C: CoordinateSystem> {
    Cuboid {
        min: CellPosition,
        max: CellPosition,
    },
    Shape {
        grid: &'area RegularGrid<C>,
        origin: &'area AreaOrigin,
        shape: &'area Shape,
        spread: Spread,
        geometry: OnceCell<Geometry<'area, C>>,
        /// The cells that the shape reaches around corners.
        reached: OnceCell<CellSet>,
    },
    Any(Vec<Self>),
    All {
        included: Vec<Self>,
        excluded: Vec<Self>,
    },
}

impl<'area, C: CoordinateSystem> AreaOnMap<'area, C> {
    fn new(area: &'area Area, grid: &'area RegularGrid<C>) -> Self {
        let all_on_map = |areas: &'area [Area]| -> Vec<Self> {
            areas.iter().map(|area| Self::new(area, grid)).collect()
        };
        match &area.kind {
            AreaKind::Cuboid { min, max } => Self::Cuboid {
                min: *min,
                max: *max,
            },
            AreaKind::FromOrigin {
                origin,
                shape,
                spread,
            } => Self::Shape {
                grid,
                origin,
                shape,
                spread: *spread,
                geometry: OnceCell::new(),
                reached: OnceCell::new(),
            },
            AreaKind::Any(areas) => Self::Any(all_on_map(areas)),
            AreaKind::All { included, excluded } => Self::All {
                included: all_on_map(included),
                excluded: all_on_map(excluded),
            },
        }
    }

    /// Returns whether a cell is in the area, or `None` if this search is not enough to know.
    fn find<O: Obstacles<System = C>>(
        &self,
        map: &O,
        cell: CellPosition,
        search: Search,
    ) -> Option<bool> {
        if !map.grid().contains(cell) {
            return Some(false);
        }
        let find = |area: &Self| area.find(map, cell, search);
        match self {
            Self::Cuboid { min, max } => Some(is_in_box(cell, *min, *max)),
            Self::Shape {
                grid,
                origin,
                shape,
                spread,
                geometry,
                reached,
            } => {
                let geometry = geometry.get_or_init(|| Geometry::new(grid, origin, **shape));
                if !geometry.contains(cell) {
                    return Some(false);
                }
                match (spread, search) {
                    (Spread::ThroughObstacles, _) => Some(true),
                    (Spread::InSight, _) => Some(geometry.sees(map, cell)),
                    (Spread::AroundCorners, Search::InSight) => {
                        geometry.sees(map, cell).then_some(true)
                    }
                    (Spread::AroundCorners, Search::AroundCorners) => {
                        // Another part of a combination can be the one that needs this search.
                        let is_in = geometry.sees(map, cell) || {
                            let reached = reached.get_or_init(|| geometry.around_corners(map));
                            reached.contains(cell)
                        };
                        Some(is_in)
                    }
                }
            }
            Self::Any(areas) => decide(areas.iter().map(find), true),
            Self::All { included, excluded } => {
                let is_not_in = |area: &Self| find(area).map(|is_in| !is_in);
                let is_not_excluded = excluded.iter().map(is_not_in);
                decide(included.iter().map(find).chain(is_not_excluded), false)
            }
        }
    }
}

/// Returns `deciding` if one of the answers is `deciding`, and the opposite if none of them is.
/// Returns `None` if this depends on a missing answer.
fn decide(answers: impl Iterator<Item = Option<bool>>, deciding: bool) -> Option<bool> {
    let mut is_missing = false;
    for answer in answers {
        match answer {
            Some(answer) if answer == deciding => return Some(deciding),
            Some(_) => (),
            None => is_missing = true,
        }
    }
    (!is_missing).then_some(!deciding)
}

fn shape_cells<O: Obstacles>(
    map: &O,
    origin: &AreaOrigin,
    shape: Shape,
    spread: Spread,
) -> Vec<CellPosition> {
    let geometry = Geometry::new(map.grid(), origin, shape);
    let mut cells = geometry.cells();
    match spread {
        Spread::ThroughObstacles => (),
        Spread::InSight => cells = geometry.keep_in_sight(map, cells),
        Spread::AroundCorners => {
            let reached = geometry.around_corners(map);
            cells.retain(|&cell| reached.contains(cell));
        }
    }
    cells
}

/// An area from an origin, on a grid.
struct Geometry<'grid, C: CoordinateSystem> {
    grid: &'grid RegularGrid<C>,
    reach: Reach,
}

/// The cells that a [`Geometry`] can contain.
enum Reach {
    Ring {
        viewpoints: Vec<CellPoint>,
        min: u32,
        max: u32,
        metric: Metric,
    },
    /// A cone or a line, or `None` if it has no cells, for example because its origin or the cell
    /// at which it aims is outside the grid.
    Beam(Option<Beam>),
}

/// A cone or a line from one point.
#[derive(Clone, Copy)]
struct Beam {
    start: CellPoint,
    /// The way from the start to the point at which it aims.
    direction: ExactOffset,
    limits: BeamLimits,
    /// A distance from the start, in a straight line, that no cell of the beam exceeds.
    max_distance: u32,
}

/// What [`Beam::covers`] compares for each cell. The distances are multiplied by the length of the
/// direction, which makes them whole numbers.
#[derive(Clone, Copy)]
struct BeamLimits {
    squared_direction: i128,
    /// The largest distance along the direction.
    max_forward: i128,
    sides: SideLimits,
}

#[derive(Clone, Copy)]
enum SideLimits {
    Cone {
        /// For the angle on each side.
        squared_cosine: SquaredCosine,
        /// The largest squared distance from the start, which is not multiplied.
        max_squared_distance: i128,
    },
    Line {
        /// The largest value of 4 times the squared distance to the middle of the line.
        max_sideways: i128,
        edges: LineEdges,
    },
}

impl BeamLimits {
    fn new(
        tiling: Tiling,
        direction: ExactOffset,
        straight_line: StraightLine,
        width: BeamWidth,
    ) -> Self {
        let squared_direction = tiling.dot(direction, direction);
        let sides = match width {
            BeamWidth::Growing(shape) => SideLimits::Cone {
                squared_cosine: shape.squared_cosine(),
                max_squared_distance: match shape.end {
                    ConeEnd::Flat => i128::MAX,
                    ConeEnd::Round => straight_line.max_squared_length,
                },
            },
            BeamWidth::Cells { width, edges } => {
                let width = i128::from(width);
                let squared_width = tiling.squared_cell().saturating_mul(width * width);
                SideLimits::Line {
                    max_sideways: squared_width.saturating_mul(squared_direction),
                    edges,
                }
            }
        };
        Self {
            squared_direction,
            max_forward: straight_line.max_forward,
            sides,
        }
    }
}

#[derive(Clone, Copy)]
enum BeamWidth {
    /// The width of a cone, which grows with the distance.
    Growing(ConeShape),
    /// The width of a line, in cells.
    Cells { width: u32, edges: LineEdges },
}

impl Beam {
    /// Creates a beam from the viewpoint that is the closest to the point at which it aims.
    fn new<C: CoordinateSystem>(
        grid: &RegularGrid<C>,
        viewpoints: &[CellPoint],
        aim: Aim,
        width: BeamWidth,
    ) -> Option<Self> {
        let Aim {
            towards,
            length,
            metric,
        } = aim;
        let tiling = grid.coord_system().tiling();
        let mut beams = Vec::new();
        for &start in viewpoints {
            start.for_each_way(grid, towards.cell, |to_cell| {
                let direction = to_cell + towards.offset;
                let straight_line = metric.straight_line(tiling, direction, length);
                let cells = straight_line.cells;
                let max_distance = match width {
                    BeamWidth::Growing(shape) => shape.max_distance(cells),
                    BeamWidth::Cells { width, .. } => {
                        cells.saturating_add(width / 2).saturating_add(1)
                    }
                };
                beams.push(Self {
                    start,
                    direction,
                    limits: BeamLimits::new(tiling, direction, straight_line, width),
                    max_distance,
                });
            });
        }
        let beams = beams.into_iter();
        let closest = beams.min_by_key(|beam| {
            let CellPosition { x, y, z } = beam.start.cell;
            // Two cells of a body can be as close as each other. The result does not depend on
            // their order in the body.
            (tiling.dot(beam.direction, beam.direction), z, y, x)
        });
        // Without a direction or a length, no cell is in front of the start.
        closest.filter(|beam| length > 0 && beam.direction != ExactOffset::default())
    }

    /// Returns whether the beam covers the point at the end of this way from its start.
    fn covers(&self, tiling: Tiling, way: ExactOffset) -> bool {
        let forward = tiling.dot(way, self.direction);
        if forward <= 0 || forward > self.limits.max_forward {
            return false;
        }
        let squared_forward = forward.saturating_mul(forward);
        let squared_way = tiling.dot(way, way);
        let squared_distance = squared_way.saturating_mul(self.limits.squared_direction);
        match self.limits.sides {
            SideLimits::Cone {
                squared_cosine:
                    SquaredCosine {
                        numerator,
                        denominator,
                    },
                max_squared_distance,
            } => {
                squared_way <= max_squared_distance
                    && squared_distance.saturating_mul(numerator.into())
                        <= squared_forward.saturating_mul(denominator.into())
            }
            SideLimits::Line {
                max_sideways,
                edges,
            } => {
                let squared_sideways = squared_distance.saturating_sub(squared_forward);
                let sideways = squared_sideways.saturating_mul(4);
                if sideways == max_sideways && edges == LineEdges::HalfOpen {
                    self.is_on_kept_side(way, forward)
                } else {
                    sideways <= max_sideways
                }
            }
        }
    }

    /// Returns whether a half-open line keeps its edge on the side of this cell, which is the side
    /// of the larger rows. If the cell has the same row as the middle of the line, the columns
    /// decide, and then the layers. The layers come last, so that a line along a row and the same
    /// line along a column have the same shape.
    fn is_on_kept_side(&self, way: ExactOffset, forward: i128) -> bool {
        let sideways = |way: i64, direction: i64| {
            i128::from(way) * self.limits.squared_direction - i128::from(direction) * forward
        };
        let rows = sideways(way.y, self.direction.y);
        let columns = sideways(way.x, self.direction.x);
        let layers = sideways(way.up, self.direction.up);
        (rows, columns, layers) >= (0, 0, 0)
    }
}

impl<'grid, C: CoordinateSystem> Geometry<'grid, C> {
    fn new(grid: &'grid RegularGrid<C>, origin: &AreaOrigin, shape: Shape) -> Self {
        let viewpoints = origin.viewpoints(grid);
        let reach = match shape {
            Shape::Ring { min, max, metric } => Reach::Ring {
                viewpoints,
                min,
                max,
                metric,
            },
            Shape::Cone { aim, shape } => {
                let width = BeamWidth::Growing(shape);
                Reach::Beam(Beam::new(grid, &viewpoints, aim, width))
            }
            Shape::Line { aim, width, edges } => {
                let width = BeamWidth::Cells { width, edges };
                Reach::Beam(Beam::new(grid, &viewpoints, aim, width))
            }
        };
        Self { grid, reach }
    }

    fn contains(&self, cell: CellPosition) -> bool {
        self.contains_beyond(cell, self.min_distance())
    }

    fn min_distance(&self) -> u32 {
        match self.reach {
            Reach::Ring { min, .. } => min,
            Reach::Beam(_) => 0,
        }
    }

    /// Returns whether a cell would be in the area if a ring started at `min_distance`.
    fn contains_beyond(&self, cell: CellPosition, min_distance: u32) -> bool {
        match &self.reach {
            Reach::Ring {
                viewpoints,
                max,
                metric,
                ..
            } => {
                let tiling = self.grid.coord_system().tiling();
                let mut distance = None;
                for viewpoint in viewpoints {
                    viewpoint.for_each_way(self.grid, cell, |way| {
                        let other = metric.measure(tiling, way);
                        distance =
                            Some(distance.map_or(other, |distance: u32| distance.min(other)));
                    });
                }
                distance.is_some_and(|distance| min_distance <= distance && distance <= *max)
            }
            Reach::Beam(beam) => {
                let mut is_covered = false;
                if let Some(beam) = beam {
                    self.for_each_covered_way(beam, cell, |_| is_covered = true);
                }
                is_covered
            }
        }
    }

    /// Calls `visit` with each way to a cell that a cone or a line covers. If an axis loops, these
    /// are not always the shortest ones.
    #[inline]
    fn for_each_covered_way(
        &self,
        beam: &Beam,
        cell: CellPosition,
        mut visit: impl FnMut(ExactOffset),
    ) {
        let tiling = self.grid.coord_system().tiling();
        // All the way around a looping axis, the beam would come back to its start.
        if beam.start.is_centre() && beam.start.cell == cell {
            return;
        }
        beam.start.for_each_way(self.grid, cell, |way| {
            if beam.covers(tiling, way) {
                visit(way);
            }
        });
    }

    /// Calls `visit` with each way along which something on `viewpoint` can see a cell of the area.
    fn for_each_way_to_see(
        &self,
        viewpoint: CellPoint,
        cell: CellPosition,
        visit: impl FnMut(ExactOffset),
    ) {
        match &self.reach {
            Reach::Ring { .. } => viewpoint.for_each_shortest_way(self.grid, cell, visit),
            Reach::Beam(Some(beam)) => self.for_each_covered_way(beam, cell, visit),
            Reach::Beam(None) => (),
        }
    }

    fn sees<O: Obstacles<System = C>>(&self, map: &O, cell: CellPosition) -> bool {
        let mut viewpoints = self.viewpoints().iter();
        viewpoints.any(|&viewpoint| {
            let mut lines = LinesOfSight::new(map, viewpoint);
            self.is_on_line(&mut lines, cell)
        })
    }

    /// Returns whether one of these lines of sight reaches a cell of the area.
    fn is_on_line<O: Obstacles<System = C>>(
        &self,
        lines: &mut LinesOfSight<'_, O>,
        cell: CellPosition,
    ) -> bool {
        let mut is_in_sight = false;
        self.for_each_way_to_see(lines.from(), cell, |way| {
            is_in_sight = is_in_sight || lines.sees_along(way);
        });
        is_in_sight
    }

    fn viewpoints(&self) -> &[CellPoint] {
        match &self.reach {
            Reach::Ring { viewpoints, .. } => viewpoints,
            Reach::Beam(Some(beam)) => slice::from_ref(&beam.start),
            Reach::Beam(None) => &[],
        }
    }

    /// Returns the lines of sight from each viewpoint.
    fn lines_of_sight<'map, O: Obstacles<System = C>>(
        &self,
        map: &'map O,
    ) -> Vec<LinesOfSight<'map, O>> {
        let viewpoints = self.viewpoints().iter();
        viewpoints
            .map(|&viewpoint| LinesOfSight::new(map, viewpoint))
            .collect()
    }

    /// Returns the cells in sight among some cells of the area.
    fn keep_in_sight<O: Obstacles<System = C>>(
        &self,
        map: &O,
        cells: Vec<CellPosition>,
    ) -> Vec<CellPosition> {
        let cells = cells.into_iter().map(|cell| (cell, false));
        let mut cells: Vec<(CellPosition, bool)> = cells.collect();
        for &viewpoint in self.viewpoints() {
            let mut ways = Vec::with_capacity(cells.len());
            for (index, (cell, is_in_sight)) in cells.iter().enumerate() {
                if !is_in_sight {
                    self.for_each_way_to_see(viewpoint, *cell, |way| ways.push((index, way)));
                }
            }
            let only_ways = ways.iter().map(|&(_, way)| way);
            let mut field_of_view = FieldOfView::new(map, viewpoint, only_ways);
            for (index, way) in ways {
                if let Some((_, is_in_sight)) = cells.get_mut(index) {
                    *is_in_sight = *is_in_sight || field_of_view.sees_along(way);
                }
            }
        }
        let in_sight = cells.into_iter().filter(|(_, is_in_sight)| *is_in_sight);
        in_sight.map(|(cell, _)| cell).collect()
    }

    /// Returns whether a cell of the area is in sight. `lines` are the
    /// [`lines_of_sight`](Self::lines_of_sight) of this area.
    fn is_in_sight<O: Obstacles<System = C>>(
        &self,
        lines: &mut [LinesOfSight<'_, O>],
        cell: CellPosition,
    ) -> bool {
        let mut lines = lines.iter_mut();
        lines.any(|lines| self.is_on_line(lines, cell))
    }

    fn cells(&self) -> Vec<CellPosition> {
        self.cells_beyond(self.min_distance())
    }

    /// Lists the cells in the order of their index, as if a ring started at `min_distance`.
    fn cells_beyond(&self, min_distance: u32) -> Vec<CellPosition> {
        let (length, is_full_height) = match &self.reach {
            Reach::Ring { max, metric, .. } => (*max, metric.vertical.is_none()),
            Reach::Beam(Some(beam)) => (beam.max_distance, false),
            Reach::Beam(None) => return Vec::new(),
        };
        let half_size = match self.grid.coord_system().tiling() {
            // A corner is half a column and half a row away from the centre of its cell. The cells
            // of a cone are a whole number of columns and rows away from this centre, and its
            // largest distance is also a whole number, so this is also enough from a corner or the
            // middle of a side.
            Tiling::Square => length,
            // The rows are closer to each other than the columns. A short cone from a corner needs
            // the last row.
            Tiling::Hex => length.saturating_add(length / 4 + 1),
        };
        let mut cells = Vec::new();
        let is_in = |cell| self.contains_beyond(cell, min_distance);
        if let [viewpoint] = self.viewpoints() {
            let centre = viewpoint.cell;
            self.grid
                .add_cells_around(centre, half_size, is_full_height, &mut cells, is_in);
            return cells;
        }
        // The boxes of a body overlap. Removing the copies from time to time limits the memory, and
        // doing it after each box would take long.
        let mut unique_count = 0;
        for viewpoint in self.viewpoints() {
            let centre = viewpoint.cell;
            self.grid
                .add_cells_around(centre, half_size, is_full_height, &mut cells, |_| true);
            if cells.len() / 4 > unique_count {
                sort_cells(&mut cells);
                unique_count = cells.len();
            }
        }
        // It takes longer to measure a cell than to sort it, so this measures each cell only once.
        sort_cells(&mut cells);
        cells.retain(|&cell| is_in(cell));
        cells
    }

    /// Returns the cells in sight, and those that can be reached from them without leaving the
    /// area. It includes the inside of a ring.
    fn around_corners<O: Obstacles<System = C>>(&self, map: &O) -> CellSet {
        let cells = self.cells_beyond(0);
        let mut not_reached = CellSet::new(&cells);
        let mut reached = CellSet::empty_around(&cells);
        let mut lines = self.lines_of_sight(map);
        let mut to_leave = Vec::new();
        // Spreading is faster than looking, so this only looks at the cells that nothing reached
        // yet. The first ones are those where it can spread the furthest.
        let starts = self.viewpoints().iter().map(|viewpoint| viewpoint.cell);
        for cell in starts.chain(cells) {
            if !not_reached.contains(cell) || !self.is_in_sight(&mut lines, cell) {
                continue;
            }
            not_reached.remove(cell);
            reached.insert(cell);
            to_leave.push(cell);
            while let Some(cell) = to_leave.pop() {
                if map.blocks_cell(cell) {
                    continue;
                }
                for &direction in self.grid.coord_system().directions() {
                    let Some(next) = self.grid.step(cell, direction) else {
                        continue;
                    };
                    if not_reached.contains(next) && !map.blocks_edge(cell, direction) {
                        not_reached.remove(next);
                        reached.insert(next);
                        to_leave.push(next);
                    }
                }
            }
        }
        reached
    }
}
