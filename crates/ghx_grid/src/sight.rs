//! Straight lines between cells, and what blocks them.
//!
//! A line goes from the centre of a cell to the centre of another one. If an axis loops, it goes
//! the shortest way.
//!
//! A line that is too long has no cells, and nothing is seen at its end. The limit depends on the
//! kind of grid and on the direction. It is at least about 2^27 cells.

use crate::cell_geometry::ExactOffset;
use crate::cell_point::CellPoint;
use crate::coordinate_system::CoordinateSystem;
use crate::line_walk::{CellOnWay, LineWalk, Step};
use crate::obstacles::Obstacles;
use crate::position::CellPosition;
use crate::regular_grid::RegularGrid;

/// Returns the cells on the line from one cell to another, in order. Both cells are included.
///
/// A cell that the line only touches at one point is left out. On a hex grid, a line can run
/// exactly between two cells, and both are then included.
///
/// If an axis loops and two ways are equally short, the line goes one of these ways. If one of the
/// two cells is outside the grid, or if they are too far from each other, there are no cells.
///
/// This follows the whole line at once, even if you only read its first cells.
///
/// ```
/// use ghx_grid::regular_grid::RegularGrid;
/// use ghx_grid::sight;
///
/// let grid = RegularGrid::new_cartesian_2d(5, 5);
/// let line = sight::line(&grid, (0, 0).into(), (3, 1).into());
/// assert!(line.eq([(0, 0), (1, 0), (2, 1), (3, 1)].map(Into::into)));
/// ```
pub fn line<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
    from: CellPosition,
    to: CellPosition,
) -> impl Iterator<Item = CellPosition> + '_ {
    let from = CellPoint::centre(from);
    let mut cells = Vec::new();
    let mut shortest = None;
    from.for_each_shortest_way(grid, to, |way| shortest = shortest.or(Some(way)));
    if let Some(way) = shortest {
        let step = |cell: CellOnWay, step: &Step<C::Direction>| {
            Some(CellOnWay {
                pos: grid.step(cell.pos, step.direction)?,
                centre: cell.centre + step.offset,
            })
        };
        LineWalk::new(grid, from).follow(way, step, |cell| cells.push(cell.pos));
    }
    cells.into_iter()
}

/// Returns whether nothing blocks the line from one cell to another.
///
/// The two cells themselves never block it, so an actor sees the pillar that stops its view. If the
/// line goes exactly through a corner, or exactly between two cells, one free way around is enough.
/// On a layer, it is only blocked if both sides are.
///
/// If an axis loops and two ways are equally short, one free way is enough. If one of the two cells
/// is outside the grid, or if they are too far from each other, the result is `false`.
///
/// The result is the same in the other direction, unless an edge of `map` only blocks one way.
///
/// ```
/// use ghx_grid::regular_grid::RegularGrid;
/// use ghx_grid::sight;
///
/// let mut is_pillar = RegularGrid::new_cartesian_2d(5, 3).new_grid_data(false);
/// assert!(is_pillar.set((2, 1), true));
/// assert!(!sight::has_line_of_sight(&is_pillar, (0, 1).into(), (4, 1).into()));
/// assert!(sight::has_line_of_sight(&is_pillar, (0, 0).into(), (4, 0).into()));
/// ```
#[must_use]
pub fn has_line_of_sight<O: Obstacles>(map: &O, from: CellPosition, to: CellPosition) -> bool {
    let from = CellPoint::centre(from);
    let mut lines = LinesOfSight::new(map, from);
    let mut is_in_sight = false;
    from.for_each_shortest_way(map.grid(), to, |way| {
        is_in_sight = is_in_sight || lines.sees_along(way);
    });
    is_in_sight
}

/// The lines of sight from a point.
pub(crate) struct LinesOfSight<'map, O: Obstacles> {
    map: &'map O,
    from: CellPoint,
    walk: LineWalk<<O::System as CoordinateSystem>::Direction, CellOnWay>,
}

impl<'map, O: Obstacles> LinesOfSight<'map, O> {
    pub(crate) fn new(map: &'map O, from: CellPoint) -> Self {
        Self {
            map,
            from,
            walk: LineWalk::new(map.grid(), from),
        }
    }

    /// Returns the point from which the lines start.
    pub(crate) fn from(&self) -> CellPoint {
        self.from
    }

    /// Returns whether nothing blocks the line to the centre of a cell. `way` leads from the point
    /// to this centre. If an axis loops, the line can go the longer way.
    pub(crate) fn sees_along(&mut self, way: ExactOffset) -> bool {
        let Self { map, from, walk } = self;
        let step = |CellOnWay { pos, centre }, step: &Step<_>| {
            // A line that starts in a cell can leave it, but the cells around a corner or a side
            // can block.
            let is_start = from.is_centre() && centre == ExactOffset::default();
            let is_blocked =
                !is_start && map.blocks_cell(pos) || map.blocks_edge(pos, step.direction);
            if is_blocked {
                return None;
            }
            Some(CellOnWay {
                pos: map.grid().step(pos, step.direction)?,
                centre: centre + step.offset,
            })
        };
        walk.follow(way, step, |_| ())
    }
}
