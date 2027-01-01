//! Lines, sight and areas, compared with calculations on the real positions of the cells.

#![cfg(test)]

use std::cell::Cell;
use std::collections::BTreeSet;
use std::thread;

use ghx_grid::area::{Aim, Area, AreaOrigin, ConeRatio, ConeShape, Spread};
use ghx_grid::cartesian::coordinates::{Cartesian2D, Cartesian3D};
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::cell_geometry::ExactOffset;
use ghx_grid::coordinate_system::CoordinateSystem;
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

fn aim(towards: impl Into<CellPosition>, length: u32) -> Aim {
    let towards = towards.into();
    Aim { towards, length }
}

fn cone_shape(width: u8, length: u8) -> Option<ConeShape> {
    ConeShape::new(ConeRatio { width, length })
}

/// Where the centres of the cells are. A cell is 1 wide.
trait World: CoordinateSystem {
    fn point(cell: CellPosition) -> [f64; 3];
}

impl World for Cartesian2D {
    fn point(cell: CellPosition) -> [f64; 3] {
        [cell.x, cell.y, cell.z].map(f64::from)
    }
}

impl World for Cartesian3D {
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
    fn point(cell: CellPosition) -> [f64; 3] {
        hex_point(cell.x, cell.y, cell.z)
    }
}

impl World for Hex3D {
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
                    let corner = AreaOrigin::corner(&grid, cell, side_a, side_b).unwrap();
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
    assert!(Area::cone(outside, aim(inside, 5), ConeShape::default())
        .cells(&grid)
        .next()
        .is_none());
    assert!(Area::cone(inside, aim(outside, 5), ConeShape::default())
        .cells(&grid)
        .next()
        .is_none());
    assert_eq!(Area::cuboid(inside, (9, 9)).cells(&grid).count(), 4);
    assert!(!Area::cuboid(inside, (9, 9)).contains(&grid, outside));
}

/// Areas of each kind around the middle of a grid.
fn areas<C: CoordinateSystem>(grid: &RegularGrid<C>) -> Vec<Area> {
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
            .filter_map(|&b| AreaOrigin::corner(grid, middle, a, b));
        origins.extend(corners.take(1));
    }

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
                aim(towards, 3),
                ConeShape::default(),
            ));
            areas.push(Area::line(origin.clone(), aim(towards, 4), 1));
            areas.push(Area::line(origin.clone(), aim(towards, 2), 3));
        }
    }
    let ball = Area::ball(middle, 2, Metric::new(Diagonals::One));
    let cuboid = Area::cuboid(middle, (1, 0, 0));
    areas.push(ball.clone().and(cuboid.clone()));
    areas.push(ball.clone().or(cuboid.clone()));
    areas.push(ball.clone().except(cuboid.clone()));
    areas.push(
        cuboid
            .or(Area::cone(middle, aim((0, 0, 0), 4), ConeShape::default()))
            .except(ball),
    );
    areas
}

#[test]
fn contains_and_cells_agree() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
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
                let corner =
                    others.find_map(|&other| AreaOrigin::corner(grid, origin, side, other));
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
            areas.push(Area::line(middle, aim((x, y, middle.2), 40), 20));
            areas.push(Area::line(middle, aim((x, y, middle.2), 3), 80));
            for (width, length) in [(1, 1), (2, 1), (5, 2), (1, 4)] {
                let shape = cone_shape(width, length).unwrap();
                for shape in [shape, shape.with_round_end()] {
                    areas.push(Area::cone(middle, aim((x, y, middle.2), 30), shape));
                }
            }
        }
        // A side of this cone follows the columns of the hex grid, in which it covers most rows.
        for length in 70..80 {
            let (start, towards) = ((30, 10, middle.2), (43, 40, middle.2));
            areas.push(Area::cone(
                start,
                aim(towards, length),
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
                            Area::cone(origin, aim(towards, length), ConeShape::default())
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
                        set(Area::line(origin, aim(towards, length), 2).cells(grid)),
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
                        let cone = Area::cone(origin.clone(), aim(towards, length), shape);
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
                let origin = AreaOrigin::corner(grid, cell, a, b)?;
                let point = corner_point::<C>(cell, grid.step(cell, a)?, grid.step(cell, b)?);
                Some((origin, point))
            });
            let other = cells[(cells.len() * 2 / 3 + cell.x as usize) % cells.len()];
            let body = AreaOrigin::body([cell, other]);
            for &towards in cells.iter().step_by(2) {
                check_cones(&cell.into(), C::point(cell), towards);
                if let Some((origin, point)) = &corner {
                    check_cones(origin, *point, towards);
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
                    let areas = |start, towards| {
                        let triangle = cone_shape(2, 1).unwrap();
                        [
                            Area::cone(start, aim(towards, 5), ConeShape::default()),
                            Area::cone(start, aim(towards, 3), triangle),
                            Area::cone(start, aim(towards, 4), triangle.with_round_end()),
                            Area::line(start, aim(towards, 5), 1),
                        ]
                    };
                    let expected = areas(middle, towards);
                    let areas = areas(start, first(towards));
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
            let line = Area::line((0, 0), aim(towards, length), 1);
            assert_eq!(line.cells(&grid).count(), 9, "{towards:?}, {length}");
        }
    }
    let count = |towards| Area::line((0, 0), aim(towards, 20), 1).cells(&grid).count();
    assert_eq!(count((1, 2)), count((9, 8)));
}

