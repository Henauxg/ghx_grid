//! Lines, sight and areas, compared with calculations on the real positions of the cells.

#![cfg(test)]

use std::cell::Cell;
use std::collections::BTreeSet;
use std::thread;

use ghx_grid::area::{Aim, Area, AreaOrigin, ConeRatio, ConeShape, Spread, MAX_EXACT_AXIS};
use ghx_grid::cartesian::coordinates::{Cartesian2D, Cartesian3D};
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::cell_geometry::ExactOffset;
use ghx_grid::cell_point::CellPoint;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::direction::GridDirection;
use ghx_grid::edge_data::EdgeData;
use ghx_grid::grid_data::GridData;
use ghx_grid::hex::coordinates::{Hex2D, Hex3D};
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::metric::{Diagonals, Metric};
use ghx_grid::obstacles::Obstacles;
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::sight;

const DIAGONALS: [Diagonals; 4] = [
    Diagonals::One,
    Diagonals::Alternating,
    Diagonals::Two,
    Diagonals::StraightLine,
];
const SPREADS: [Spread; 3] = [
    Spread::ThroughObstacles,
    Spread::InSight,
    Spread::AroundCorners,
];
type CellSet = BTreeSet<(u32, u32, u32)>;

const MARGIN: f64 = 1e-9;

fn cone_shape(width: u8, length: u8) -> Option<ConeShape> {
    ConeShape::new(ConeRatio { width, length })
}

/// Where the centres of the cells are. A cell is 1 wide.
trait World: CoordinateSystem {
    fn point(cell: CellPosition) -> [f64; 3];

    /// Returns how far an offset goes on a layer, and how far up.
    fn split(offset: [f64; 3]) -> ([f64; 2], f64) {
        ([offset[0], offset[1]], offset[2])
    }

    /// Returns the length of an offset on a layer, where a diagonal can count in part.
    fn length_on_layer(diagonals: Diagonals, [x, y]: [f64; 2]) -> f64 {
        combine(diagonals, x.abs(), y.abs())
    }
}

/// Returns the length of a move by `a` along an axis and by `b` along another one.
fn combine(diagonals: Diagonals, a: f64, b: f64) -> f64 {
    let (long, short) = (a.max(b), a.min(b));
    match diagonals {
        Diagonals::One => long,
        Diagonals::Alternating => long + short / 2.0,
        Diagonals::Two => long + short,
        Diagonals::StraightLine => long.hypot(short),
    }
}

fn hex_length(diagonals: Diagonals, [x, y]: [f64; 2]) -> f64 {
    let r = y / (3.0_f64.sqrt() / 2.0);
    let q = x - r / 2.0;
    match diagonals {
        Diagonals::StraightLine => x.hypot(y),
        _ => q.abs().max(r.abs()).max((q + r).abs()),
    }
}

/// Returns the points of a cell, and where they are.
fn points<C: World>(grid: &RegularGrid<C>, cell: CellPosition) -> Vec<(CellPoint, [f64; 3])> {
    let mut points = vec![(CellPoint::centre(cell), C::point(cell))];
    let directions = grid.coord_system().directions();
    for (index, &a) in directions.iter().enumerate() {
        for &b in &directions[index + 1..] {
            let corner = CellPoint::corner(grid, cell, a, b);
            if let (Some(corner), Some(next_a), Some(next_b)) =
                (corner, grid.step(cell, a), grid.step(cell, b))
            {
                points.push((corner, corner_point::<C>(cell, next_a, next_b)));
            }
        }
    }
    points.extend(sides(grid, cell));
    points
}

/// Returns the middle of each side of a cell between it and a neighbour, and where it is.
fn sides<C: World>(grid: &RegularGrid<C>, cell: CellPosition) -> Vec<(CellPoint, [f64; 3])> {
    let directions = grid.coord_system().directions().iter();
    let sides = directions.filter_map(|&side| {
        let (centre, next) = (C::point(cell), C::point(grid.step(cell, side)?));
        let middle = [0, 1, 2].map(|axis| (centre[axis] + next[axis]) / 2.0);
        Some((CellPoint::side(grid, cell, side)?, middle))
    });
    sides.collect()
}

impl World for Cartesian2D {
    fn point(cell: CellPosition) -> [f64; 3] {
        [cell.x, cell.y, cell.z].map(f64::from)
    }
}

impl World for Cartesian3D {
    fn split(offset: [f64; 3]) -> ([f64; 2], f64) {
        ([offset[0], offset[2]], offset[1])
    }

    fn point(cell: CellPosition) -> [f64; 3] {
        [cell.x, cell.y, cell.z].map(f64::from)
    }
}

fn hex_point(column: u32, row: u32, layer: u32) -> [f64; 3] {
    let shift = if row % 2 == 1 { 0.5 } else { 0.0 };
    let row_spacing = 3.0_f64.sqrt() / 2.0;
    [
        f64::from(column) + shift,
        f64::from(row) * row_spacing,
        f64::from(layer),
    ]
}

impl World for Hex2D {
    fn length_on_layer(diagonals: Diagonals, offset: [f64; 2]) -> f64 {
        hex_length(diagonals, offset)
    }

    fn point(cell: CellPosition) -> [f64; 3] {
        hex_point(cell.x, cell.y, cell.z)
    }
}

impl World for Hex3D {
    fn length_on_layer(diagonals: Diagonals, offset: [f64; 2]) -> f64 {
        hex_length(diagonals, offset)
    }

    fn point(cell: CellPosition) -> [f64; 3] {
        hex_point(cell.x, cell.z, cell.y)
    }
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot(minus(a, b), minus(a, b)).sqrt()
}

fn positions<C: CoordinateSystem>(grid: &RegularGrid<C>) -> Vec<CellPosition> {
    grid.positions().collect()
}

fn set(cells: impl IntoIterator<Item = CellPosition>) -> CellSet {
    cells
        .into_iter()
        .map(|cell| (cell.x, cell.y, cell.z))
        .collect()
}

/// Returns the next number of a sequence that looks random (SplitMix64).
fn next_random(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *seed;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// A map with pillars and walls.
struct Dungeon<C: CoordinateSystem> {
    is_pillar: GridData<C, bool>,
    is_wall: EdgeData<C, bool>,
}

impl<C: CoordinateSystem> Dungeon<C> {
    /// Puts a pillar on one cell in `one_in`, and a wall on as many edges.
    fn random(grid: &RegularGrid<C>, seed: &mut u64, one_in: u64) -> Self {
        let is_pillar =
            GridData::from_fn(grid.clone(), |_| next_random(seed).is_multiple_of(one_in));
        let mut is_wall = EdgeData::new(grid.clone(), false);
        for index in grid.indexes() {
            for &direction in grid.coord_system().directions() {
                if let Some(is_wall) = is_wall.get_mut(index, direction) {
                    *is_wall = next_random(seed).is_multiple_of(one_in);
                }
            }
        }
        Self { is_pillar, is_wall }
    }
}

impl<C: CoordinateSystem> Obstacles for Dungeon<C> {
    type System = C;

    fn grid(&self) -> &RegularGrid<C> {
        self.is_pillar.grid()
    }

    fn blocks_cell(&self, cell: CellPosition) -> bool {
        self.is_pillar.blocks_cell(cell)
    }

    fn blocks_edge(&self, cell: CellPosition, direction: C::Direction) -> bool {
        self.is_wall.blocks_edge(cell, direction)
    }
}

/// Runs a check on each kind of grid, at the same time. The checks compare many pairs of cells, so
/// the grids are small.
macro_rules! on_each_kind_of_grid {
    ($check:ident) => {
        thread::scope(|scope| {
            scope.spawn(|| $check(&RegularGrid::new_cartesian_2d(7, 6)));
            scope.spawn(|| $check(&RegularGrid::new_hex_2d(6, 7)));
            scope.spawn(|| $check(&RegularGrid::new_cartesian_3d(4, 3, 4)));
            scope.spawn(|| $check(&RegularGrid::new_hex_3d(4, 3, 4)));
        });
    };
}

/// Runs a check on grids whose axes loop, at the same time.
macro_rules! on_each_kind_of_loop {
    ($check:ident) => {
        thread::scope(|scope| {
            scope.spawn(|| {
                let grid = RegularGrid::new_cartesian_2d(5, 6);
                $check(&grid.looping_x().looping_y());
            });
            scope.spawn(|| {
                let grid = RegularGrid::new_hex_2d(5, 6);
                $check(&grid.looping_x().looping_y().unwrap());
            });
            scope.spawn(|| {
                let grid = RegularGrid::new_cartesian_3d(4, 3, 3);
                $check(&grid.looping_x().looping_y());
            });
            scope.spawn(|| {
                let grid = RegularGrid::new_hex_3d(3, 3, 4);
                $check(&grid.looping_y().looping_z().unwrap());
            });
            scope.spawn(|| {
                for size in [1, 2] {
                    let grid = RegularGrid::new_cartesian_2d(size, 4);
                    $check(&grid.looping_x().looping_y());
                    let grid = RegularGrid::new_hex_2d(size, 4);
                    $check(&grid.looping_x().looping_y().unwrap());
                }
            });
        });
    };
}

/// Each point of a line belongs to the closest cells. Returns the cells that contain a part of the
/// line, and those that are the only closest cell of at least one point.
fn sampled_line<C: World>(
    cells: &[CellPosition],
    from: [f64; 3],
    to: [f64; 3],
) -> (CellSet, CellSet) {
    const SAMPLES: u32 = 199;
    let mut owners: Vec<Vec<CellPosition>> = Vec::new();
    for sample in 0..=SAMPLES {
        let part = f64::from(sample) / f64::from(SAMPLES);
        let point = [0, 1, 2].map(|axis| from[axis] + part * (to[axis] - from[axis]));
        let distances = cells.iter().map(|&cell| distance(C::point(cell), point));
        let distances: Vec<f64> = distances.collect();
        let min = distances.iter().copied().fold(f64::MAX, f64::min);
        let closest = cells.iter().zip(distances);
        let closest = closest.filter(|(_, distance)| *distance < min + MARGIN);
        owners.push(closest.map(|(cell, _)| *cell).collect());
    }
    // The line only touches a cell at one point if two samples in a row do not share it.
    let shared = owners.windows(2).flat_map(|pair| {
        let both = pair[0].iter().filter(|cell| pair[1].contains(cell));
        both.copied().collect::<Vec<_>>()
    });
    let alone = owners.iter().filter(|owners| owners.len() == 1).flatten();
    (set(shared), set(alone.copied()))
}

#[test]
fn a_line_crosses_the_cells_that_are_closest_to_it() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let cells = positions(grid);
        for &from in &cells {
            for &to in &cells {
                let (crossed, alone) = sampled_line::<C>(&cells, C::point(from), C::point(to));
                let line: Vec<_> = sight::line(grid, from, to).collect();
                assert_eq!(set(line.iter().copied()), crossed, "{from} to {to}");
                assert_eq!(line.len(), crossed.len(), "no cell twice");
                assert_eq!((line.first(), line.last()), (Some(&from), Some(&to)));
                let progress = |cell: &CellPosition| {
                    let direction = minus(C::point(to), C::point(from));
                    dot(minus(C::point(*cell), C::point(from)), direction)
                };
                let progress: Vec<f64> = line.iter().map(progress).collect();
                assert!(progress.windows(2).all(|pair| pair[0] <= pair[1] + MARGIN));

                // A single pillar only blocks if a part of the line is inside.
                for &pillar in &cells {
                    let mut is_pillar = grid.new_grid_data(false);
                    assert!(is_pillar.set(pillar, true));
                    let blocks = pillar != from
                        && pillar != to
                        && alone.contains(&(pillar.x, pillar.y, pillar.z));
                    assert_eq!(
                        sight::has_line_of_sight(&is_pillar, from, to),
                        !blocks,
                        "{from} to {to}, with a pillar at {pillar}"
                    );
                }
            }
        }
    }
    on_each_kind_of_grid!(check);
}

