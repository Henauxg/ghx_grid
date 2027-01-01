//! Measures areas, lines of sight, paths and the flood fill on each kind of grid.

use std::hint;
use std::time::Duration;

use criterion::measurement::WallTime;
use criterion::{
    criterion_group, criterion_main, BatchSize, BenchmarkGroup, BenchmarkId, Criterion,
};
use ghx_grid::area::{Aim, Area, ConeShape, Spread};
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::edge_data::EdgeData;
use ghx_grid::grid::CellIndex;
use ghx_grid::grid_data::GridData;
use ghx_grid::metric::{Diagonals, Metric};
use ghx_grid::obstacles::Obstacles;
use ghx_grid::pathfinding::{self, Movement};
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::sight;

const RADIUS: u32 = 10;

/// The size of a flat map.
const FLAT_SIZE: u32 = 100;

/// The size of a map with layers.
const SIZE: u32 = 64;
const LAYERS: u32 = 32;

/// The height of the pillars and the walls of a map with layers.
const WALL_HEIGHT: u32 = 4;

/// A map where one cell in 16 has a pillar, and one edge in 32 has a wall.
struct Map<C: CoordinateSystem> {
    name: &'static str,
    /// The cell of the actor, in the middle of the map.
    actor: CellPosition,
    is_solid: GridData<C, bool>,
    is_wall: EdgeData<C, bool>,
}

impl<C: CoordinateSystem> Map<C> {
    /// Creates a map with pillars on one layer.
    fn flat(name: &'static str, grid: RegularGrid<C>) -> Self {
        let actor = CellPosition::new_xy(FLAT_SIZE / 2, FLAT_SIZE / 2);
        let is_pillar = |cell| scramble(cell).is_multiple_of(16);
        Self::new(name, grid, actor, is_pillar, |_| true)
    }

    /// Creates a map with hills and pillars.
    fn with_hills(name: &'static str, grid: RegularGrid<C>) -> Self {
        let actor = CellPosition::new(SIZE / 2, hill_height(SIZE / 2, SIZE / 2), SIZE / 2);
        let is_solid = |cell: CellPosition| {
            let column = CellPosition::new(cell.x, 0, cell.z);
            let is_pillar = scramble(column).is_multiple_of(16);
            let pillar_height = if is_pillar { WALL_HEIGHT } else { 0 };
            cell.y < hill_height(cell.x, cell.z) + pillar_height
        };
        // No wall floats in the air.
        let can_have_wall = |cell: CellPosition| cell.y < hill_height(cell.x, cell.z) + WALL_HEIGHT;
        Self::new(name, grid, actor, is_solid, can_have_wall)
    }

    fn new(
        name: &'static str,
        grid: RegularGrid<C>,
        actor: CellPosition,
        is_solid: impl Fn(CellPosition) -> bool,
        can_have_wall: impl Fn(CellPosition) -> bool,
    ) -> Self {
        let is_solid = GridData::from_fn(grid.clone(), |index| {
            let cell = grid.pos_from_index(index);
            cell.is_some_and(|cell| cell != actor && is_solid(cell))
        });
        let mut is_wall = EdgeData::new(grid.clone(), false);
        for cell in grid.positions() {
            for (side, &direction) in (0..).zip(grid.coord_system().directions()) {
                if let Some(is_wall) = is_wall.get_mut(cell, direction) {
                    let seed = CellPosition::new(cell.x, cell.y, cell.z + SIZE * (side + 1));
                    *is_wall = can_have_wall(cell) && scramble(seed).is_multiple_of(32);
                }
            }
        }
        Self {
            name,
            actor,
            is_solid,
            is_wall,
        }
    }

    /// Returns a cell that is `distance` columns and `distance / 2` rows away from the actor.
    fn cell_at(&self, distance: u32) -> CellPosition {
        let CellPosition { x, y, z } = self.actor;
        if self.grid().size_z() == 1 {
            CellPosition::new(x + distance, y + distance / 2, z)
        } else {
            let (x, z) = (x + distance, z + distance / 2);
            CellPosition::new(x, hill_height(x, z), z)
        }
    }
}

