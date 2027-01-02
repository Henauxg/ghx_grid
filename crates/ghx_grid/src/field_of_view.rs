//! Lines of sight from one point to many cells.

use std::cmp::Ordering;
use std::collections::VecDeque;

use crate::cell_geometry::{ExactOffset, Tiling};
use crate::cell_point::CellPoint;
use crate::coordinate_system::CoordinateSystem;
use crate::line_walk::{CellOnWay, LineWalk, Step, STEPS_COUNT};
use crate::obstacles::Obstacles;
use crate::position::CellPosition;
use crate::sight::LinesOfSight;

/// The lines of sight from a point to many cells. They share a part of their work.
pub(crate) struct FieldOfView<'map, O: Obstacles> {
    lines: LinesOfSight<'map, O>,
    /// `None` if the lines have to be followed one by one.
    paths: Option<OutwardPaths<<O::System as CoordinateSystem>::Direction>>,
}

impl<'map, O: Obstacles> FieldOfView<'map, O> {
    /// Prepares the lines of sight along `ways`, which lead from the point to the centres of cells.
    pub(crate) fn new(
        map: &'map O,
        from: CellPoint,
        ways: impl Iterator<Item = ExactOffset>,
    ) -> Self {
        Self {
            lines: LinesOfSight::new(map, from),
            paths: OutwardPaths::new(map, from, ways),
        }
    }

    /// Returns whether nothing blocks the line along one of the prepared ways.
    pub(crate) fn sees_along(&mut self, way: ExactOffset) -> bool {
        match &mut self.paths {
            Some(paths) => paths.sees_along(way),
            None => self.lines.sees_along(way),
        }
    }
}

/// What is known about a cell after following the [paths](OutwardPaths) to it.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum View {
    /// Every path is blocked, so the cell is not in sight.
    #[default]
    Hidden,
    /// At least one path is free. Only the line can tell whether the cell is in sight.
    Partial,
    /// Every path is free, so the cell is in sight.
    Clear,
}

/// A cell in a box around the paths.
#[derive(Clone, Copy, Default)]
struct PathCell {
    view: View,
    /// The number of free steps that lead to this cell from a clear cell closer to the start.
    clear_steps: u8,
    /// A bit for each free step of a path from this cell, at the rank of this step.
    free_steps: u8,
}

/// The paths from a point to the cells of a box. A step of a path never comes back closer to the
/// point, and a line only makes such steps. So the line to a cell is one of the paths to this cell.
///
/// On a square grid, each step leads further away. On a hex grid, a line can also go through two
/// neighbours that are as far away as each other.
struct OutwardPaths<D> {
    cells_box: CellsBox,
    cells: Vec<PathCell>,
    /// How much each step changes the index of a cell, at the rank of this step.
    strides: [isize; STEPS_COUNT],
    from: ExactOffset,
    walk: LineWalk<D, usize>,
}

/// A cell that a path has reached.
#[derive(Clone, Copy)]
struct ReachedCell {
    pos: CellPosition,
    /// The way to its centre from the start of the paths.
    way: ExactOffset,
    /// Its place in the box.
    coordinates: [i64; 3],
    index: usize,
}