#[test]
fn two_cells_see_each_other() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        let mut seed = 1;
        let mut visible_count = 0;
        let cells = positions(grid);
        for _ in 0..10 {
            let map = Dungeon::random(grid, &mut seed, 5);
            for &from in &cells {
                for &to in &cells {
                    let is_visible = sight::has_line_of_sight(&map, from, to);
                    assert_eq!(is_visible, sight::has_line_of_sight(&map, to, from));
                    visible_count += usize::from(is_visible);
                }
            }
        }
        let pair_count = 10 * cells.len() * cells.len();
        // On a tiny grid, everything can be in sight.
        let is_tiny = cells.len() < 10;
        assert!(is_tiny || (pair_count / 10..pair_count * 9 / 10).contains(&visible_count));
    }
    on_each_kind_of_grid!(check);
    on_each_kind_of_loop!(check);
}

#[test]
fn a_line_through_a_corner_needs_one_free_side() {
    let grid = RegularGrid::new_cartesian_2d(2, 2);
    let (from, to) = ((0, 0).into(), (1, 1).into());
    let mut is_pillar = grid.new_grid_data(false);
    assert!(is_pillar.set((1, 0), true));
    assert!(sight::has_line_of_sight(&is_pillar, from, to));
    assert!(is_pillar.set((0, 1), true));
    assert!(!sight::has_line_of_sight(&is_pillar, from, to));

    let mut is_wall = EdgeData::new(grid, false);
    assert!(is_wall.set((0, 0), CartesianDirection::XForward, true));
    assert!(sight::has_line_of_sight(&is_wall, from, to));
    assert!(is_wall.set((1, 1), CartesianDirection::XBackward, true));
    assert!(!sight::has_line_of_sight(&is_wall, from, to));

    // On a hex grid, this line runs between (0, 1) and (1, 1).
    let grid = RegularGrid::new_hex_2d(3, 3);
    let (from, to) = ((1, 0).into(), (1, 2).into());
    assert_eq!(sight::line(&grid, from, to).count(), 4);
    let mut is_pillar = grid.new_grid_data(false);
    assert!(is_pillar.set((0, 1), true));
    assert!(sight::has_line_of_sight(&is_pillar, from, to));
    assert!(is_pillar.set((1, 1), true));
    assert!(!sight::has_line_of_sight(&is_pillar, from, to));
}

#[test]
fn a_floor_blocks_the_view_between_layers() {
    let grid = RegularGrid::new_hex_3d(3, 2, 3);
    let mut is_floor = EdgeData::new(grid, false);
    let (below, above) = (CellPosition::new(1, 0, 1), CellPosition::new(1, 1, 1));
    assert!(sight::has_line_of_sight(&is_floor, below, above));
    assert!(is_floor.set(below, HexDirection::Up, true));
    assert!(!sight::has_line_of_sight(&is_floor, below, above));
    assert!(!sight::has_line_of_sight(&is_floor, above, below));
}

#[test]
fn a_line_goes_the_shortest_way() {
    let grid = RegularGrid::new_cartesian_2d(8, 3).looping_x();
    let (from, to) = (CellPosition::new_xy(1, 0), CellPosition::new_xy(6, 0));
    let expected = [(1, 0), (0, 0), (7, 0), (6, 0)].map(CellPosition::from);
    assert!(sight::line(&grid, from, to).eq(expected));
    let mut is_pillar = grid.new_grid_data(false);
    assert!(is_pillar.set((3, 0), true));
    assert!(sight::has_line_of_sight(&is_pillar, from, to));

    // Both ways to the opposite cell have the same length, and one of them is free.
    let opposite = (5, 0).into();
    assert!(sight::has_line_of_sight(&is_pillar, from, opposite));
    assert!(sight::has_line_of_sight(&is_pillar, opposite, from));
    assert!(is_pillar.set((7, 0), true));
    assert!(!sight::has_line_of_sight(&is_pillar, from, opposite));
}

/// A corner can be given from each cell around it. On a looping grid, one of these cells can be on
/// the other side of the grid.
#[test]
fn a_corner_sees_the_same_from_each_cell_around_it() {
    use HexDirection::{Side0, Side1, Side2, Side3, Side4, Side5};

    let metric = Metric::new(Diagonals::One);
    let mut seed = 5;
    for columns in [1, 2, 5] {
        let grid = RegularGrid::new_hex_2d(columns, 4).looping_x();
        for _ in 0..20 {
            let map = Dungeon::random(&grid, &mut seed, 5);
            for cell in positions(&grid) {
                let Some(above) = grid.step(cell, Side1) else {
                    continue;
                };
                let right = grid.step(cell, Side0).unwrap();
                let names = [
                    (cell, Side0, Side1),
                    (right, Side2, Side3),
                    (above, Side4, Side5),
                ];
                let seen = names.map(|(cell, side_a, side_b)| {
                    let corner = CellPoint::corner(&grid, cell, side_a, side_b).unwrap();
                    let area = Area::ball(corner, 9, metric);
                    set(area.with_spread(Spread::InSight).cells(&map))
                });
                assert_eq!(seen[0], seen[1], "{cell:?}");
                assert_eq!(seen[0], seen[2], "{cell:?}");
            }
        }
    }
}

#[test]
fn exact_offsets_stop_at_their_limits() {
    let largest = ExactOffset::new(i64::MAX, i64::MAX, i64::MAX);
    let smallest = ExactOffset::new(i64::MIN, i64::MIN, i64::MIN);
    let one = ExactOffset::new(1, 1, 1);
    assert_eq!(largest + one, largest);
    assert_eq!(smallest - one, smallest);
    let (offset, other) = (ExactOffset::new(1, 2, 3), ExactOffset::new(10, 20, 30));
    assert_eq!(offset + other, ExactOffset::new(11, 22, 33));
    assert_eq!(offset - other, ExactOffset::new(-9, -18, -27));
}

#[test]
fn nothing_is_seen_outside_the_grid() {
    let grid = RegularGrid::new_cartesian_2d(3, 3);
    let (inside, outside) = (CellPosition::new_xy(1, 1), CellPosition::new_xy(3, 1));
    for (from, to) in [(inside, outside), (outside, inside), (outside, outside)] {
        assert!(!sight::has_line_of_sight(&grid, from, to));
        assert!(sight::line(&grid, from, to).next().is_none());
    }
    let metric = Metric::new(Diagonals::One);
    assert!(!Area::ball(inside, 5, metric).contains(&grid, outside));
    assert!(Area::ball(outside, 5, metric).cells(&grid).next().is_none());
    assert!(
        Area::cone(outside, Aim::new(inside, 5), ConeShape::default())
            .cells(&grid)
            .next()
            .is_none()
    );
    assert!(
        Area::cone(inside, Aim::new(outside, 5), ConeShape::default())
            .cells(&grid)
            .next()
            .is_none()
    );
    assert_eq!(Area::cuboid(inside, (9, 9)).cells(&grid).count(), 4);
    assert!(!Area::cuboid(inside, (9, 9)).contains(&grid, outside));
}

/// Areas of each kind around the middle of a grid.
fn areas<C: World>(grid: &RegularGrid<C>) -> Vec<Area> {
    let cells = positions(grid);
    let middle = grid
        .index_from_coords(grid.size_x() / 2, grid.size_y() / 2, grid.size_z() / 2)
        .and_then(|index| grid.pos_from_index(index))
        .unwrap();
    let mut origins = vec![AreaOrigin::from(middle)];
    let neighbours = grid.neighbours(grid.index_from_pos(middle).unwrap());
    let body = neighbours
        .take(2)
        .filter_map(|index| grid.pos_from_index(index));
    origins.push(AreaOrigin::body(body));
    let directions = grid.coord_system().directions();
    for &a in directions {
        let corners = directions
            .iter()
            .filter_map(|&b| CellPoint::corner(grid, middle, a, b));
        origins.extend(corners.take(1).map(AreaOrigin::from));
    }
    let sides = sides(grid, middle).into_iter();
    origins.extend(sides.map(|(side, _)| side.into()));

    let mut areas = Vec::new();
    for origin in origins {
        for diagonals in DIAGONALS {
            let metric = Metric::new(diagonals);
            areas.push(Area::ball(origin.clone(), 2, metric));
            let flat = metric.with_vertical(None);
            areas.push(Area::ring(origin.clone(), 2, 3, flat));
        }
        for &towards in cells.iter().step_by(5) {
            areas.push(Area::cone(
                origin.clone(),
                Aim::new(towards, 3),
                ConeShape::default(),
            ));
            areas.push(Area::line(origin.clone(), Aim::new(towards, 4), 1));
            areas.push(Area::line(origin.clone(), Aim::new(towards, 2), 3));
            areas.push(Area::half_open_line(
                origin.clone(),
                Aim::new(towards, 3),
                2,
            ));
            let (point, _) = *points(grid, towards).last().unwrap();
            let metric = Metric::new(Diagonals::One).with_vertical(Some(Diagonals::Two));
            let aim = Aim::new(point, 3).measured_in(metric);
            areas.push(Area::cone(origin.clone(), aim, ConeShape::QUARTER_CIRCLE));
            areas.push(Area::line(origin.clone(), aim, 2));
        }
    }
    let ball = Area::ball(middle, 2, Metric::new(Diagonals::One));
    let cuboid = Area::cuboid(middle, (1, 0, 0));
    areas.push(ball.clone().and(cuboid.clone()));
    areas.push(ball.clone().or(cuboid.clone()));
    areas.push(ball.clone().except(cuboid.clone()));
    areas.push(
        cuboid
            .or(Area::cone(
                middle,
                Aim::new((0, 0, 0), 4),
                ConeShape::default(),
            ))
            .except(ball),
    );
    areas
}

#[test]
fn contains_and_cells_agree() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let mut seed = 2;
        let map = Dungeon::random(grid, &mut seed, 5);
        let cells = positions(grid);
        for area in areas(grid) {
            for spread in SPREADS {
                let area = area.clone().with_spread(spread);
                let expected = cells.iter().filter(|&&cell| area.contains(&map, cell));
                let expected: Vec<_> = expected.copied().collect();
                assert!(
                    area.cells(&map).eq(expected.iter().copied()),
                    "{area:?} on {grid}"
                );
                for pair in cells.windows(2).step_by(3) {
                    let touches = pair.iter().any(|cell| expected.contains(cell));
                    assert_eq!(area.touches(&map, pair.iter().copied()), touches);
                }
            }
        }
    }
    on_each_kind_of_grid!(check);
    on_each_kind_of_loop!(check);
}

