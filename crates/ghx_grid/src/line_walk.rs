//! Which cells a line touches.

use std::mem;
use std::ops::{Add, Mul};

use crate::cell_geometry::{ExactOffset, Tiling, SIDE_PAIRS_COUNT};
use crate::cell_point::CellPoint;
use crate::coordinate_system::CoordinateSystem;
use crate::position::CellPosition;
use crate::regular_grid::RegularGrid;

/// How far a line can go across a pair of sides.
const MAX_SLOPE: i64 = 1 << 30;

/// The number of steps from a cell, for the tiling that has the most.
pub(crate) const STEPS_COUNT: usize = 2 * SIDE_PAIRS_COUNT;

/// A step to a neighbour.
#[derive(Clone, Copy)]
pub(crate) struct Step<D> {
    pub(crate) direction: D,
    /// The rank of the step among those of a cell. It is less than [`STEPS_COUNT`].
    pub(crate) rank: usize,
    /// The way to the centre of the neighbour.
    pub(crate) offset: ExactOffset,
    /// How far the step goes across each pair of sides.
    slopes: [i64; SIDE_PAIRS_COUNT],
}

/// The steps through a pair of sides, or `None` if no direction of the grid goes through them.
struct StepsAcross<D> {
    forward: Option<Step<D>>,
    backward: Option<Step<D>>,
}

impl<D> StepsAcross<D> {
    /// Returns the step in the direction of the sides if `slope` is positive, and the other one if
    /// it is not.
    #[inline]
    fn towards(&self, slope: i64) -> Option<&Step<D>> {
        let step = if slope > 0 {
            &self.forward
        } else {
            &self.backward
        };
        step.as_ref()
    }
}

/// A cell that lines can go through.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CellOnWay {
    pub(crate) pos: CellPosition,
    /// The way to its centre from the centre of the cell where the lines start. It tells how often
    /// a line went around an axis that loops.
    pub(crate) centre: ExactOffset,
}

/// A cell that contains the start of the lines.
struct FirstCell<P> {
    place: P,
    centre: ExactOffset,
}

/// Follows lines from a point to the centres of cells. If a line goes through a corner, it can go
/// around it on each side.
///
/// Each point of the grid belongs to the closest centres. So a line only gets closer to a neighbour
/// than to a cell by going through the side between them, and it leaves a cell through the sides
/// that it reaches first.
///
/// `P` is what the caller uses to find a cell. Two cells of a line must have different places, even
/// if an axis loops.
pub(crate) struct LineWalk<D, P> {
    tiling: Tiling,
    steps: [StepsAcross<D>; SIDE_PAIRS_COUNT],
    from: ExactOffset,
    first_cells: Vec<FirstCell<P>>,
    /// The memory of [`Line::front`], for the next line.
    front: Vec<CellOnLine<P, i64>>,
}

impl<D: Copy> LineWalk<D, CellOnWay> {
    pub(crate) fn new<C: CoordinateSystem<Direction = D>>(
        grid: &RegularGrid<C>,
        from: CellPoint,
    ) -> Self {
        let first_cells = cells_around(grid, from).into_iter();
        let first_cells = first_cells.map(|cell| FirstCell {
            place: cell,
            centre: cell.centre,
        });
        Self {
            tiling: grid.coord_system().tiling(),
            steps: steps_across(grid, from.cell),
            from: from.offset,
            first_cells: first_cells.collect(),
            front: Vec::new(),
        }
    }

    /// Returns the cells that contain the start.
    pub(crate) fn first_cells(&self) -> impl Iterator<Item = CellOnWay> + '_ {
        self.first_cells.iter().map(|cell| cell.place)
    }

    /// Changes how the caller finds a cell. `place` receives the centre of the cell. No line goes
    /// through the first cells for which it returns `None`.
    pub(crate) fn with_places<P>(self, place: impl Fn(ExactOffset) -> Option<P>) -> LineWalk<D, P> {
        let first_cells = self.first_cells.into_iter();
        let first_cells = first_cells.filter_map(|FirstCell { centre, .. }| {
            let place = place(centre)?;
            Some(FirstCell { place, centre })
        });
        LineWalk {
            tiling: self.tiling,
            steps: self.steps,
            from: self.from,
            first_cells: first_cells.collect(),
            front: Vec::new(),
        }
    }
}

impl<D: Copy, P: Copy + PartialEq> LineWalk<D, P> {
    /// Returns each step that a direction of the grid makes.
    pub(crate) fn steps(&self) -> impl Iterator<Item = &Step<D>> {
        let steps = self.steps.iter();
        steps.flat_map(|steps| steps.forward.iter().chain(&steps.backward))
    }