impl<D: Copy> OutwardPaths<D> {
    /// Returns `None` if it is faster to follow each line.
    fn new<O: Obstacles<System: CoordinateSystem<Direction = D>>>(
        map: &O,
        from: CellPoint,
        ways: impl Iterator<Item = ExactOffset>,
    ) -> Option<Self> {
        /// A box with more cells than this for each way takes longer than the lines.
        const MAX_CELLS_PER_WAY: usize = 16;

        let grid = map.grid();
        let tiling = grid.coord_system().tiling();
        // `Tiling::steps_away` does not measure from a corner or a side of a hex.
        if tiling == Tiling::Hex && !from.is_centre() {
            return None;
        }
        let walk = LineWalk::new(grid, from);
        let first_cells: Vec<CellOnWay> = walk.first_cells().collect();
        let mut cells_box = CellsBox::new(tiling);
        for cell in &first_cells {
            cells_box.extend(cell.centre);
        }
        let mut way_count: usize = 0;
        for way in ways {
            cells_box.extend(way + from.offset);
            way_count += 1;
        }
        let cell_count = cells_box.cell_count()?;
        if cell_count > way_count.saturating_mul(MAX_CELLS_PER_WAY) {
            return None;
        }
        let mut strides = [0; STEPS_COUNT];
        for step in walk.steps() {
            if let Some(stride) = strides.get_mut(step.rank) {
                *stride = cells_box.stride(step.offset);
            }
        }
        let mut paths = Self {
            cells: vec![PathCell::default(); cell_count],
            strides,
            from: from.offset,
            walk: walk.with_places(|centre| cells_box.index_of(centre)),
            cells_box,
        };
        paths.follow(map, &first_cells);
        Some(paths)
    }

    /// Follows every path from the first cells, one step at a time.
    fn follow<O: Obstacles<System: CoordinateSystem<Direction = D>>>(
        &mut self,
        map: &O,
        first_cells: &[CellOnWay],
    ) {
        let grid = map.grid();
        let tiling = grid.coord_system().tiling();
        // The steps between cells that are as far away as each other come first, because they say
        // whether the cell is clear for the next ones.
        let orders: &[Ordering] = match tiling {
            Tiling::Square => &[Ordering::Greater],
            Tiling::Hex => &[Ordering::Equal, Ordering::Greater],
        };
        let steps = self.walk.steps().map(|step| {
            let change = tiling.coordinates(step.offset);
            (step, change, self.cells_box.stride(step.offset))
        });
        let steps: Vec<(&Step<D>, [i64; 3], isize)> = steps.collect();
        let mut to_leave = VecDeque::new();
        for &CellOnWay { pos, centre } in first_cells {
            let coordinates = tiling.coordinates(centre);
            if let Some(index) = self.cells_box.index(coordinates) {
                if let Some(cell) = self.cells.get_mut(index) {
                    cell.view = View::Partial;
                }
                to_leave.push_back(ReachedCell {
                    pos,
                    way: centre - self.from,
                    coordinates,
                    index,
                });
            }
        }
        // Each step leads one step further away, so all the steps to a cell come before the cell.
        while let Some(ReachedCell {
            pos,
            way,
            coordinates,
            index,
        }) = to_leave.pop_front()
        {
            let Some(cell) = self.cells.get_mut(index) else {
                continue;
            };
            let is_clear = cell.clear_steps == tiling.last_steps_count(way);
            if is_clear {
                cell.view = View::Clear;
            }
            // The cell where the paths start does not block them, but cells around a corner or a
            // side can.
            if way != ExactOffset::default() && map.blocks_cell(pos) {
                continue;
            }
            let steps_away = tiling.steps_away(way);
            let mut are_clear = is_clear;
            let mut free_steps = 0;
            for &order in orders {
                for &(step, change, stride) in &steps {
                    let next_way = way + step.offset;
                    if tiling.steps_away(next_way).cmp(&steps_away) != order {
                        continue;
                    }
                    let [a, b, c] = coordinates;
                    let next_coordinates = [a + change[0], b + change[1], c + change[2]];
                    if !self.cells_box.contains(next_coordinates) {
                        continue;
                    }
                    let Some(next_pos) = grid.step(pos, step.direction) else {
                        continue;
                    };
                    if map.blocks_edge(pos, step.direction) {
                        // A line to a cell that is further away can go through both cells.
                        are_clear &= order == Ordering::Greater;
                        continue;
                    }
                    free_steps |= 1 << step.rank;
                    let next_index = index.wrapping_add_signed(stride);
                    let Some(next) = self.cells.get_mut(next_index) else {
                        continue;
                    };
                    if are_clear && order == Ordering::Greater {
                        next.clear_steps += 1;
                    }
                    if next.view == View::Hidden {
                        next.view = View::Partial;
                        to_leave.push_back(ReachedCell {
                            pos: next_pos,
                            way: next_way,
                            coordinates: next_coordinates,
                            index: next_index,
                        });
                    }
                }
            }
            if let Some(cell) = self.cells.get_mut(index) {
                cell.free_steps = free_steps;
            }
        }
    }