#[test]
fn the_cells_of_an_area_around_a_looping_axis_are_in_order() {
    let grid = RegularGrid::new_cartesian_2d(10, 10).looping_x();
    let cells = [(0, 0), (1, 0), (9, 0), (0, 1), (1, 1), (9, 1)];
    let cells = cells.map(CellPosition::from);
    for spread in SPREADS {
        let ball = Area::ball((0, 0), 1, Metric::new(Diagonals::One));
        assert!(ball.with_spread(spread).cells(&grid).eq(cells));
    }
    // The second cell of this body comes before the first one.
    let body = Area::ball(
        AreaOrigin::body([(1, 0), (0, 0)].map(CellPosition::from)),
        0,
        Metric::new(Diagonals::One),
    );
    assert!(body
        .cells(&grid)
        .eq([(0, 0), (1, 0)].map(CellPosition::from)));
}

#[test]
fn an_area_in_sight_has_the_cells_that_see_its_origin() {
    /// On each map, one cell in this many has a pillar. The first map is full of them, and the last
    /// one is almost empty.
    const ONE_IN: [u64; 4] = [4, 8, 30, 200];

    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        let mut seed = 4;
        let metric = Metric::new(Diagonals::One);
        let cells = positions(grid);
        for one_in in ONE_IN {
            for _ in 0..15 {
                let map = Dungeon::random(grid, &mut seed, one_in);
                let origin = cells[next_random(&mut seed) as usize % cells.len()];
                let ball = Area::ball(origin, 9, metric);
                let seen = ball.clone().with_spread(Spread::InSight);
                let expected = ball.cells(grid);
                let expected: Vec<_> = expected
                    .filter(|&cell| sight::has_line_of_sight(&map, origin, cell))
                    .collect();
                assert!(seen.cells(&map).eq(expected), "{origin:?} on {grid}");

                let directions = grid.coord_system().directions();
                let side = directions[next_random(&mut seed) as usize % directions.len()];
                let mut others = directions.iter();
                let corner = others.find_map(|&other| CellPoint::corner(grid, origin, side, other));
                let Some(corner) = corner else {
                    continue;
                };
                let ball = Area::ball(corner, 9, metric);
                let seen = ball.clone().with_spread(Spread::InSight);
                let expected = ball.cells(grid);
                // This checks one cell at a time.
                let expected: Vec<_> = expected.filter(|&cell| seen.contains(&map, cell)).collect();
                assert!(seen.cells(&map).eq(expected), "{seen:?} on {grid}");
            }
        }
    }
    thread::scope(|scope| {
        scope.spawn(|| check(&RegularGrid::new_cartesian_2d(20, 20)));
        scope.spawn(|| check(&RegularGrid::new_hex_2d(20, 20)));
        scope.spawn(|| check(&RegularGrid::new_cartesian_3d(12, 7, 12)));
        scope.spawn(|| check(&RegularGrid::new_hex_3d(12, 7, 12)));
        scope.spawn(|| check(&RegularGrid::new_cartesian_2d(9, 14).looping_x()));
        scope.spawn(|| check(&RegularGrid::new_hex_2d(14, 8).looping_y().unwrap()));
    });
}

#[test]
fn an_area_that_goes_around_corners_reaches_more_cells() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        let mut seed = 3;
        let metric = Metric::new(Diagonals::One);
        let mut has_difference = [false; 2];
        for _ in 0..10 {
            let map = Dungeon::random(grid, &mut seed, 5);
            for origin in positions(grid) {
                let ball = Area::ball(origin, 3, metric);
                let [all, seen, around] = [SPREADS[0], SPREADS[1], SPREADS[2]]
                    .map(|spread| set(ball.clone().with_spread(spread).cells(&map)));
                assert!(seen.is_subset(&around) && around.is_subset(&all));
                assert_eq!(all, set(ball.cells(grid)));
                let ring = Area::ring(origin, 2, 3, metric);
                let is_in_ring = |cell: &CellPosition| metric.distance(grid, origin, *cell) >= 2;
                let around_ball = ball.clone().with_spread(Spread::AroundCorners);
                assert_eq!(
                    set(ring.with_spread(Spread::AroundCorners).cells(&map)),
                    set(around_ball.cells(&map).filter(is_in_ring))
                );
                let both = ball.or(Area::cuboid(origin, origin));
                for (spread, expected) in SPREADS.into_iter().zip([&all, &seen, &around]) {
                    let combined = both.clone().with_spread(spread);
                    assert_eq!(&set(combined.cells(&map)), expected);
                }
                has_difference[0] |= seen.len() < around.len();
                has_difference[1] |= around.len() < all.len();
            }
        }
        assert_eq!(has_difference, [true; 2]);
    }
    on_each_kind_of_grid!(check);
}

#[test]
fn a_large_area_lists_all_its_cells() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>, middle: (u32, u32, u32)) {
        let mut areas = Vec::new();
        for diagonals in DIAGONALS {
            let metric = Metric::new(diagonals);
            areas.push(Area::ball(middle, 40, metric));
            areas.push(Area::ring(middle, 1, 3, metric.with_vertical(None)));
        }
        for (x, y) in [(90, 80), (60, 80), (80, 60)] {
            areas.push(Area::line(middle, Aim::new((x, y, middle.2), 40), 20));
            areas.push(Area::half_open_line(
                middle,
                Aim::new((x, y, middle.2), 40),
                20,
            ));
            areas.push(Area::line(middle, Aim::new((x, y, middle.2), 3), 80));
            for (width, length) in [(1, 1), (2, 1), (5, 2), (1, 4)] {
                let shape = cone_shape(width, length).unwrap();
                for shape in [shape, shape.with_round_end()] {
                    areas.push(Area::cone(middle, Aim::new((x, y, middle.2), 30), shape));
                }
            }
        }
        // A side of this cone follows the columns of the hex grid, in which it covers most rows.
        for length in 70..80 {
            let (start, towards) = ((30, 10, middle.2), (43, 40, middle.2));
            areas.push(Area::cone(
                start,
                Aim::new(towards, length),
                ConeShape::default(),
            ));
        }
        for area in areas {
            let cells = positions(grid).into_iter();
            let expected: Vec<_> = cells.filter(|&cell| area.contains(grid, cell)).collect();
            assert!(area.cells(grid).eq(expected), "{area:?} on {grid}");
        }
    }
    thread::scope(|scope| {
        scope.spawn(|| check(&RegularGrid::new_cartesian_2d(121, 121), (60, 60, 0)));
        scope.spawn(|| check(&RegularGrid::new_hex_2d(121, 125), (60, 60, 0)));
        scope.spawn(|| check(&RegularGrid::new_hex_3d(9, 90, 9), (4, 40, 4)));
    });
}

#[test]
fn an_area_goes_around_a_corner_but_not_through_a_closed_room() {
    // A wall between the columns 2 and 3, with a door at the top.
    let grid = RegularGrid::new_cartesian_2d(6, 5);
    let mut is_wall = EdgeData::new(grid, false);
    for y in 0..4 {
        assert!(is_wall.set((2, y), CartesianDirection::XForward, true));
    }
    let explosion = Area::ball((2, 2), 3, Metric::new(Diagonals::One));
    let behind_wall = CellPosition::new_xy(3, 0);
    assert!(explosion.contains(&is_wall, behind_wall));
    let seen = explosion.clone().with_spread(Spread::InSight);
    assert!(!seen.contains(&is_wall, behind_wall));
    let around = explosion.with_spread(Spread::AroundCorners);
    assert!(around.contains(&is_wall, behind_wall));
    assert!(is_wall.set((2, 4), CartesianDirection::XForward, true));
    assert!(!around.contains(&is_wall, behind_wall));

    // A ring goes through its inside, but the inside is not in the ring.
    let ring = Area::ring((2, 2), 2, 3, Metric::new(Diagonals::One));
    let ring = ring.with_spread(Spread::AroundCorners);
    assert!(ring.contains(&is_wall, (0, 2).into()));
    assert!(!ring.contains(&is_wall, (1, 2).into()));
}

/// A map that counts how often an area asks about one of its cells.
struct CountingMap {
    cells: GridData<Cartesian2D, bool>,
    questions: Cell<usize>,
}

impl Obstacles for CountingMap {
    type System = Cartesian2D;

    fn grid(&self) -> &RegularGrid<Cartesian2D> {
        self.cells.grid()
    }

    fn blocks_cell(&self, cell: CellPosition) -> bool {
        self.questions.set(self.questions.get() + 1);
        self.cells.blocks_cell(cell)
    }

    fn blocks_edge(&self, cell: CellPosition, direction: CartesianDirection) -> bool {
        self.cells.blocks_edge(cell, direction)
    }
}

#[test]
fn only_a_hidden_cell_needs_a_search_around_corners() {
    let grid = RegularGrid::new_cartesian_2d(21, 21);
    let is_pillar = |cell: CellPosition| cell.x == 12 && (8..=12).contains(&cell.y);
    let map = CountingMap {
        cells: GridData::from_fn(grid.clone(), |index| {
            grid.pos_from_index(index).is_some_and(is_pillar)
        }),
        questions: Cell::new(0),
    };
    let metric = Metric::new(Diagonals::One);
    let ball = Area::ball((10, 10), 8, metric).with_spread(Spread::AroundCorners);
    let hidden = CellPosition::new_xy(14, 10);
    let visible = CellPosition::new_xy(10, 12);
    let caster = Area::ball((10, 10), 0, metric);
    let around = |area: &Area, body: &[CellPosition]| {
        map.questions.set(0);
        let is_touched = area.touches(&map, body.iter().copied());
        (is_touched, map.questions.get())
    };

    let (is_touched, one_search) = around(&ball, &[hidden]);
    assert!(is_touched);
    assert!(one_search > 200, "only {one_search} questions");
    for area in [&ball, &ball.clone().except(caster)] {
        let (is_touched, questions) = around(area, &[hidden, visible]);
        assert!(is_touched);
        assert!(questions < 50, "{questions} questions");
    }

    let in_sight = Area::ball((14, 14), 8, metric).with_spread(Spread::AroundCorners);
    let (is_touched, questions) = around(&in_sight.and(ball), &[hidden]);
    assert!(is_touched);
    assert!(questions < one_search + 50, "{questions} questions");
}