    /// Follows the line along `way`, which leads from the point to the centre of a cell. Returns
    /// whether it reaches this cell.
    ///
    /// `go` returns where a step from a cell leads, or `None` if the line cannot make this step.
    /// `visit` receives each cell that the line reaches, in the order of the line, except those
    /// that it only touches at one point.
    ///
    /// It does not follow a line that is too long. In some directions, the limit is 2^27 cells.
    #[inline]
    pub(crate) fn follow(
        &mut self,
        way: ExactOffset,
        go: impl Fn(P, &Step<D>) -> Option<P>,
        visit: impl FnMut(P),
    ) -> bool {
        let sides = self.tiling.sides();
        let slopes = sides.each_ref().map(|sides| sides.project(way));
        // With this limit, the moments of any line fit in an `i128`.
        if slopes.iter().any(|slope| slope.abs() > MAX_SLOPE) {
            return false;
        }
        // The largest moments are less than 16 times the product of the slopes.
        let largest_moment = slopes.iter().try_fold(16_i64, |product, slope| {
            product.checked_mul(slope.abs().max(1))
        });
        if largest_moment.is_none() {
            let mut line: Line<'_, D, P, i128> = Line::new(self, slopes, Vec::new());
            return line.follow(go, visit);
        }
        let front = mem::take(&mut self.front);
        let mut line: Line<'_, D, P, i64> = Line::new(self, slopes, front);
        let is_reached = line.follow(go, visit);
        self.front = line.front;
        is_reached
    }
}

/// A cell that a line touches.
#[derive(Clone, Copy)]
struct CellOnLine<P, N> {
    place: P,
    /// For each pair of sides, the moment when the line crosses the one that is in its direction.
    moments: [N; SIDE_PAIRS_COUNT],
}

impl<P, N: Copy + Ord + Add<Output = N>> CellOnLine<P, N> {
    /// Returns the moment when the line leaves this cell.
    #[inline]
    fn leaves_at(&self) -> N {
        let [a, b, c, d] = self.moments;
        a.min(b).min(c).min(d)
    }

    /// Returns the cell on the other side of a crossing.
    #[inline]
    fn after<D>(&self, crossing: &Crossing<'_, D, N>, place: P) -> Self {
        let mut moments = self.moments;
        for (moment, delay) in moments.iter_mut().zip(crossing.delays) {
            *moment = *moment + delay;
        }
        Self { place, moments }
    }
}

/// What happens when a line goes through a pair of sides.
struct Crossing<'walk, D, N> {
    /// `None` if no direction of the grid goes through these sides.
    step: Option<&'walk Step<D>>,
    /// How much later the line crosses the sides of the next cell, for each pair of sides.
    delays: [N; SIDE_PAIRS_COUNT],
}

/// A line to the centre of a cell.
///
/// A moment says how far the line is, from 0 at its start to [`end`](Self::end). The unit is chosen
/// so that each side is crossed at a whole number, which makes the results exact.
struct Line<'walk, D, P, N> {
    crossings: [Crossing<'walk, D, N>; SIDE_PAIRS_COUNT],
    end: N,
    /// The cells that contain the current point of the line.
    front: Vec<CellOnLine<P, N>>,
}