#[test]
fn a_bolt_stops_at_a_pillar_on_a_looping_grid() {
    let grid = RegularGrid::new_cartesian_2d(10, 10);
    let mut is_pillar = grid.looping_x().looping_y().new_grid_data(false);
    assert!(is_pillar.set((2, 0), true));
    for spread in [Spread::InSight, Spread::AroundCorners] {
        let bolt = Area::line((0, 0), aim((1, 0), 8), 1).with_spread(spread);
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
    let breath = Area::line(body, aim((8, 4), 2), 1);
    assert!(breath.cells(&grid).eq([(6, 4), (7, 4)].map(Into::into)));
}

#[test]
fn a_corner_is_between_the_cells_around_it() {
    let grid = RegularGrid::new_cartesian_2d(8, 8);
    let (right, left) = (CartesianDirection::XForward, CartesianDirection::XBackward);
    let top = CartesianDirection::YForward;
    let corner = AreaOrigin::corner(&grid, (3, 3), right, top).unwrap();
    let count = |radius, diagonals| {
        let ball = Area::ball(corner.clone(), radius, Metric::new(diagonals));
        ball.cells(&grid).count()
    };
    for diagonals in DIAGONALS {
        assert_eq!(count(1, diagonals), 4, "{diagonals:?}");
    }
    assert_eq!(count(3, Diagonals::One), 36);
    assert_eq!(count(3, Diagonals::Two), 24);
    // The cells beside both ends of a diagonal, such as (6, 5), are 2.9 cells away.
    assert_eq!(count(3, Diagonals::StraightLine), 32);
    assert!(AreaOrigin::corner(&grid, (3, 3), right, left).is_none());
    assert!(AreaOrigin::corner(&grid, (3, 3), right, right).is_none());
    assert!(AreaOrigin::corner(&grid, (8, 3), right, top).is_none());

    // This cone is symmetric around the diagonal.
    let cone: Vec<_> = Area::cone(corner, aim((6, 6), 4), ConeShape::default())
        .cells(&grid)
        .collect();
    assert!(cone.contains(&(4, 4).into()) && !cone.contains(&(3, 3).into()));
    assert!(cone
        .iter()
        .all(|cell| cone.contains(&(cell.y, cell.x).into())));

    let grid = RegularGrid::new_hex_3d(5, 2, 5);
    let cell = CellPosition::new(2, 0, 2);
    let corner = AreaOrigin::corner(&grid, cell, HexDirection::Side1, HexDirection::Side0).unwrap();
    let expected = [
        Some(cell),
        grid.step(cell, HexDirection::Side0),
        grid.step(cell, HexDirection::Side1),
    ];
    let metric = Metric::new(Diagonals::Two);
    let around: Vec<_> = Area::ball(corner, 1, metric).cells(&grid).collect();
    assert_eq!(set(around), set(expected.into_iter().flatten()));
    let corner = |a, b| AreaOrigin::corner(&grid, cell, a, b);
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
fn a_corner_sees_like_a_point() {
    fn check<C: World>(grid: &RegularGrid<C>) {
        let cells = positions(grid);
        let mut seed = 4;
        let directions = grid.coord_system().directions();
        let mut corner_count = 0;
        for _ in 0..200 {
            let mut random = |count: usize| next_random(&mut seed) as usize % count;
            let cell = cells[random(cells.len())];
            let (a, b) = (random(directions.len()), random(directions.len()));
            let (a, b) = (directions[a], directions[b]);
            let Some(origin) = AreaOrigin::corner(grid, cell, a, b) else {
                continue;
            };
            let (Some(next_a), Some(next_b)) = (grid.step(cell, a), grid.step(cell, b)) else {
                continue;
            };
            corner_count += 1;
            let corner = corner_point::<C>(cell, next_a, next_b);

            let everywhere = Area::ball(origin, 100, Metric::new(Diagonals::One));
            let everywhere = everywhere.with_spread(Spread::InSight);
            let mut is_pillar = grid.new_grid_data(false);
            let pillar = cells[random(cells.len())];
            assert!(is_pillar.set(pillar, true));
            for &to in &cells {
                let (_, alone) = sampled_line::<C>(&cells, corner, C::point(to));
                let blocks = pillar != to && alone.contains(&(pillar.x, pillar.y, pillar.z));
                assert_eq!(
                    everywhere.contains(&is_pillar, to),
                    !blocks,
                    "from {corner:?} to {to}, with a pillar at {pillar}"
                );
            }
        }
        assert!(corner_count > 10);
    }
    on_each_kind_of_grid!(check);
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
    assert!(!Area::cone(start, aim(end, 1), ConeShape::default()).contains(&grid, start));
    let _ = Area::cone(start, aim(end, u32::MAX), ConeShape::default()).contains(&grid, end);
    let widest = cone_shape(255, 1).unwrap();
    for shape in [widest, widest.with_round_end()] {
        let _ = Area::cone(start, aim(end, u32::MAX), shape).contains(&grid, end);
    }
    let _ = Area::line(start, aim(end, u32::MAX), u32::MAX).contains(&grid, end);

    // The side of this cone is at 253 rows for 763 columns.
    let size = 1 << 24;
    let end = size - 1;
    let shape = cone_shape(255, 254).unwrap();
    let cone = Area::cone((0, 0), aim((end, end), u32::MAX), shape);
    let row = (u64::from(end) * 253 / 763) as u32;
    let grid = RegularGrid::new_cartesian_2d(size, size);
    assert!(cone.contains(&grid, (end, row + 1).into()));
    assert!(!cone.contains(&grid, (end, row).into()));

    let grid = RegularGrid::new_hex_2d(4, 4).looping_x();
    let all = Area::ball((1, 1), u32::MAX, Metric::new(Diagonals::StraightLine));
    assert_eq!(all.cells(&grid).count(), 16);
    let all = Area::cuboid((0, 0, 0), (u32::MAX, u32::MAX, u32::MAX));
    assert_eq!(all.cells(&grid).count(), 16);
    let line = Area::line((0, 0), aim((2, 0), u32::MAX), u32::MAX);
    assert!(line.contains(&grid, (2, 0).into()));
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    let metric = Metric::new(Diagonals::Alternating).with_vertical(None);
    let ring = Area::ring((1, 2), 0, 3, metric).with_spread(Spread::InSight);
    let quarter_circle = cone_shape(2, 1).unwrap().with_round_end();
    let area = ring
        .and(Area::cone((1, 2), aim((3, 4), 5), quarter_circle))
        .or(Area::line((1, 2), aim((3, 4), 5), 6))
        .except(Area::cuboid((1, 2), (3, 4)));
    let json = concat!(
        r#"{"kind":{"All":{"included":[{"kind":{"Any":[{"kind":{"All":{"included":["#,
        r#"{"kind":{"FromOrigin":{"origin":{"kind":{"Body":[{"x":1,"y":2,"z":0}]}},"#,
        r#""shape":{"Ring":{"min":0,"max":3,"#,
        r#""metric":{"diagonals":"Alternating","vertical":null}}},"spread":"InSight"}}},"#,
        r#"{"kind":{"FromOrigin":{"origin":{"kind":{"Body":[{"x":1,"y":2,"z":0}]}},"#,
        r#""shape":{"Cone":{"towards":{"x":3,"y":4,"z":0},"#,
        r#""length":5,"shape":{"width":2,"length":1,"end":"Round"}}},"#,
        r#""spread":"ThroughObstacles"}}}],"excluded":[]}}},"#,
        r#"{"kind":{"FromOrigin":{"origin":{"kind":{"Body":[{"x":1,"y":2,"z":0}]}},"#,
        r#""shape":{"Line":{"towards":{"x":3,"y":4,"z":0},"#,
        r#""length":5,"width":6}},"spread":"ThroughObstacles"}}}]}}],"#,
        r#""excluded":[{"kind":{"Cuboid":{"min":{"x":1,"y":2,"z":0},"max":{"x":3,"y":4,"z":0}}}}]}}}"#,
    );
    assert_eq!(serde_json::to_string(&area).unwrap(), json);
    assert_eq!(serde_json::from_str::<Area>(json).unwrap(), area);

    let aim_json = r#"{"towards":{"x":3,"y":4,"z":0},"length":5}"#;
    assert_eq!(serde_json::to_string(&aim((3, 4), 5)).unwrap(), aim_json);
    let spreads = r#"["ThroughObstacles","InSight","AroundCorners"]"#;
    assert_eq!(serde_json::to_string(&SPREADS).unwrap(), spreads);
    let diagonals = r#"["One","Alternating","Two","StraightLine"]"#;
    assert_eq!(serde_json::to_string(&DIAGONALS).unwrap(), diagonals);
}

#[cfg(feature = "serde")]
#[test]
fn reading_a_cone_checks_its_shape() {
    let read = |shape: &str| {
        let json = format!(
            r#"{{"kind":{{"FromOrigin":{{"origin":{{"kind":{{"Body":[{{"x":1,"y":2,"z":0}}]}}}},
            "shape":{{"Cone":{{"towards":{{"x":3,"y":4,"z":0}},"length":5{shape}}}}},
            "spread":"ThroughObstacles"}}}}}}"#
        );
        serde_json::from_str::<Area>(&json)
    };
    let cone = |shape| Area::cone((1, 2), aim((3, 4), 5), shape);
    // Version 0.12 saved no shape.
    assert_eq!(read("").unwrap(), cone(ConeShape::default()));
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