#[test]
fn cones_and_lines_have_the_right_size() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let cells = positions(grid);
        for &origin in cells.iter().step_by(3) {
            for &towards in &cells {
                for length in [1, 3] {
                    let direction = minus(C::point(towards), C::point(origin));
                    // Returns how far a cell is along the direction, and beside it.
                    let measure = |cell: CellPosition| {
                        let offset = minus(C::point(cell), C::point(origin));
                        let forward = dot(offset, direction) / dot(direction, direction).sqrt();
                        let squared_sideways = dot(offset, offset) - forward * forward;
                        (forward, squared_sideways.max(0.0).sqrt())
                    };
                    let is_in_front =
                        |forward: f64| forward > MARGIN && forward < f64::from(length) + MARGIN;
                    let cone = cells.iter().filter(|&&cell| {
                        let (forward, sideways) = measure(cell);
                        is_in_front(forward) && sideways < forward / 2.0 + 1e-6
                    });
                    assert_eq!(
                        set(
                            Area::cone(origin, Aim::new(towards, length), ConeShape::default())
                                .cells(grid)
                        ),
                        set(cone.copied()),
                        "cone from {origin} to {towards}, {length} cells long"
                    );
                    let line = cells.iter().filter(|&&cell| {
                        let (forward, sideways) = measure(cell);
                        is_in_front(forward) && sideways < 1.0 + 1e-6
                    });
                    assert_eq!(
                        set(Area::line(origin, Aim::new(towards, length), 2).cells(grid)),
                        set(line.copied()),
                        "line from {origin} to {towards}, {length} cells long"
                    );
                }
            }
        }
    }
    on_each_kind_of_grid!(check);
}

#[test]
fn a_cone_has_the_width_and_the_end_of_its_shape() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let cells = positions(grid);
        let directions = grid.coord_system().directions();
        let check_cones = |origin: &AreaOrigin, start: [f64; 3], towards: CellPosition| {
            let direction = minus(C::point(towards), start);
            for (width, length_of_width) in [(1, 1), (2, 1), (1, 3), (3, 2), (9, 1)] {
                let half_width = f64::from(width) / f64::from(length_of_width) / 2.0;
                let flat = cone_shape(width, length_of_width).unwrap();
                for (shape, is_round) in [(flat, false), (flat.with_round_end(), true)] {
                    for length in [1, 3, 4] {
                        let end = f64::from(length) + MARGIN;
                        let is_inside = |cell: CellPosition| {
                            let offset = minus(C::point(cell), start);
                            let forward = dot(offset, direction) / dot(direction, direction).sqrt();
                            let squared_distance = dot(offset, offset);
                            let sideways = (squared_distance - forward * forward).max(0.0).sqrt();
                            forward > MARGIN
                                && forward < end
                                && sideways < forward * half_width + 1e-6
                                && (!is_round || squared_distance.sqrt() < end)
                        };
                        let expected = cells.iter().copied().filter(|&cell| is_inside(cell));
                        let cone = Area::cone(origin.clone(), Aim::new(towards, length), shape);
                        assert_eq!(set(cone.cells(grid)), set(expected), "{cone:?} on {grid}");
                    }
                }
            }
        };
        let (mut corner_count, mut body_count) = (0, 0);
        for &cell in cells.iter().step_by(5) {
            let mut pairs = directions
                .iter()
                .flat_map(|&a| directions.iter().map(move |&b| (a, b)));
            let corner = pairs.find_map(|(a, b)| {
                let origin = CellPoint::corner(grid, cell, a, b)?;
                let point = corner_point::<C>(cell, grid.step(cell, a)?, grid.step(cell, b)?);
                Some((origin, point))
            });
            let other = cells[(cells.len() * 2 / 3 + cell.x as usize) % cells.len()];
            let body = AreaOrigin::body([cell, other]);
            for &towards in cells.iter().step_by(2) {
                check_cones(&cell.into(), C::point(cell), towards);
                if let Some((origin, point)) = &corner {
                    check_cones(&AreaOrigin::from(*origin), *point, towards);
                    corner_count += 1;
                }
                // The cone of a body starts at its closest cell.
                let [near, far] =
                    [cell, other].map(|cell| distance(C::point(cell), C::point(towards)));
                if (near - far).abs() > MARGIN {
                    let start = if near < far { cell } else { other };
                    check_cones(&body, C::point(start), towards);
                    body_count += 1;
                }
            }
        }
        assert!(
            corner_count > 50 && body_count > 50,
            "{corner_count}, {body_count}"
        );
    }
    on_each_kind_of_grid!(check);
}

#[test]
fn a_cone_shape_is_a_ratio_without_a_zero() {
    for (width, length) in [(0, 1), (1, 0), (0, 0)] {
        assert_eq!(cone_shape(width, length), None);
    }
    for (width, length) in [(1, 1), (7, 7), (255, 255)] {
        assert_eq!(cone_shape(width, length), Some(ConeShape::default()));
    }
    let shape = cone_shape(2, 3).unwrap();
    assert_eq!(cone_shape(168, 252), Some(shape));
    assert_ne!(cone_shape(3, 2), Some(shape));
    assert_ne!(shape.with_round_end(), shape);
    assert_eq!(cone_shape(2, 1), Some(ConeShape::RIGHT_ANGLE));
    let quarter_circle = ConeShape::RIGHT_ANGLE.with_round_end();
    assert_eq!(ConeShape::QUARTER_CIRCLE, quarter_circle);
}

/// Returns the first corner of a cell, in the order of the directions.
fn any_corner<C: CoordinateSystem>(grid: &RegularGrid<C>, cell: CellPosition) -> CellPoint {
    let directions = grid.coord_system().directions().iter();
    let mut pairs = directions
        .clone()
        .flat_map(|&a| directions.clone().map(move |&b| (a, b)));
    pairs
        .find_map(|(a, b)| CellPoint::corner(grid, cell, a, b))
        .unwrap()
}

/// A cone or a line on a looping grid is the same as on a grid without loops that repeats the map
/// three times on each axis.
#[test]
fn a_cone_on_a_looping_grid_goes_through_copies_of_the_map() {
    fn check<C: CoordinateSystem>(looping: &RegularGrid<C>, repeated: &RegularGrid<C>) {
        let (size_x, size_y) = (looping.size_x(), looping.size_y());
        let mut seed = 6;
        for _ in 0..2 {
            let is_pillar = GridData::from_fn(looping.clone(), |_| next_random(&mut seed) % 6 == 0);
            let copies = GridData::from_fn(repeated.clone(), |index| {
                let cell = repeated.pos_from_index(index).unwrap();
                *is_pillar.get((cell.x % size_x, cell.y % size_y)).unwrap()
            });
            for start in positions(looping) {
                let middle = CellPosition::new_xy(start.x + size_x, start.y + size_y);
                for (dx, dy) in [(1, 0), (1, 2), (0, 1), (-1, 2), (-1, 0), (-1, -2), (0, -1)] {
                    let towards = CellPosition::new_xy(
                        middle.x.strict_add_signed(dx),
                        middle.y.strict_add_signed(dy),
                    );
                    let first =
                        |cell: CellPosition| CellPosition::new_xy(cell.x % size_x, cell.y % size_y);
                    let areas = |grid: &RegularGrid<C>, start, towards| {
                        let triangle = cone_shape(2, 1).unwrap();
                        [
                            Area::cone(start, Aim::new(towards, 5), ConeShape::default()),
                            Area::cone(start, Aim::new(towards, 3), triangle),
                            Area::cone(start, Aim::new(towards, 4), triangle.with_round_end()),
                            Area::line(start, Aim::new(towards, 5), 1),
                            Area::line(start, Aim::new(any_corner(grid, towards), 4), 2),
                        ]
                    };
                    let expected = areas(repeated, middle, towards);
                    let areas = areas(looping, start, first(towards));
                    for (area, expected) in areas.into_iter().zip(expected) {
                        for spread in [Spread::ThroughObstacles, Spread::InSight] {
                            let expected = expected.clone().with_spread(spread).cells(&copies);
                            let mut expected = set(expected.into_iter().map(first));
                            expected.remove(&(start.x, start.y, 0));
                            let area = area.clone().with_spread(spread);
                            assert_eq!(set(area.cells(&is_pillar)), expected, "{area:?}");
                        }
                    }
                }
            }
        }
    }
    thread::scope(|scope| {
        scope.spawn(|| {
            let looping = RegularGrid::new_cartesian_2d(5, 6);
            let looping = looping.looping_x().looping_y();
            check(&looping, &RegularGrid::new_cartesian_2d(15, 18));
        });
        scope.spawn(|| {
            let looping = RegularGrid::new_hex_2d(5, 6);
            let looping = looping.looping_x().looping_y().unwrap();
            check(&looping, &RegularGrid::new_hex_2d(15, 18));
        });
    });
}

#[test]
fn a_line_goes_around_a_looping_axis_once() {
    let grid = RegularGrid::new_cartesian_2d(10, 10);
    let grid = grid.looping_x().looping_y();
    for towards in [(1, 0), (9, 0), (0, 1), (0, 9)] {
        for length in [9, 10, 11, 50] {
            let line = Area::line((0, 0), Aim::new(towards, length), 1);
            assert_eq!(line.cells(&grid).count(), 9, "{towards:?}, {length}");
        }
    }
    let count = |towards| {
        Area::line((0, 0), Aim::new(towards, 20), 1)
            .cells(&grid)
            .count()
    };
    assert_eq!(count((1, 2)), count((9, 8)));
}

#[test]
fn a_bolt_stops_at_a_pillar_on_a_looping_grid() {
    let grid = RegularGrid::new_cartesian_2d(10, 10);
    let mut is_pillar = grid.looping_x().looping_y().new_grid_data(false);
    assert!(is_pillar.set((2, 0), true));
    for spread in [Spread::InSight, Spread::AroundCorners] {
        let bolt = Area::line((0, 0), Aim::new((1, 0), 8), 1).with_spread(spread);
        let cells = [(1, 0), (2, 0)].map(Into::into);
        assert!(bolt.cells(&is_pillar).eq(cells));
    }
}

#[test]
fn a_body_reaches_further_than_its_anchor() {
    let grid = RegularGrid::new_cartesian_2d(9, 9);
    let body: Vec<_> = Area::cuboid((3, 3), (5, 5)).cells(&grid).collect();
    let aura = Area::ball(body.clone(), 1, Metric::new(Diagonals::Two));
    assert_eq!(aura.cells(&grid).count(), 9 + 4 * 3);

    // The breath starts at the cell (5, 4), which is the closest to its aim.
    let breath = Area::line(body, Aim::new((8, 4), 2), 1);
    assert!(breath.cells(&grid).eq([(6, 4), (7, 4)].map(Into::into)));
}