impl<C: CoordinateSystem> Obstacles for Map<C> {
    type System = C;

    fn grid(&self) -> &RegularGrid<C> {
        self.is_solid.grid()
    }

    fn blocks_cell(&self, cell: CellPosition) -> bool {
        self.is_solid.blocks_cell(cell)
    }

    fn blocks_edge(&self, cell: CellPosition, direction: C::Direction) -> bool {
        self.is_wall.blocks_edge(cell, direction)
    }
}

/// An actor that flies through the free cells.
impl<C: CoordinateSystem> Movement for Map<C> {
    type State = CellIndex;

    fn cell(&self, state: CellIndex) -> CellIndex {
        state
    }

    fn moves(&self, from: CellIndex) -> impl Iterator<Item = (CellIndex, u32)> {
        let grid = self.grid();
        let steps = grid.pos_from_index(from).into_iter().flat_map(move |cell| {
            let directions = grid.coord_system().directions().iter();
            directions.map(move |&direction| (cell, direction))
        });
        steps.filter_map(move |(cell, direction)| {
            let next = grid.step(cell, direction)?;
            let is_free = !self.blocks_cell(next) && !self.blocks_edge(cell, direction);
            is_free.then(|| (grid.index_from_pos_unchecked(next), 1))
        })
    }

    fn min_cost_heuristic(&self, from: CellIndex, to: CellIndex) -> u32 {
        let grid = self.grid();
        match (grid.pos_from_index(from), grid.pos_from_index(to)) {
            (Some(from), Some(to)) => grid.distance(from, to),
            _ => 0,
        }
    }
}

/// Returns the number of solid layers under a column of a map with hills.
fn hill_height(x: u32, z: u32) -> u32 {
    let wave = |value: u32| (value % 16).abs_diff(8);
    8 + (wave(x) + wave(z)) / 3
}

/// Returns a number that looks random, and is always the same for a cell (SplitMix64).
fn scramble(cell: CellPosition) -> u64 {
    let cell = u64::from(cell.x) | u64::from(cell.y) << 20 | u64::from(cell.z) << 40;
    let value = cell.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// Measures one thing on a map.
trait Measure {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>);
}

/// Measures the same thing on each kind of grid.
fn on_each_kind_of_grid(criterion: &mut Criterion, group: &str, measure: &impl Measure) {
    let mut group = criterion.benchmark_group(group);
    let square = RegularGrid::new_cartesian_2d(FLAT_SIZE, FLAT_SIZE);
    measure.run(&mut group, &Map::flat("square_2d", square));
    let hex = RegularGrid::new_hex_2d(FLAT_SIZE, FLAT_SIZE);
    measure.run(&mut group, &Map::flat("hex_2d", hex));
    let square = RegularGrid::new_cartesian_3d(SIZE, LAYERS, SIZE);
    measure.run(&mut group, &Map::with_hills("square_3d", square));
    let hex = RegularGrid::new_hex_3d(SIZE, LAYERS, SIZE);
    measure.run(&mut group, &Map::with_hills("hex_3d", hex));
    group.finish();
}

/// Lists the cells of an area around the actor.
struct ListCells {
    spread: Spread,
}

impl Measure for ListCells {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>) {
        let area = Area::ball(map.actor, RADIUS, Metric::new(Diagonals::One));
        let area = area.with_spread(self.spread);
        group.bench_function(BenchmarkId::from_parameter(map.name), |bencher| {
            bencher.iter(|| area.cells(hint::black_box(map)).count());
        });
    }
}

/// Lists the cells of a cone in sight.
struct ListCone;

impl Measure for ListCone {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>) {
        let area = Area::cone(
            map.actor,
            Aim {
                towards: map.cell_at(RADIUS),
                length: RADIUS,
            },
            ConeShape::default(),
        )
        .with_spread(Spread::InSight);
        group.bench_function(BenchmarkId::from_parameter(map.name), |bencher| {
            bencher.iter(|| area.cells(hint::black_box(map)).count());
        });
    }
}

