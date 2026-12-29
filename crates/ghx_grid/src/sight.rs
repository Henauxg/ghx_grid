//! Straight lines between cells, and what blocks them.
//!
//! A line goes from the centre of a cell to the centre of another one. If an axis loops, it goes
//! the shortest way.

use crate::cell_geometry::{ExactLine, ExactOffset, LinePart};
use crate::coordinate_system::CoordinateSystem;
use crate::obstacles::Obstacles;
use crate::position::GridPosition;
use crate::regular_grid::RegularGrid;

/// Returns the cells on the line from one cell to another, in order. Both cells are included.
///
/// A cell that the line only touches at one point is left out. On a hex grid, a line can run
/// exactly between two cells, and both are then included.
///
/// If an axis loops and two ways are equally short, the line goes one of these ways. If one of the
/// two cells is outside the grid, there are no cells.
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
    from: GridPosition,
    to: GridPosition,
) -> impl Iterator<Item = GridPosition> + '_ {
    let start = Viewpoint::centre(from);
    let line = shortest_lines(grid, start, to).next();
    let walk = line.map(|line| LineWalk::new(grid, start, line, |_| true, |_, _| true));
    let crossed = walk.into_iter().flatten();
    let crossed = crossed.filter(|cell| !cell.part.is_point());
    crossed.map(|cell| cell.pos)
}

/// Returns whether nothing blocks the line from one cell to another.
///
/// The two cells themselves never block it, so an actor sees the pillar that stops its view. If the
/// line goes exactly through a corner, or exactly between two cells, one free way around is enough.
/// On a layer, it is only blocked if both sides are.
///
/// If an axis loops and two ways are equally short, one free way is enough. If one of the two cells
/// is outside the grid, the result is `false`.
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
pub fn has_line_of_sight<O: Obstacles>(map: &O, from: GridPosition, to: GridPosition) -> bool {
    sees(map, Viewpoint::centre(from), to)
}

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
}

/// Returns whether nothing blocks one of the shortest lines from a point to the centre of a cell.
pub(crate) fn sees<O: Obstacles>(map: &O, from: Viewpoint, to: GridPosition) -> bool {
    shortest_lines(map.grid(), from, to).any(|line| is_free(map, from, line))
}

/// Returns whether nothing blocks the line from a point to the centre of a cell. `way` leads from
/// the point to this centre. If an axis loops, the line can go the longer way.
pub(crate) fn sees_along<O: Obstacles>(map: &O, from: Viewpoint, way: ExactOffset) -> bool {
    let line = ExactLine {
        tiling: map.grid().coord_system().tiling(),
        start: from.offset,
        end: from.offset + way,
    };
    is_free(map, from, line)
}

fn is_free<O: Obstacles>(map: &O, from: Viewpoint, line: ExactLine) -> bool {
    // A line that starts in a cell can leave it, but the cells around a corner can block.
    let is_free = |cell: &CellOnLine| {
        cell.centre == line.end
            || (from.is_centre() && cell.centre == line.start)
            || !map.blocks_cell(cell.pos)
    };
    let is_open = |cell: &CellOnLine, direction| !map.blocks_edge(cell.pos, direction);
    let mut visible = LineWalk::new(map.grid(), from, line, is_free, is_open);
    visible.any(|cell| cell.centre == line.end)
}

/// A cell that a line touches.
#[derive(Clone, Copy)]
struct CellOnLine {
    pos: GridPosition,
    /// The centre of this cell, from the centre of the first one. It tells how often the line went
    /// around an axis that loops.
    centre: ExactOffset,
    /// How far the centre is in the direction of the line.
    progress: i128,
    part: LinePart,
}

/// Returns the shortest line from a point to the centre of a cell. If an axis loops, there can be
/// several.
fn shortest_lines<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
    from: Viewpoint,
    to: GridPosition,
) -> impl Iterator<Item = ExactLine> + '_ {
    let is_inside = grid.contains(from.cell) && grid.contains(to);
    let system = grid.coord_system();
    let tiling = system.tiling();
    let lines = move || {
        let deltas = is_inside.then(|| grid.deltas(from.cell, to));
        deltas.into_iter().flatten().map(move |delta| ExactLine {
            tiling,
            start: from.offset,
            end: system.exact_offset(from.cell, delta),
        })
    };
    let squared_length = move |line: &ExactLine| tiling.dot(line.change(), line.change());
    let shortest = lines().map(|line| squared_length(&line)).min();
    lines().filter(move |line| Some(squared_length(line)) == shortest)
}