#[test]
fn a_corner_is_between_the_cells_around_it() {
    let grid = RegularGrid::new_cartesian_2d(8, 8);
    let (right, left) = (CartesianDirection::XForward, CartesianDirection::XBackward);
    let top = CartesianDirection::YForward;
    let corner = CellPoint::corner(&grid, (3, 3), right, top).unwrap();
    let count = |radius, diagonals| {
        let ball = Area::ball(corner, radius, Metric::new(diagonals));
        ball.cells(&grid).count()
    };
    for diagonals in DIAGONALS {
        assert_eq!(count(1, diagonals), 4, "{diagonals:?}");
    }
    assert_eq!(count(3, Diagonals::One), 36);
    assert_eq!(count(3, Diagonals::Two), 24);
    // The cells beside both ends of a diagonal, such as (6, 5), are 2.9 cells away.
    assert_eq!(count(3, Diagonals::StraightLine), 32);
    assert!(CellPoint::corner(&grid, (3, 3), right, left).is_none());
    assert!(CellPoint::corner(&grid, (3, 3), right, right).is_none());
    assert!(CellPoint::corner(&grid, (8, 3), right, top).is_none());

    // This cone is symmetric around the diagonal.
    let cone: Vec<_> = Area::cone(corner, Aim::new((6, 6), 4), ConeShape::default())
        .cells(&grid)
        .collect();
    assert!(cone.contains(&(4, 4).into()) && !cone.contains(&(3, 3).into()));
    assert!(cone
        .iter()
        .all(|cell| cone.contains(&(cell.y, cell.x).into())));

    let grid = RegularGrid::new_hex_3d(5, 2, 5);
    let cell = CellPosition::new(2, 0, 2);
    let corner = CellPoint::corner(&grid, cell, HexDirection::Side1, HexDirection::Side0).unwrap();
    let expected = [
        Some(cell),
        grid.step(cell, HexDirection::Side0),
        grid.step(cell, HexDirection::Side1),
    ];
    let metric = Metric::new(Diagonals::Two);
    let around: Vec<_> = Area::ball(corner, 1, metric).cells(&grid).collect();
    assert_eq!(set(around), set(expected.into_iter().flatten()));
    let corner = |a, b| CellPoint::corner(&grid, cell, a, b);
    assert!(corner(HexDirection::Side0, HexDirection::Side2).is_none());
    assert!(corner(HexDirection::Side0, HexDirection::Up).is_none());
}

/// Returns the corner of a cell between two neighbours.
fn corner_point<C: World>(cell: CellPosition, a: CellPosition, b: CellPosition) -> [f64; 3] {
    // The corner of a hex is the middle of three centres, and the corner of a square is the middle
    // of two that are opposite.
    let (centre, a, b) = (C::point(cell), C::point(a), C::point(b));
    let is_hex = (distance(a, b) - 1.0).abs() < MARGIN;
    let parts = if is_hex { 3.0 } else { 2.0 };
    [0, 1, 2].map(|i| centre[i] + (a[i] + b[i] - 2.0 * centre[i]) / parts)
}

#[test]
fn a_corner_and_a_side_see_like_a_point() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let cells = positions(grid);
        let mut seed = 4;
        for _ in 0..25 {
            let mut random = |count: usize| next_random(&mut seed) as usize % count;
            let cell = cells[random(cells.len())];
            let pillar = cells[random(cells.len())];
            let mut is_pillar = grid.new_grid_data(false);
            assert!(is_pillar.set(pillar, true));
            let points = points(grid, cell);
            assert!(points.len() > 1);
            for (origin, point) in points {
                let everywhere = Area::ball(origin, 100, Metric::new(Diagonals::One));
                let everywhere = everywhere.with_spread(Spread::InSight);
                let seen = set(everywhere.cells(&is_pillar));
                for &to in &cells {
                    let (_, alone) = sampled_line::<C>(&cells, point, C::point(to));
                    let is_start = origin == cell.into() && pillar == cell;
                    let blocks = pillar != to
                        && !is_start
                        && alone.contains(&(pillar.x, pillar.y, pillar.z));
                    let message = || format!("{origin:?} to {to}, with a pillar at {pillar}");
                    assert_eq!(
                        everywhere.contains(&is_pillar, to),
                        !blocks,
                        "{}",
                        message()
                    );
                    assert_eq!(seen.contains(&(to.x, to.y, to.z)), !blocks, "{}", message());
                }
            }
        }
    }
    on_each_kind_of_grid!(check);
}

/// A side can be given from each of its two cells.
#[test]
fn a_side_sees_the_same_from_both_cells() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        let metric = Metric::new(Diagonals::Two);
        let mut seed = 7;
        for _ in 0..20 {
            let map = Dungeon::random(grid, &mut seed, 5);
            for cell in positions(grid) {
                for &side in grid.coord_system().directions() {
                    let Some(next) = grid.step(cell, side) else {
                        continue;
                    };
                    let names = [(cell, side), (next, side.opposite())];
                    let [a, b] = names.map(|(cell, side)| {
                        let side = CellPoint::side(grid, cell, side).unwrap();
                        let area = Area::ball(side, 9, metric).with_spread(Spread::InSight);
                        set(area.cells(&map))
                    });
                    assert_eq!(a, b, "{cell} and {next}");
                }
            }
        }
    }
    check(&RegularGrid::new_cartesian_2d(5, 6).looping_x());
    check(&RegularGrid::new_hex_2d(5, 6).looping_x());
}

#[test]
fn a_side_is_between_its_two_cells() {
    use CartesianDirection::{XForward, YForward, ZForward};

    let grid = RegularGrid::new_cartesian_2d(8, 8);
    let side = CellPoint::side(&grid, (3, 3), XForward).unwrap();
    for diagonals in DIAGONALS {
        let ball = Area::ball(side, 1, Metric::new(diagonals));
        let count = if diagonals == Diagonals::One || diagonals == Diagonals::Alternating {
            6
        } else {
            2
        };
        assert_eq!(ball.cells(&grid).count(), count, "{diagonals:?}");
    }
    assert_eq!(CellPoint::side(&grid, (8, 3), XForward), None);

    let grid = RegularGrid::new_cartesian_3d(3, 3, 3);
    assert!(CellPoint::side(&grid, (1, 1, 1), ZForward).is_some());
    // The top of a cell.
    assert_eq!(CellPoint::side(&grid, (1, 1, 1), YForward), None);

    let grid = RegularGrid::new_hex_3d(5, 2, 5);
    let cell = CellPosition::new(2, 0, 2);
    for &side in Hex2D.directions() {
        let point = CellPoint::side(&grid, cell, side).unwrap();
        let both = [cell, grid.step(cell, side).unwrap()];
        for diagonals in DIAGONALS {
            let metric = Metric::new(diagonals).with_vertical(Some(Diagonals::Two));
            let around = Area::ball(point, 1, metric).cells(&grid);
            let around: Vec<_> = around.filter(|cell| both.contains(cell)).collect();
            assert_eq!(set(around), set(both), "{side:?}, {diagonals:?}");
        }
    }
    assert_eq!(CellPoint::side(&grid, cell, HexDirection::Up), None);

    let centre = CellPoint::centre((1, 2));
    assert_eq!(AreaOrigin::from(centre), AreaOrigin::from((1, 2)));
    assert_eq!(AreaOrigin::from(side), AreaOrigin::point(side));
}

/// The numbers that a tabletop game needs on a square grid.
#[test]
fn beams_have_the_sizes_of_a_tabletop_game() {
    use CartesianDirection::{XForward, YForward};

    let grid = RegularGrid::new_cartesian_2d(40, 40);
    let count = |area: &Area| area.cells(&grid).count();
    let corner = |x, y| CellPoint::corner(&grid, (x, y), XForward, YForward).unwrap();
    let top = |x, y| CellPoint::side(&grid, (x, y), YForward).unwrap();
    let cone = |from: AreaOrigin, aim| Area::cone(from, aim, ConeShape::default());

    // A cone from a corner to another one does not lean.
    let straight = cone(corner(10, 10).into(), Aim::new(corner(20, 10), 3));
    let expected = [(12, 10), (13, 10), (12, 11), (13, 11)].map(Into::into);
    assert!(straight.cells(&grid).eq(expected));
    // A short line adds the cells that touch the corner and are in front of it.
    for towards in positions(&grid) {
        for (aim, shift) in [
            (Aim::new(towards, 1), 0),
            (Aim::new(corner(towards.x, towards.y), 1), 1),
        ] {
            let beside = Area::line(corner(10, 10), aim, 2);
            let forward = |cell: (i32, i32)| {
                let (x, y) = (
                    2 * towards.x as i32 + shift - 21,
                    2 * towards.y as i32 + shift - 21,
                );
                (2 * cell.0 - 21) * x + (2 * cell.1 - 21) * y
            };
            let around = [(10, 10), (11, 10), (10, 11), (11, 11)];
            let in_front = around.into_iter().filter(|&cell| forward(cell) > 0);
            let in_front = in_front.map(|(x, y)| CellPosition::from((x as u32, y as u32)));
            assert!(beside.cells(&grid).eq(in_front), "{aim:?}");
        }
    }
    let beside = Area::line(corner(10, 10), Aim::new(corner(20, 10), 1), 2);
    assert_eq!(count(&straight.or(beside)), 6);

    // From the centre of a cell, both edges of a line with an even width count.
    for (width, from_centre, from_side) in [(1, 6, 12), (2, 18, 12), (3, 18, 24), (4, 30, 24)] {
        let line = Area::line((10, 10), Aim::new((20, 10), 6), width);
        assert_eq!(count(&line), from_centre, "{width}");
        let line = Area::line(top(10, 10), Aim::new(top(20, 10), 6), width);
        assert_eq!(count(&line), from_side, "{width}");
    }
    let line = Area::line(corner(10, 10), Aim::new(corner(30, 10), 12), 2);
    assert_eq!(count(&line), 24);

    // The length follows the metric along a diagonal, and does not change along a row.
    for (diagonals, line_size, cone_size) in [
        (Diagonals::One, 6, 42),
        (Diagonals::Alternating, 4, 20),
        (Diagonals::Two, 3, 11),
        (Diagonals::StraightLine, 4, 20),
    ] {
        let aim = |x, y| Aim::new((x, y), 6).measured_in(Metric::new(diagonals));
        let line = |aim| count(&Area::line((10, 10), aim, 1));
        assert_eq!(line(aim(20, 20)), line_size, "{diagonals:?}");
        assert_eq!(count(&cone((10, 10).into(), aim(20, 20))), cone_size);
        assert_eq!(line(aim(20, 10)), 6, "{diagonals:?}");
        assert_eq!(count(&cone((10, 10).into(), aim(20, 10))), 24);
    }

    // On a diagonal, a line from a side has two rows of cells.
    let diagonal = Aim::new(top(20, 20), 6);
    let line = |aim| count(&Area::line(top(10, 10), aim, 2));
    assert_eq!(line(diagonal), 8);
    assert_eq!(line(diagonal.measured_in(Metric::new(Diagonals::One))), 12);

    // A body of 2 x 2 cells breathes straight out of its side.
    let body = Area::cuboid((9, 10), (10, 11));
    let breath = cone(top(10, 10).into(), Aim::new(top(20, 10), 6));
    assert_eq!(count(&breath), 24);
    assert_eq!(count(&breath.and(body)), 0);
}