/// Checks whether an area in sight touches a body of three cells.
struct TouchBody;

impl Measure for TouchBody {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>) {
        let area = Area::ball(map.actor, RADIUS, Metric::new(Diagonals::One));
        let area = area.with_spread(Spread::InSight);
        let body = [RADIUS - 2, RADIUS - 1, RADIUS].map(|distance| map.cell_at(distance));
        group.bench_function(BenchmarkId::from_parameter(map.name), |bencher| {
            bencher.iter(|| area.touches(hint::black_box(map), body));
        });
    }
}

/// Checks one line of sight on a grid without obstacles, where no line stops early.
struct SeeCell;

impl Measure for SeeCell {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>) {
        let (grid, to) = (map.grid(), map.cell_at(2 * RADIUS));
        group.bench_function(BenchmarkId::from_parameter(map.name), |bencher| {
            bencher.iter(|| sight::has_line_of_sight(hint::black_box(grid), map.actor, to));
        });
    }
}

/// Searches the path to a cell.
struct FindPath;

impl Measure for FindPath {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>) {
        let from = map.grid().index_from_pos_unchecked(map.actor);
        // The closest free cell to this one, because it can be a pillar.
        let around = map.grid().index_from_pos_unchecked(map.cell_at(2 * RADIUS));
        let mut cells = map.is_solid.iter_with_index().skip(around.get());
        let Some((to, _)) = cells.find(|&(_, is_solid)| !is_solid) else {
            return;
        };
        group.bench_function(BenchmarkId::from_parameter(map.name), |bencher| {
            bencher.iter(|| pathfinding::astar(hint::black_box(map), from, to, |_| true));
        });
    }
}

/// Lists the cells that the actor can reach.
struct ReachCells;

impl Measure for ReachCells {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>) {
        let from = map.grid().index_from_pos_unchecked(map.actor);
        group.bench_function(BenchmarkId::from_parameter(map.name), |bencher| {
            bencher.iter(|| pathfinding::reachable(hint::black_box(map), from, RADIUS));
        });
    }
}

/// Fills every free cell that is connected to the actor, on a new copy of the map each time. The
/// walls on the edges do not stop it.
struct FillCells;

impl Measure for FillCells {
    fn run<C: CoordinateSystem>(&self, group: &mut BenchmarkGroup<'_, WallTime>, map: &Map<C>) {
        group.bench_function(BenchmarkId::from_parameter(map.name), |bencher| {
            bencher.iter_batched_ref(
                || map.is_solid.clone(),
                |data| {
                    data.flood_fill(map.actor, |is_solid| !is_solid, |is_solid| *is_solid = true)
                },
                BatchSize::LargeInput,
            );
        });
    }
}

fn areas(criterion: &mut Criterion) {
    let spreads = [
        ("area_through_obstacles", Spread::ThroughObstacles),
        ("area_in_sight", Spread::InSight),
        ("area_around_corners", Spread::AroundCorners),
    ];
    for (group, spread) in spreads {
        on_each_kind_of_grid(criterion, group, &ListCells { spread });
    }
    on_each_kind_of_grid(criterion, "cone_in_sight", &ListCone);
    on_each_kind_of_grid(criterion, "touches_in_sight", &TouchBody);
    on_each_kind_of_grid(criterion, "line_of_sight", &SeeCell);
}

fn paths(criterion: &mut Criterion) {
    on_each_kind_of_grid(criterion, "astar", &FindPath);
    on_each_kind_of_grid(criterion, "reachable", &ReachCells);
    on_each_kind_of_grid(criterion, "flood_fill", &FillCells);
}

/// The default times would make all these benchmarks take several minutes.
fn short_runs() -> Criterion {
    Criterion::default()
        .warm_up_time(Duration::from_millis(300))
        .measurement_time(Duration::from_secs(1))
        .sample_size(50)
}

criterion_group! {
    name = benches;
    config = short_runs();
    targets = areas, paths
}
criterion_main!(benches);