/// A step to a neighbour that goes forward on a line.
struct ForwardStep<D> {
    direction: D,
    /// The way to the centre of the neighbour.
    offset: ExactOffset,
    /// How far the step goes in the direction of the line.
    progress: i128,
}

/// Follows a line from its start and returns the cells that it reaches, in the order of the line.
/// It only enters the cells that `is_free` accepts, through the edges that `is_open` accepts. If
/// the line goes through a corner, it can go around it on each side.
struct LineWalk<'grid, C: CoordinateSystem, F, O> {
    grid: &'grid RegularGrid<C>,
    line: ExactLine,
    is_free: F,
    is_open: O,
    forward: Vec<ForwardStep<C::Direction>>,
    /// The cells that were reached, but not returned yet.
    reached: Vec<CellOnLine>,
}

impl<'grid, C, F, O> LineWalk<'grid, C, F, O>
where
    C: CoordinateSystem,
    F: Fn(&CellOnLine) -> bool,
    O: Fn(&CellOnLine, C::Direction) -> bool,
{
    fn new(
        grid: &'grid RegularGrid<C>,
        from: Viewpoint,
        line: ExactLine,
        is_free: F,
        is_open: O,
    ) -> Self {
        let mut reached = first_cells(grid, from, &line);
        reached.retain(&is_free);
        let change = line.change();
        let steps = steps_from(grid, from.cell);
        let forward = steps.map(|(direction, offset)| ForwardStep {
            direction,
            offset,
            progress: line.tiling.dot(offset, change),
        });
        let forward = forward.filter(|step| step.progress > 0);
        Self {
            grid,
            line,
            is_free,
            is_open,
            forward: forward.collect(),
            reached,
        }
    }
}

impl<C, F, O> Iterator for LineWalk<'_, C, F, O>
where
    C: CoordinateSystem,
    F: Fn(&CellOnLine) -> bool,
    O: Fn(&CellOnLine, C::Direction) -> bool,
{
    type Item = CellOnLine;

    fn next(&mut self) -> Option<CellOnLine> {
        let cells = self.reached.iter().enumerate();
        let (index, _) = cells.min_by_key(|(_, cell)| cell.progress)?;
        let cell = self.reached.swap_remove(index);
        for step in &self.forward {
            let centre = cell.centre + step.offset;
            // Every step goes forward, so a cell that was already returned cannot come back.
            if self.reached.iter().any(|known| known.centre == centre) {
                continue;
            }
            let Some(part) = self.line.part_in(centre) else {
                continue;
            };
            // Three hexes touch each other at a corner. The line does not go from the first one to
            // the last one if it goes through the second one in between.
            if part.enter > cell.part.leave {
                continue;
            }
            let Some(pos) = self.grid.step(cell.pos, step.direction) else {
                continue;
            };
            let next = CellOnLine {
                pos,
                centre,
                progress: cell.progress + step.progress,
                part,
            };
            if (self.is_open)(&cell, step.direction) && (self.is_free)(&next) {
                self.reached.push(next);
            }
        }
        Some(cell)
    }
}

/// Returns each direction, with the way from the centre of a cell to the next one.
fn steps_from<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
    cell: GridPosition,
) -> impl Iterator<Item = (C::Direction, ExactOffset)> + '_ {
    let system = grid.coord_system();
    system.directions().iter().map(move |&direction| {
        let delta = system.delta(cell, direction, 1);
        (direction, system.exact_offset(cell, delta))
    })
}

/// Returns the cells that contain the start of a line. If it starts at a corner, there are several.
fn first_cells<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
    from: Viewpoint,
    line: &ExactLine,
) -> Vec<CellOnLine> {
    let mut candidates = vec![(from.cell, ExactOffset::default())];
    // Only a corner has other cells around it. On a square grid, the one on the other side is two
    // steps away.
    let step_count = if from.is_centre() { 0 } else { 2 };
    let corner = ExactLine {
        end: line.start,
        ..*line
    };
    for _ in 0..step_count {
        for (cell, centre) in candidates.clone() {
            for (direction, step) in steps_from(grid, from.cell) {
                let centre = centre + step;
                let is_known = candidates.iter().any(|&(_, known)| known == centre);
                if is_known || corner.part_in(centre).is_none() {
                    continue;
                }
                if let Some(pos) = grid.step(cell, direction) {
                    candidates.push((pos, centre));
                }
            }
        }
    }
    let candidates = candidates.into_iter();
    let cells = candidates.filter_map(|(pos, centre)| {
        Some(CellOnLine {
            pos,
            centre,
            progress: line.tiling.dot(centre, line.change()),
            part: line.part_in(centre)?,
        })
    });
    cells.collect()
}