#[test]
fn a_line_between_two_rows_of_hexes_covers_both() {
    let grid = RegularGrid::new_hex_2d(20, 20);
    let size = |line: Area| {
        let cells = line.cells(&grid);
        let rows: BTreeSet<u32> = cells.map(|cell| cell.y).collect();
        (line.cells(&grid).count(), rows.len())
    };
    let centre = Area::line((5, 10), Aim::new((15, 10), 6), 2);
    assert_eq!(size(centre), (18, 3));
    for direction in [HexDirection::Side1, HexDirection::Side4] {
        let side = |x| CellPoint::side(&grid, (x, 10), direction).unwrap();
        let line = Area::line(side(5), Aim::new(side(15), 6), 2);
        assert_eq!(size(line), (12, 2));
    }

    // A corner is closer to one of the two rows.
    let corner = |x| {
        let (right, above) = (HexDirection::Side0, HexDirection::Side1);
        CellPoint::corner(&grid, (x, 10), right, above).unwrap()
    };
    for (width, from_centre, from_side, from_corner) in
        [(1, 1, 2, 1), (2, 3, 2, 2), (3, 3, 4, 4), (4, 5, 4, 4)]
    {
        let side = |x| CellPoint::side(&grid, (x, 10), HexDirection::Side1).unwrap();
        let rows =
            |start: CellPoint, end: CellPoint| size(Area::line(start, Aim::new(end, 6), width)).1;
        assert_eq!(
            rows((5, 10).into(), (15, 10).into()),
            from_centre,
            "{width}"
        );
        assert_eq!(rows(side(5), side(15)), from_side, "{width}");
        assert_eq!(rows(corner(5), corner(15)), from_corner, "{width}");
    }
}

#[test]
fn a_short_line_fills_the_start_of_a_cone_from_the_side_of_a_hex() {
    let grid = RegularGrid::new_hex_2d(12, 9);
    let side = |x| CellPoint::side(&grid, (x, 4), HexDirection::Side1).unwrap();
    let cone = Area::cone(side(1), Aim::new(side(8), 6), ConeShape::default());
    let line = Area::line(side(1), Aim::new(side(8), 1), 2);
    let start = [(2, 4), (1, 5)].map(CellPosition::from);
    assert!(start.iter().all(|&cell| !cone.contains(&grid, cell)));
    assert!(line.cells(&grid).eq(start));
    assert_eq!(cone.or(line).cells(&grid).count(), 20 + 2);

    // From a side between two cells of a row, the cone has the cell at its start.
    let right = |x| CellPoint::side(&grid, (x, 4), HexDirection::Side0).unwrap();
    let cone = Area::cone(right(1), Aim::new(right(8), 6), ConeShape::default());
    assert!(cone.contains(&grid, (2, 4).into()));

    let count = |diagonals| {
        let ball = Area::ball(side(4), 1, Metric::new(diagonals));
        ball.cells(&grid).count()
    };
    assert_eq!(count(Diagonals::Two), 2);
    assert_eq!(count(Diagonals::StraightLine), 4);
}

/// The last row of hexes has gaps between its upper corners, which are outside the grid.
#[test]
fn a_line_of_sight_stops_where_it_leaves_a_hex_grid() {
    let grid = RegularGrid::new_hex_2d(10, 8);
    let all = Metric::new(Diagonals::Two);
    let hidden = |start: CellPoint| {
        let ball = Area::ball(start, 99, all);
        let in_sight = ball.clone().with_spread(Spread::InSight);
        set(ball.except(in_sight).cells(&grid))
    };
    let edge = CellPoint::side(&grid, (6, 7), HexDirection::Side1).unwrap();
    let expected = [0, 1, 2, 3, 8, 9].map(|x| CellPosition::from((x, 7)));
    assert_eq!(hidden(edge), set(expected));
    let inside = CellPoint::side(&grid, (6, 3), HexDirection::Side1).unwrap();
    assert_eq!(hidden(inside), set([]));
}

/// Compares the edge of narrow and wide cones with whole numbers that cannot overflow. The units
/// are half a cell along a row, half of the square root of 3 along a column, and half a layer.
#[test]
fn cones_are_exact_on_the_largest_hex_grid() {
    let size = MAX_EXACT_AXIS;
    let grid = RegularGrid::new_hex_3d(size, size, size);
    let way = |x: u32, y: u32, z: u32| [2 * x + z % 2, 2 * y, z].map(i128::from);
    let dot = |a: [i128; 3], b: [i128; 3]| a[0] * b[0] + a[1] * b[1] + 3 * a[2] * b[2];
    let end = size - 1;
    for target in [
        (end, end, end),
        (end, end - 1, end - 2),
        (end, end / 3, end),
    ] {
        let direction = way(target.0, target.1, target.2);
        for (width, length) in [(1, 255), (1, 1), (2, 1)] {
            let aim = Aim::new(target, u32::MAX);
            let cone = Area::cone((0, 0, 0), aim, cone_shape(width, length).unwrap());
            let is_inside = |x, y, z| {
                let way = way(x, y, z);
                let forward = dot(way, direction);
                let aside = dot(way, way) * dot(direction, direction) - forward * forward;
                let (width, length) = (i128::from(width), i128::from(length));
                4 * length * length * aside <= width * width * forward * forward
            };
            let rows = (0..50).map(|i| (target.1 - 7 * i, target.2 - 3 * i));
            for (y, z) in rows {
                // The cell at the end of the row is inside, and the first ones are outside.
                let (mut outside, mut inside) = (0, end);
                if is_inside(outside, y, z) || !is_inside(inside, y, z) {
                    continue;
                }
                while inside - outside > 1 {
                    let middle = outside.midpoint(inside);
                    if is_inside(middle, y, z) {
                        inside = middle;
                    } else {
                        outside = middle;
                    }
                }
                let (inside, outside) = ((inside, y, z), (outside, y, z));
                assert!(
                    cone.contains(&grid, inside.into()),
                    "{inside:?} in {cone:?}"
                );
                assert!(
                    !cone.contains(&grid, outside.into()),
                    "{outside:?} in {cone:?}"
                );
            }
        }
    }
}

/// The docs of [`Area::cone`] use this to add the cells beside a corner.
#[test]
fn a_short_line_has_the_cells_around_a_corner_that_are_in_front() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let touching = Metric::new(Diagonals::Two);
        for start in positions(grid).into_iter().step_by(3) {
            for (from, corner) in points(grid, start) {
                if from == start.into() {
                    continue;
                }
                let distances = positions(grid).into_iter();
                let distances = distances.map(|cell| (cell, distance(C::point(cell), corner)));
                let distances: Vec<_> = distances.collect();
                let closest = distances.iter().map(|(_, it)| *it).fold(f64::MAX, f64::min);
                for end in positions(grid) {
                    for (towards, end) in points(grid, end) {
                        let direction = minus(end, corner);
                        let in_front = distances.iter().filter(|(cell, distance)| {
                            let forward = dot(minus(C::point(*cell), corner), direction);
                            *distance < closest + MARGIN && forward > MARGIN
                        });
                        let in_front = set(in_front.map(|(cell, _)| *cell));
                        let beside = Area::line(from, Aim::new(towards, 1), 2)
                            .and(Area::ball(from, 1, touching));
                        assert_eq!(set(beside.cells(grid)), in_front, "{from:?} to {towards:?}");
                    }
                }
            }
        }
    }
    on_each_kind_of_grid!(check);
}

#[test]
fn a_half_open_line_leaves_out_one_of_its_edges() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let cells = positions(grid);
        let mut seed = 9;
        let mut edges = [0, 0];
        for _ in 0..1000 {
            let mut random_point = || {
                let cell = cells[next_random(&mut seed) as usize % cells.len()];
                let points = points(grid, cell);
                points[next_random(&mut seed) as usize % points.len()]
            };
            let ((from, start), (towards, end)) = (random_point(), random_point());
            let direction = minus(end, start);
            let straight = dot(direction, direction).sqrt();
            for width in 1..=4 {
                let aim = Aim::new(towards, 3);
                let line = Area::line(from, aim, width);
                let mut expected = Vec::new();
                for cell in line.cells(grid) {
                    let offset = minus(C::point(cell), start);
                    let forward = dot(offset, direction) / (straight * straight);
                    let sideways = minus(offset, direction.map(|it| it * forward));
                    let distance = dot(sideways, sideways).sqrt();
                    if distance < f64::from(width) / 2.0 - 1e-6 {
                        expected.push(cell);
                        continue;
                    }
                    let ([column, row], layer) = C::split(sideways);
                    let mut sides = [row, column, layer].into_iter();
                    let is_kept = sides.find(|side| side.abs() > 1e-6).unwrap() > 0.0;
                    edges[usize::from(is_kept)] += 1;
                    if is_kept {
                        expected.push(cell);
                    }
                }
                let half_open = Area::half_open_line(from, aim, width);
                let message = format!("{from:?} to {aim:?}, {width} wide");
                assert_eq!(set(half_open.cells(grid)), set(expected), "{message}");
            }
        }
        assert!(edges[0] > 100 && edges[1] > 100, "{edges:?}");
    }
    on_each_kind_of_grid!(check);
}

#[test]
fn a_half_open_line_has_the_same_shape_along_rows_and_columns() {
    use CartesianDirection::{XForward, ZForward};

    let grid = RegularGrid::new_cartesian_3d(25, 13, 25);
    let side = |cell, side| CellPoint::side(&grid, cell, side).unwrap();
    let along_row = [(5, 6, 12), (20, 6, 12)];
    let along_column = [(12, 6, 5), (12, 6, 20)];
    for (row_line, column_line) in [
        (
            along_row.map(CellPoint::centre),
            along_column.map(CellPoint::centre),
        ),
        (
            along_row.map(|cell| side(cell, ZForward)),
            along_column.map(|cell| side(cell, XForward)),
        ),
    ] {
        for width in 0..=12 {
            let line = |[start, end]: [CellPoint; 2]| {
                Area::half_open_line(start, Aim::new(end, 6), width).cells(&grid)
            };
            let turned = line(column_line).map(|cell| CellPosition::new(cell.z, cell.y, cell.x));
            assert_eq!(set(line(row_line)), set(turned), "{width}");
        }
    }
}

#[test]
fn a_half_open_line_has_its_exact_width_on_a_square_grid() {
    use CartesianDirection::{XForward, YForward};

    let grid = RegularGrid::new_cartesian_2d(21, 21);
    let centre = |x, y| CellPoint::centre((x, y));
    let top = |x, y| CellPoint::side(&grid, (x, y), YForward).unwrap();
    let corner = |x, y| CellPoint::corner(&grid, (x, y), XForward, YForward).unwrap();
    let points: [&dyn Fn(u32, u32) -> CellPoint; 3] = [&centre, &top, &corner];
    for point in points {
        let start = point(10, 10);
        for width in 1..=5 {
            let line = |towards| {
                let aim = Aim::new(towards, 6);
                set(Area::half_open_line(start, aim, width).cells(&grid))
            };
            let message = format!("{start:?}, {width} wide");
            let rows = |line: CellSet| -> BTreeSet<u32> { line.iter().map(|it| it.1).collect() };
            let columns = |line: CellSet| -> BTreeSet<u32> { line.iter().map(|it| it.0).collect() };
            let (right, left) = (line(point(18, 10)), line(point(2, 10)));
            assert_eq!(right.len(), 6 * width as usize, "{message}");
            assert_eq!(rows(right), rows(left), "{message}");
            let (up, down) = (line(point(10, 18)), line(point(10, 2)));
            assert_eq!(up.len(), 6 * width as usize, "{message}");
            assert_eq!(columns(up), columns(down), "{message}");
        }
    }
}

