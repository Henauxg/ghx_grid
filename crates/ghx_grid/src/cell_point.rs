//! The points from which lines and areas start, and at which they aim.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize};

use crate::cell_geometry::ExactOffset;
use crate::coordinate_system::CoordinateSystem;
use crate::position::CellPosition;
use crate::regular_grid::RegularGrid;

/// A point of a cell: its centre, one of its corners, or the middle of one of its sides.
///
/// A [`CellPosition`] or its coordinates convert into the centre of this cell.
///
/// Several cells share a corner or a side. If you create the same point from two of these cells,
/// the two values are not equal. On a grid that does not loop, areas that start there still have
/// the same cells.
///
/// A corner or a side does not belong to one cell more than to another. So a cone or a line that
/// starts there can contain the cell that you gave. If it is the cell of an actor, remove it with
/// [`Area::except`](crate::area::Area::except).
///
/// Only use a corner or a side on grids whose cells have the same shape.
///
/// ```
/// use ghx_grid::area::{Aim, Area};
/// use ghx_grid::cartesian::direction::CartesianDirection;
/// use ghx_grid::cell_point::CellPoint;
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(8, 8);
/// let top = CartesianDirection::YForward;
/// let start = CellPoint::side(&grid, (1, 3), top).ok_or("no side")?;
/// let target = CellPoint::side(&grid, (6, 3), top).ok_or("no side")?;
/// // This line runs between two rows, so it covers both.
/// let line = Area::line(start, Aim::new(target, 2), 2);
/// assert!(line.cells(&grid).eq([(2, 3), (3, 3), (2, 4), (3, 4)].map(Into::into)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CellPoint {
    pub(crate) cell: CellPosition,
    /// The point, from the centre of the cell.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "read_offset"))]
    pub(crate) offset: ExactOffset,
}

/// Reads the offset of a [`CellPoint`]. Fails if it leads to another point.
#[cfg(feature = "serde")]
fn read_offset<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ExactOffset, D::Error> {
    use serde::de::Error;

    let offset = ExactOffset::deserialize(deserializer)?;
    if offset.is_point_of_cell() {
        Ok(offset)
    } else {
        let ExactOffset { x, y, up } = offset;
        Err(D::Error::custom(format_args!(
            "the offset ({x}, {y}, {up}) does not lead to the centre, a corner or a side of a cell"
        )))
    }
}

impl CellPoint {
    /// The centre of a cell.
    #[must_use]
    pub fn centre(cell: impl Into<CellPosition>) -> Self {
        Self {
            cell: cell.into(),
            offset: ExactOffset::default(),
        }
    }

    /// The corner of `cell` between two of its sides, at half the height of its layer.
    ///
    /// Returns `None` if these sides do not touch each other, if one of them is the top or the
    /// bottom of a cell of a 3D grid, if one of them is `ZForward` or `ZBackward` on a 2D square
    /// grid, or if the cell is outside the grid.
    ///
    /// ```
    /// use ghx_grid::area::Area;
    /// use ghx_grid::cartesian::direction::CartesianDirection;
    /// use ghx_grid::cell_point::CellPoint;
    /// use ghx_grid::metric::{Diagonals, Metric};
    /// use ghx_grid::regular_grid::RegularGrid;
    ///
    /// let grid = RegularGrid::new_cartesian_2d(8, 8);
    /// let (right, top) = (CartesianDirection::XForward, CartesianDirection::YForward);
    /// let middle = CellPoint::corner(&grid, (3, 3), right, top).ok_or("no corner")?;
    /// let explosion = Area::ball(middle, 1, Metric::new(Diagonals::One));
    /// let cells = [(3, 3), (4, 3), (3, 4), (4, 4)].map(Into::into);
    /// assert!(explosion.cells(&grid).eq(cells));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn corner<C: CoordinateSystem>(
        grid: &RegularGrid<C>,
        cell: impl Into<CellPosition>,
        side_a: C::Direction,
        side_b: C::Direction,
    ) -> Option<Self> {
        let cell = cell.into();
        let system = grid.coord_system();
        let step = |side| system.exact_offset(cell, system.delta(cell, side, 1));
        let offset = system.tiling().corner_between(step(side_a), step(side_b))?;
        grid.contains(cell).then_some(Self { cell, offset })
    }

    /// The middle of a side of `cell`, at half the height of its layer.
    ///
    /// Returns `None` if the side is the top or the bottom of a cell of a 3D grid, if it is
    /// `ZForward` or `ZBackward` on a 2D square grid, or if the cell is outside the grid.
    #[must_use]
    pub fn side<C: CoordinateSystem>(
        grid: &RegularGrid<C>,
        cell: impl Into<CellPosition>,
        side: C::Direction,
    ) -> Option<Self> {
        let cell = cell.into();
        let system = grid.coord_system();
        let step = system.exact_offset(cell, system.delta(cell, side, 1));
        let offset = ExactOffset::new(step.x / 2, step.y / 2, 0);
        (step.up == 0 && grid.contains(cell)).then_some(Self { cell, offset })
    }

    pub(crate) fn is_centre(self) -> bool {
        self.offset == ExactOffset::default()
    }

    /// Calls `visit` with each way to the centre of a cell. There are several if an axis loops, and
    /// none if one of the two cells is outside the grid.
    ///
    /// This does not return an iterator, because areas would then take about 4 times longer.
    #[inline]
    pub(crate) fn for_each_way<C: CoordinateSystem>(
        self,
        grid: &RegularGrid<C>,
        to: CellPosition,
        mut visit: impl FnMut(ExactOffset),
    ) {
        if !grid.contains(self.cell) || !grid.contains(to) {
            return;
        }
        let mut visit_delta = |delta| {
            let offset = grid.coord_system().exact_offset(self.cell, delta);
            visit(offset - self.offset);
        };
        // This is much faster than the search, and most grids do not loop.
        if let Some(delta) = grid.only_delta(self.cell, to) {
            visit_delta(delta);
        } else {
            // On a looping grid, a `for` loop makes areas about 2 times slower.
            grid.deltas(self.cell, to).for_each(visit_delta);
        }
    }

    /// Calls `visit` with each of the shortest ways to the centre of a cell. If an axis loops,
    /// there can be several.
    #[inline]
    pub(crate) fn for_each_shortest_way<C: CoordinateSystem>(
        self,
        grid: &RegularGrid<C>,
        to: CellPosition,
        mut visit: impl FnMut(ExactOffset),
    ) {
        let tiling = grid.coord_system().tiling();
        let mut shortest = i128::MAX;
        self.for_each_way(grid, to, |way| {
            shortest = shortest.min(tiling.dot(way, way));
        });
        self.for_each_way(grid, to, |way| {
            if tiling.dot(way, way) == shortest {
                visit(way);
            }
        });
    }
}

impl From<CellPosition> for CellPoint {
    fn from(cell: CellPosition) -> Self {
        Self::centre(cell)
    }
}

impl From<(u32, u32)> for CellPoint {
    fn from(cell: (u32, u32)) -> Self {
        Self::centre(cell)
    }
}

impl From<(u32, u32, u32)> for CellPoint {
    fn from(cell: (u32, u32, u32)) -> Self {
        Self::centre(cell)
    }
}