/// The scenes of Bevy use this format.
#[cfg(all(feature = "reflect", feature = "serde"))]
#[test]
fn a_reflected_cone_without_a_shape_has_the_default_one() {
    use bevy::reflect::serde::{ReflectDeserializer, ReflectSerializer};
    use bevy::reflect::{FromReflect, TypeRegistry};
    use serde::de::DeserializeSeed;

    let mut registry = TypeRegistry::new();
    registry.register::<Area>();
    let cone = Area::cone((1, 2), aim((3, 4), 5), ConeShape::default());
    let json = serde_json::to_string(&ReflectSerializer::new(&cone, &registry)).unwrap();
    let shape = r#","shape":{"width":1,"length":1,"end":"Flat"}"#;
    assert!(json.contains(shape), "{json}");
    for json in [json.clone(), json.replace(shape, "")] {
        let mut deserializer = serde_json::Deserializer::from_str(&json);
        let reflected = ReflectDeserializer::new(&registry).deserialize(&mut deserializer);
        let read = Area::from_reflect(reflected.unwrap().as_partial_reflect());
        assert_eq!(read.as_ref(), Some(&cone), "{json}");
    }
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
fn a_saved_corner_that_is_not_one_is_rejected() {
    let read = |x: i64, y: i64, up: i64| {
        let offset = format!(r#"{{"x":{x},"y":{y},"up":{up}}}"#);
        let corner = format!(r#"{{"cell":{{"x":1,"y":2,"z":0}},"offset":{offset}}}"#);
        serde_json::from_str::<AreaOrigin>(&format!(r#"{{"kind":{{"Corner":{corner}}}}}"#))
    };
    let (right, top) = (CartesianDirection::XForward, CartesianDirection::YForward);
    let grid = RegularGrid::new_cartesian_2d(3, 3);
    let corner = AreaOrigin::corner(&grid, (1, 2), right, top);
    assert_eq!(read(1, 1, 0).ok(), corner);
    assert!(read(0, -2, 0).is_ok());

    assert!(read(0, 0, 0).is_err());
    assert!(read(1, 1, 1).is_err());
    let error = read(2, 2, 0).unwrap_err().to_string();
    assert!(error.contains("its offset is (2, 2, 0)"), "{error}");
    assert!(read(i64::MIN, 0, 0).is_err());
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