/// From the centre of a cell, a target at the exact length of a slanted line is in it. From a side,
/// the line stops before.
#[test]
fn a_slanted_line_counts_its_length_from_its_start() {
    let grid = RegularGrid::new_cartesian_2d(21, 21);
    let top = |x, y| CellPoint::side(&grid, (x, y), CartesianDirection::YForward).unwrap();
    let aim = |target| Aim::new(target, 6).measured_in(Metric::new(Diagonals::One));
    let target = CellPosition::new_xy(16, 6);
    let from_centre = Area::half_open_line((10, 10), aim(target.into()), 2);
    assert!(from_centre.contains(&grid, target));
    let from_side = Area::half_open_line(top(10, 10), aim(top(16, 6)), 2);
    assert!(!from_side.contains(&grid, target));
}

#[test]
fn a_half_open_line_covers_two_rows_of_hexes_from_a_side() {
    let grid = RegularGrid::new_hex_2d(20, 20);
    let line = Area::half_open_line((5, 10), Aim::new((15, 10), 6), 2);
    assert_eq!(line.cells(&grid).count(), 18);
    let side = |x| CellPoint::side(&grid, (x, 10), HexDirection::Side1).unwrap();
    let line = Area::half_open_line(side(5), Aim::new(side(15), 6), 2);
    assert_eq!(line.cells(&grid).count(), 12);
}

#[test]
fn a_length_is_counted_in_its_metric() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let cells = positions(grid);
        let mut seed = 8;
        let verticals = DIAGONALS.map(Some).into_iter().chain([None]);
        let metrics: Vec<Metric> = verticals
            .flat_map(|vertical| DIAGONALS.map(|it| Metric::new(it).with_vertical(vertical)))
            .collect();
        for _ in 0..60 {
            let mut random_point = || {
                let cell = cells[next_random(&mut seed) as usize % cells.len()];
                let points = points(grid, cell);
                points[next_random(&mut seed) as usize % points.len()]
            };
            let ((from, start), (towards, end)) = (random_point(), random_point());
            let direction = minus(end, start);
            let straight = dot(direction, direction).sqrt();
            let (on_layer, height) = C::split(direction);
            for &metric in &metrics {
                let counted = C::length_on_layer(metric.diagonals, on_layer);
                let counted = match metric.vertical {
                    Some(vertical) => combine(vertical, counted, height.abs()),
                    None => counted,
                };
                for length in [1, 2, 3] {
                    // The length of the beam in a straight line.
                    let straight_length = f64::from(length) * straight / counted;
                    let aim = Aim::new(towards, length).measured_in(metric);
                    let find = |is_in: &dyn Fn(f64, f64, f64) -> bool| {
                        let cells = cells.iter().copied().filter(|&cell| {
                            let offset = minus(C::point(cell), start);
                            let forward = dot(offset, direction) / straight;
                            let squared = dot(offset, offset);
                            let sideways = (squared - forward * forward).max(0.0).sqrt();
                            forward > MARGIN
                                && forward < straight_length + 1e-7
                                && is_in(forward, sideways, squared.sqrt())
                        });
                        set(cells)
                    };
                    let message = || format!("{from:?} to {aim:?} on {grid}");
                    let flat = Area::cone(from, aim, ConeShape::RIGHT_ANGLE);
                    let expected = find(&|forward, sideways, _| sideways < forward + 1e-6);
                    assert_eq!(set(flat.cells(grid)), expected, "{}", message());
                    let round = Area::cone(from, aim, ConeShape::QUARTER_CIRCLE);
                    let expected = find(&|forward, sideways, distance| {
                        sideways < forward + 1e-6 && distance < straight_length + 1e-7
                    });
                    assert_eq!(set(round.cells(grid)), expected, "{}", message());
                    let line = Area::line(from, aim, 2);
                    let expected = find(&|_, sideways, _| sideways < 1.0 + 1e-6);
                    assert_eq!(set(line.cells(grid)), expected, "{}", message());
                }
            }
        }
    }
    on_each_kind_of_grid!(check);
}

