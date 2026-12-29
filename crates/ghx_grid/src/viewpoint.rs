//! The points from which lines and areas start.

use crate::cell_geometry::ExactOffset;
use crate::coordinate_system::CoordinateSystem;
use crate::position::GridPosition;
use crate::regular_grid::RegularGrid;

/// A point from which a line starts: the centre or a corner of a cell.
#[derive(Clone, Copy)]
pub(crate) struct Viewpoint {
    pub(crate) cell: GridPosition,
    /// The point, from the centre of the cell.
    pub(crate) offset: ExactOffset,
}

impl Viewpoint {
    pub(crate) fn centre(cell: GridPosition) -> Self {
        Self {
            cell,
            offset: ExactOffset::default(),
        }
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
        to: GridPosition,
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
        to: GridPosition,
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