impl<'walk, D, P, N> Line<'walk, D, P, N>
where
    P: Copy + PartialEq,
    N: Copy + Ord + From<i64> + Add<Output = N> + Mul<Output = N>,
{
    /// Creates a line. `slopes` says how far it goes across each pair of sides. It uses the memory
    /// of `front`.
    fn new(
        walk: &'walk LineWalk<D, P>,
        slopes: [i64; SIDE_PAIRS_COUNT],
        mut front: Vec<CellOnLine<P, N>>,
    ) -> Self {
        let sides = walk.tiling.sides();
        // A line that is parallel to some sides has a slope of 0. It never crosses them.
        let lengths = slopes.map(|slope| N::from(slope.abs().max(1)));
        let [a, b, c, d] = lengths;
        let (ab, cd) = (a * b, c * d);
        let end = ab * cd;
        let units = [b * cd, a * cd, ab * d, ab * c];

        front.clear();
        for &FirstCell { place, centre } in &walk.first_cells {
            let mut moments = [end + end; SIDE_PAIRS_COUNT];
            let values = moments.iter_mut().zip(sides).zip(slopes).zip(units);
            for (((moment, sides), slope), unit) in values {
                if slope != 0 {
                    let position = slope.signum() * sides.project(walk.from - centre);
                    *moment = N::from(sides.distance - position) * unit;
                }
            }
            front.push(CellOnLine { place, moments });
        }

        let mut each_slope = slopes.into_iter();
        let crossings = walk.steps.each_ref().map(|steps| {
            let step = each_slope.next().and_then(|slope| steps.towards(slope));
            let mut delays = [N::from(0); SIDE_PAIRS_COUNT];
            if let Some(step) = step {
                let values = delays.iter_mut().zip(step.slopes).zip(slopes).zip(units);
                for (((delay, step_slope), slope), unit) in values {
                    *delay = N::from(step_slope * slope.signum()) * unit;
                }
            }
            Crossing { step, delays }
        });
        Self {
            crossings,
            end,
            front,
        }
    }

    #[inline]
    fn follow(&mut self, go: impl Fn(P, &Step<D>) -> Option<P>, mut visit: impl FnMut(P)) -> bool {
        for cell in &self.front {
            if cell.leaves_at() > N::from(0) {
                visit(cell.place);
            }
        }
        loop {
            if let [cell] = self.front.as_mut_slice() {
                // Nearly every cell is left through one side.
                let mut leave = self.end;
                let mut crossed = None;
                let mut is_corner = false;
                for (moment, crossing) in cell.moments.iter().zip(&self.crossings) {
                    if *moment < leave {
                        leave = *moment;
                        crossed = Some(crossing);
                        is_corner = false;
                    } else if *moment == leave {
                        is_corner = true;
                    }
                }
                let Some(crossing) = crossed else {
                    // Only the last cell contains the line up to its end.
                    return true;
                };
                if !is_corner {
                    let next = crossing.step.and_then(|step| go(cell.place, step));
                    let Some(place) = next else {
                        return false;
                    };
                    *cell = cell.after(crossing, place);
                    visit(place);
                    continue;
                }
            }
            let Some(leave) = self.front.iter().map(CellOnLine::leaves_at).min() else {
                return false;
            };
            if self.front.iter().any(|cell| cell.leaves_at() >= self.end) {
                return true;
            }
            self.cross_sides_at(leave, &go, &mut visit);
        }
    }

    /// Goes from the cells that the line leaves at `leave` to their neighbours.
    fn cross_sides_at(
        &mut self,
        leave: N,
        go: impl Fn(P, &Step<D>) -> Option<P>,
        mut visit: impl FnMut(P),
    ) {
        // The line can also leave a neighbour at this moment, if it only touches a corner of it.
        let mut rank = 0;
        while let Some(&cell) = self.front.get(rank) {
            rank += 1;
            for (moment, crossing) in cell.moments.iter().zip(&self.crossings) {
                if *moment != leave {
                    continue;
                }
                let next = crossing.step.and_then(|step| go(cell.place, step));
                let Some(place) = next else {
                    continue;
                };
                if self.front.iter().any(|known| known.place == place) {
                    continue;
                }
                let next = cell.after(crossing, place);
                if next.leaves_at() > leave {
                    visit(place);
                }
                self.front.push(next);
            }
        }
        self.front.retain(|cell| cell.leaves_at() > leave);
    }
}

fn steps_across<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
    cell: CellPosition,
) -> [StepsAcross<C::Direction>; SIDE_PAIRS_COUNT] {
    let system = grid.coord_system();
    let sides = system.tiling().sides();
    let mut ranks = 0..;
    sides.each_ref().map(|sides_to_cross| {
        let mut step = |distance| {
            let rank = ranks.next()?;
            let mut directions = system.directions().iter();
            directions.find_map(|&direction| {
                let offset = system.exact_offset(cell, system.delta(cell, direction, 1));
                (sides_to_cross.project(offset) == distance).then(|| Step {
                    direction,
                    rank,
                    offset,
                    slopes: sides.each_ref().map(|sides| sides.project(offset)),
                })
            })
        };
        StepsAcross {
            forward: step(2 * sides_to_cross.distance),
            backward: step(-2 * sides_to_cross.distance),
        }
    })
}

/// Returns the cells that contain a point. There are several around a corner or a side.
fn cells_around<C: CoordinateSystem>(grid: &RegularGrid<C>, point: CellPoint) -> Vec<CellOnWay> {
    let mut cells = vec![CellOnWay {
        pos: point.cell,
        centre: ExactOffset::default(),
    }];
    if point.is_centre() {
        return cells;
    }
    let system = grid.coord_system();
    let is_in = |centre| {
        let mut sides = system.tiling().sides().iter();
        sides.all(|sides| sides.project(point.offset - centre).abs() <= sides.distance)
    };
    // On a square grid, the cell on the other side of a corner is two steps away.
    for _ in 0..2 {
        for CellOnWay { pos, centre } in cells.clone() {
            for &direction in system.directions() {
                let step = system.exact_offset(pos, system.delta(pos, direction, 1));
                let centre = centre + step;
                let is_known = cells.iter().any(|known| known.centre == centre);
                if is_known || !is_in(centre) {
                    continue;
                }
                if let Some(pos) = grid.step(pos, direction) {
                    cells.push(CellOnWay { pos, centre });
                }
            }
        }
    }
    cells
}