/// These areas are empty, so finding their cells does not go through the grid, which would not end.
#[test]
fn a_beam_without_a_direction_or_a_length_is_empty() {
    let size = i32::MAX as u32;
    let grid = RegularGrid::new_cartesian_3d(size, 20, size);
    let start = CellPosition::new(5, 0, 5);
    let above = CellPosition::new(5, 9, 5);
    let body = AreaOrigin::body([start, (6, 0, 5).into()]);
    for diagonals in DIAGONALS {
        for vertical in [None, Some(diagonals)] {
            let metric = Metric::new(diagonals).with_vertical(vertical);
            for (towards, length) in [(start, 6), (above, 0)] {
                let aim = Aim::new(towards, length).measured_in(metric);
                for origin in [start.into(), body.clone()] {
                    let cone = Area::cone(origin.clone(), aim, ConeShape::default());
                    for area in [cone, Area::line(origin, aim, 3)] {
                        for spread in SPREADS {
                            let area = area.clone().with_spread(spread);
                            assert_eq!(area.cells(&grid).next(), None, "{area:?}");
                            assert!(!area.contains(&grid, above));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_start_of_a_beam_does_not_depend_on_the_order_of_the_body() {
    let grid = RegularGrid::new_cartesian_2d(12, 12);
    let square: Vec<CellPosition> = Area::cuboid((4, 4), (5, 5)).cells(&grid).collect();
    let l_shape: Vec<CellPosition> = [(4, 4), (5, 4), (4, 5)].map(Into::into).to_vec();
    let targets = positions(&grid)
        .into_iter()
        .flat_map(|cell| [(cell, &square), (cell, &l_shape)]);
    for (cell, body) in targets {
        let reversed: Vec<_> = body.iter().rev().copied().collect();
        for (towards, _) in points(&grid, cell) {
            let breath = |body: &[CellPosition]| {
                let body = AreaOrigin::body(body.iter().copied());
                set(Area::cone(body, Aim::new(towards, 4), ConeShape::default()).cells(&grid))
            };
            assert_eq!(breath(body), breath(&reversed), "{towards:?}");
        }
    }
}

#[test]
fn extreme_values_do_not_overflow() {
    let grid = RegularGrid::new_cartesian_2d(i32::MAX as u32, 2);
    let (start, end) = (
        CellPosition::new_xy(0, 0),
        CellPosition::new_xy(i32::MAX as u32 - 1, 1),
    );
    for diagonals in DIAGONALS {
        let metric = Metric::new(diagonals);
        assert!(metric.distance(&grid, start, end) >= i32::MAX as u32 - 1);
        assert!(Area::ball(start, u32::MAX, metric).contains(&grid, end));
    }
    assert!(!Area::cone(start, Aim::new(end, 1), ConeShape::default()).contains(&grid, start));
    let _ = Area::cone(start, Aim::new(end, u32::MAX), ConeShape::default()).contains(&grid, end);
    let widest = cone_shape(255, 1).unwrap();
    for shape in [widest, widest.with_round_end()] {
        let _ = Area::cone(start, Aim::new(end, u32::MAX), shape).contains(&grid, end);
    }
    let _ = Area::line(start, Aim::new(end, u32::MAX), u32::MAX).contains(&grid, end);
    for width in [0, 1, u32::MAX] {
        let _ = Area::half_open_line(start, Aim::new(end, u32::MAX), width).contains(&grid, end);
    }
    for diagonals in DIAGONALS {
        for vertical in [None, Some(Diagonals::Two), Some(Diagonals::StraightLine)] {
            let metric = Metric::new(diagonals).with_vertical(vertical);
            let aim = Aim::new(end, u32::MAX).measured_in(metric);
            let _ = Area::cone(start, aim, ConeShape::QUARTER_CIRCLE).contains(&grid, end);
            // This cell is the last one of a diagonal.
            let size = MAX_EXACT_AXIS;
            let grid = RegularGrid::new_cartesian_2d(size, size);
            let corner = (size - 1, size - 1);
            let reaches = |length| {
                let aim = Aim::new(corner, length).measured_in(metric);
                let line = Area::line((0, 0), aim, 1).contains(&grid, corner.into());
                let cone = Area::cone((0, 0), aim, ConeShape::QUARTER_CIRCLE);
                assert_eq!(cone.contains(&grid, corner.into()), line);
                line
            };
            let steps = size - 1;
            let length = match diagonals {
                Diagonals::One => steps,
                Diagonals::Alternating => steps + steps.div_ceil(2),
                Diagonals::Two => 2 * steps,
                Diagonals::StraightLine => metric.distance(&grid, (0, 0).into(), corner.into()),
            };
            assert!(reaches(length) && reaches(u32::MAX), "{metric:?}");
            assert!(!reaches(length - 1), "{metric:?}");
        }
    }

    // The side of this cone is at 253 rows for 763 columns.
    let size = MAX_EXACT_AXIS;
    let end = size - 1;
    let shape = cone_shape(255, 254).unwrap();
    let cone = Area::cone((0, 0), Aim::new((end, end), u32::MAX), shape);
    let row = (u64::from(end) * 253 / 763) as u32;
    let grid = RegularGrid::new_cartesian_2d(size, size);
    assert!(cone.contains(&grid, (end, row + 1).into()));
    assert!(!cone.contains(&grid, (end, row).into()));

    // Each row of hexes is higher than the last one by half of the square root of 3.
    let grid = RegularGrid::new_hex_2d(size, size);
    let row = size - 2;
    let side = (3 * u64::from(row).pow(2) / 4).isqrt() as u32;
    let cone = Area::cone((0, 0), Aim::new((end, 0), u32::MAX), ConeShape::RIGHT_ANGLE);
    assert!(cone.contains(&grid, (side + 1, row).into()));
    assert!(!cone.contains(&grid, (side, row).into()));
    // This cell is in the direction of a side of the first hex.
    let last = (row / 2, row);
    let reaches = |length| {
        let line = Area::line((0, 0), Aim::new(last, length), 1);
        line.contains(&grid, last.into())
    };
    assert!(reaches(row) && !reaches(row - 1));

    let grid = RegularGrid::new_hex_2d(4, 4).looping_x();
    let all = Area::ball((1, 1), u32::MAX, Metric::new(Diagonals::StraightLine));
    assert_eq!(all.cells(&grid).count(), 16);
    let all = Area::cuboid((0, 0, 0), (u32::MAX, u32::MAX, u32::MAX));
    assert_eq!(all.cells(&grid).count(), 16);
    let line = Area::line((0, 0), Aim::new((2, 0), u32::MAX), u32::MAX);
    assert!(line.contains(&grid, (2, 0).into()));
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    let metric = Metric::new(Diagonals::Alternating).with_vertical(None);
    let ring = Area::ring((1, 2), 0, 3, metric).with_spread(Spread::InSight);
    let quarter_circle = cone_shape(2, 1).unwrap().with_round_end();
    let (right, top) = (CartesianDirection::XForward, CartesianDirection::YForward);
    let grid = RegularGrid::new_cartesian_2d(5, 5);
    let corner = CellPoint::corner(&grid, (1, 2), right, top).unwrap();
    let diagonal_steps = Aim::new((3, 4), 5).measured_in(Metric::new(Diagonals::One));
    let area = ring
        .and(Area::cone((1, 2), Aim::new((3, 4), 5), quarter_circle))
        .or(Area::line(corner, diagonal_steps, 6))
        .or(Area::half_open_line((1, 2), Aim::new((3, 4), 5), 2))
        .except(Area::cuboid((1, 2), (3, 4)));
    let json = concat!(
        r#"{"kind":{"All":{"included":[{"kind":{"Any":[{"kind":{"All":{"included":["#,
        r#"{"kind":{"FromOrigin":{"origin":{"kind":{"Body":[{"x":1,"y":2,"z":0}]}},"#,
        r#""shape":{"Ring":{"min":0,"max":3,"#,
        r#""metric":{"diagonals":"Alternating","vertical":null}}},"spread":"InSight"}}},"#,
        r#"{"kind":{"FromOrigin":{"origin":{"kind":{"Body":[{"x":1,"y":2,"z":0}]}},"#,
        r#""shape":{"Cone":{"aim":{"towards":{"cell":{"x":3,"y":4,"z":0},"#,
        r#""offset":{"x":0,"y":0,"up":0}},"length":5,"#,
        r#""metric":{"diagonals":"StraightLine","vertical":"StraightLine"}},"#,
        r#""shape":{"width":2,"length":1,"end":"Round"}}},"#,
        r#""spread":"ThroughObstacles"}}}],"excluded":[]}}},"#,
        r#"{"kind":{"FromOrigin":{"origin":{"kind":{"Point":{"cell":{"x":1,"y":2,"z":0},"#,
        r#""offset":{"x":1,"y":1,"up":0}}}},"#,
        r#""shape":{"Line":{"aim":{"towards":{"cell":{"x":3,"y":4,"z":0},"#,
        r#""offset":{"x":0,"y":0,"up":0}},"length":5,"#,
        r#""metric":{"diagonals":"One","vertical":"One"}},"#,
        r#""width":6,"edges":"Closed"}},"spread":"ThroughObstacles"}}},"#,
        r#"{"kind":{"FromOrigin":{"origin":{"kind":{"Body":[{"x":1,"y":2,"z":0}]}},"#,
        r#""shape":{"Line":{"aim":{"towards":{"cell":{"x":3,"y":4,"z":0},"#,
        r#""offset":{"x":0,"y":0,"up":0}},"length":5,"#,
        r#""metric":{"diagonals":"StraightLine","vertical":"StraightLine"}},"#,
        r#""width":2,"edges":"HalfOpen"}},"spread":"ThroughObstacles"}}}]}}],"#,
        r#""excluded":[{"kind":{"Cuboid":{"min":{"x":1,"y":2,"z":0},"max":{"x":3,"y":4,"z":0}}}}]}}}"#,
    );
    assert_eq!(serde_json::to_string(&area).unwrap(), json);
    assert_eq!(serde_json::from_str::<Area>(json).unwrap(), area);

    let spreads = r#"["ThroughObstacles","InSight","AroundCorners"]"#;
    assert_eq!(serde_json::to_string(&SPREADS).unwrap(), spreads);
    let diagonals = r#"["One","Alternating","Two","StraightLine"]"#;
    assert_eq!(serde_json::to_string(&DIAGONALS).unwrap(), diagonals);
}

#[cfg(feature = "serde")]
#[test]
fn reading_a_cone_checks_its_shape() {
    let aim = serde_json::to_string(&Aim::new((3, 4), 5)).unwrap();
    let read = |shape: &str| {
        let json = format!(
            r#"{{"kind":{{"FromOrigin":{{"origin":{{"kind":{{"Body":[{{"x":1,"y":2,"z":0}}]}}}},
            "shape":{{"Cone":{{"aim":{aim}{shape}}}}},
            "spread":"ThroughObstacles"}}}}}}"#
        );
        serde_json::from_str::<Area>(&json)
    };
    let cone = |shape| Area::cone((1, 2), Aim::new((3, 4), 5), shape);
    let shape = cone_shape(2, 1).unwrap();
    let equal_shape = r#","shape":{"width":4,"length":2,"end":"Flat"}"#;
    assert_eq!(read(equal_shape).unwrap(), cone(shape));
    for numbers in [r#""width":0,"length":1"#, r#""width":1,"length":0"#] {
        let error = read(&format!(r#","shape":{{{numbers},"end":"Flat"}}"#)).unwrap_err();
        assert!(error.to_string().contains("cannot be 0"), "{error}");
    }
}

/// The name of a struct is part of some formats, such as RON.
#[cfg(feature = "serde")]
#[test]
fn a_cone_shape_is_read_under_its_own_name() {
    use serde::de::value::Error;
    use serde::de::{Deserialize, Deserializer, Error as _, Visitor};

    /// Fails with the name of the struct that it has to read.
    struct NameReader;

    impl<'de> Deserializer<'de> for NameReader {
        type Error = Error;

        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
            Err(Error::custom("not a struct"))
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            name: &'static str,
            _: &'static [&'static str],
            _: V,
        ) -> Result<V::Value, Error> {
            Err(Error::custom(name))
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
            option unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier
            ignored_any
        }
    }

    let error = ConeShape::deserialize(NameReader).unwrap_err();
    assert_eq!(error.to_string(), "ConeShape");
}

#[cfg(feature = "serde")]
#[test]
fn a_long_combination_is_read_back_from_json() {
    let grid = RegularGrid::new_cartesian_2d(50, 10);
    let cell = |index: u32| (index % 50, index / 50);
    let single = |index| Area::cuboid(cell(index), cell(index));
    let all = Area::cuboid((0, 0), (49, 9));

    let any = (1..400).fold(single(0), |area, index| area.or(single(index)));
    let except = (0..400).fold(all.clone(), |area, index| area.except(single(index)));
    let both = (0..400).fold(all.clone(), |area, _| area.and(all.clone()));
    // The new area can also be the first one.
    let any_reversed = (1..400).fold(single(0), |area, index| single(index).or(area));
    let both_reversed = (0..400).fold(all.clone(), |area, _| all.clone().and(area));
    for (area, count) in [
        (any, 400),
        (any_reversed, 400),
        (except, 100),
        (both, 500),
        (both_reversed, 500),
    ] {
        assert_eq!(area.cells(&grid).count(), count);
        let json = serde_json::to_string(&area).unwrap();
        assert_eq!(serde_json::from_str::<Area>(&json).unwrap(), area);
    }
}

#[cfg(feature = "serde")]
#[test]
fn a_saved_combination_can_have_empty_lists() {
    let grid = RegularGrid::new_cartesian_2d(3, 3);
    let read = |json: &str| serde_json::from_str::<Area>(json).unwrap();
    let everything = read(r#"{"kind":{"All":{"included":[],"excluded":[]}}}"#);
    let nothing = read(r#"{"kind":{"Any":[]}}"#);
    let cuboid = Area::cuboid((0, 0), (1, 0));
    let outside = (3, 0).into();
    for (area, count) in [
        (everything.clone(), 9),
        (everything.clone().and(cuboid.clone()), 2),
        (cuboid.clone().and(everything.clone()), 2),
        (everything.clone().except(cuboid.clone()), 7),
        (nothing.clone(), 0),
        (nothing.clone().or(cuboid.clone()), 2),
        (everything.except(nothing), 9),
    ] {
        assert_eq!(area.cells(&grid).count(), count, "{area:?}");
        let cells = positions(&grid).into_iter();
        let contained = cells.filter(|&cell| area.contains(&grid, cell));
        assert_eq!(contained.count(), count, "{area:?}");
        assert!(!area.contains(&grid, outside), "{area:?}");
    }
}

#[test]
fn an_exception_stays_removed_from_a_combination() {
    let grid = RegularGrid::new_cartesian_2d(6, 1);
    let columns = |from, to| Area::cuboid((from, 0), (to, 0));
    let left = columns(0, 4).except(columns(1, 1));
    let right = columns(1, 5).except(columns(3, 3));
    assert!(left
        .and(right)
        .cells(&grid)
        .eq([(2, 0), (4, 0)].map(Into::into)));
}

#[cfg(feature = "serde")]
#[test]
fn a_saved_point_that_is_not_one_is_rejected() {
    let read = |x: i64, y: i64, up: i64| {
        let offset = format!(r#"{{"x":{x},"y":{y},"up":{up}}}"#);
        let point = format!(r#"{{"cell":{{"x":1,"y":2,"z":0}},"offset":{offset}}}"#);
        serde_json::from_str::<CellPoint>(&point)
    };
    let (right, top) = (CartesianDirection::XForward, CartesianDirection::YForward);
    let grid = RegularGrid::new_cartesian_2d(3, 3);
    assert_eq!(read(0, 0, 0).ok(), Some((1, 2).into()));
    assert_eq!(
        read(1, 1, 0).ok(),
        CellPoint::corner(&grid, (1, 2), right, top)
    );
    assert_eq!(read(0, 1, 0).ok(), CellPoint::side(&grid, (1, 2), top));
    assert!(read(-1, 0, 0).is_ok());
    let hexes = RegularGrid::new_hex_2d(3, 3);
    let (side_0, side_1) = (HexDirection::Side0, HexDirection::Side1);
    let hex_corner = CellPoint::corner(&hexes, (1, 2), side_0, side_1);
    assert_eq!(read(2, 2, 0).ok(), hex_corner);
    assert_eq!(read(1, 3, 0).ok(), CellPoint::side(&hexes, (1, 2), side_1));
    assert!(read(0, -4, 0).is_ok());

    for (x, y, up) in [
        (1, 1, 1),
        (0, 0, 1),
        (3, 0, 0),
        (i64::MIN, 0, 0),
        (i64::MIN, i64::MIN, 0),
    ] {
        assert!(read(x, y, up).is_err());
    }
    let error = read(3, 3, 0).unwrap_err().to_string();
    assert!(error.contains("(3, 3, 0)"), "{error}");

    // An origin has only one way to store the centre of a cell.
    let read_origin = |x: u8| {
        let point =
            format!(r#"{{"cell":{{"x":1,"y":2,"z":0}},"offset":{{"x":{x},"y":0,"up":0}}}}"#);
        serde_json::from_str::<AreaOrigin>(&format!(r#"{{"kind":{{"Point":{point}}}}}"#))
    };
    assert_eq!(
        read_origin(1).ok(),
        CellPoint::side(&grid, (1, 2), right).map(AreaOrigin::from)
    );
    assert!(read_origin(0).is_err());
}

#[cfg(feature = "reflect")]
#[test]
fn an_area_can_be_reflected() {
    use bevy::reflect::{FromReflect, TypeRegistry};

    let mut registry = TypeRegistry::new();
    registry.register::<Area>();
    let ball = Area::ball((1, 2), 3, Metric::new(Diagonals::One));
    let area = ball.except(Area::cuboid((1, 2), (1, 2)));
    assert_eq!(Area::from_reflect(&area), Some(area));
}