    fn sees_along(&mut self, way: ExactOffset) -> bool {
        let index = self.cells_box.index_of(way + self.from);
        let cell = index.and_then(|index| self.cells.get(index));
        match cell.map_or(View::Hidden, |cell| cell.view) {
            View::Hidden => return false,
            View::Clear => return true,
            View::Partial => (),
        }
        let Self {
            cells,
            strides,
            walk,
            ..
        } = self;
        let step = |index: usize, step: &Step<D>| {
            let is_free = cells.get(index)?.free_steps & (1 << step.rank) != 0;
            is_free.then_some(index.checked_add_signed(*strides.get(step.rank)?)?)
        };
        walk.follow(way, step, |_| ())
    }
}

/// A box around cells. Its axes are those of [`Tiling::coordinates`], so that a path between two of
/// its cells stays inside if each step goes away from the first one.
#[derive(Clone, Copy)]
struct CellsBox {
    tiling: Tiling,
    /// The smallest coordinate of a cell on each axis.
    min: [i64; 3],
    /// The largest coordinate of a cell on each axis.
    max: [i64; 3],
}

impl CellsBox {
    /// Creates a box without cells.
    fn new(tiling: Tiling) -> Self {
        Self {
            tiling,
            min: [i64::MAX; 3],
            max: [i64::MIN; 3],
        }
    }

    /// Makes the box large enough for a cell.
    fn extend(&mut self, centre: ExactOffset) {
        let coordinates = self.tiling.coordinates(centre);
        let axes = self.min.iter_mut().zip(&mut self.max);
        for ((min, max), coordinate) in axes.zip(coordinates) {
            *min = coordinate.min(*min);
            *max = coordinate.max(*max);
        }
    }

    /// Returns the number of cells, or `None` if it is too large.
    fn cell_count(&self) -> Option<usize> {
        let mut axes = self.min.iter().zip(&self.max);
        axes.try_fold(1_usize, |count, (min, max)| {
            let size = usize::try_from(max.checked_sub(*min)?.checked_add(1)?).ok()?;
            count.checked_mul(size)
        })
    }

    #[inline]
    fn contains(&self, coordinates: [i64; 3]) -> bool {
        let axes = self.min.iter().zip(&self.max);
        let mut axes = axes.zip(coordinates);
        axes.all(|((min, max), coordinate)| *min <= coordinate && coordinate <= *max)
    }

    /// Returns the index of a cell, or `None` if it is outside the box.
    #[inline]
    fn index(&self, coordinates: [i64; 3]) -> Option<usize> {
        let axes = self.min.iter().zip(&self.max);
        let index = axes
            .zip(coordinates)
            .fold(0, |index, ((min, max), coordinate)| {
                index * (max - min + 1) + (coordinate - min)
            });
        self.contains(coordinates).then_some(index as usize)
    }

    /// Returns the index of the cell with this centre, or `None` if it is outside the box.
    #[inline]
    fn index_of(&self, centre: ExactOffset) -> Option<usize> {
        self.index(self.tiling.coordinates(centre))
    }

    /// Returns how much a step changes the index of a cell.
    fn stride(&self, step: ExactOffset) -> isize {
        let axes = self.min.iter().zip(&self.max);
        let mut stride = 0;
        for ((min, max), coordinate) in axes.zip(self.tiling.coordinates(step)) {
            stride = stride * (max - min + 1) + coordinate;
        }
        // A box that is in memory has less than `isize::MAX` cells.
        stride as isize
    }
}
