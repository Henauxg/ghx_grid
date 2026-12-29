//! Lines and areas on grids that are too large to store a value for each cell.

#![cfg(test)]

use ghx_grid::area::{Area, AreaOrigin, Spread};
use ghx_grid::cartesian::coordinates::Cartesian2D;
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::hex::coordinates::Hex3D;
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::metric::{Diagonals, Metric};
use ghx_grid::obstacles::Obstacles;
use ghx_grid::position::GridPosition;
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::sight;

/// A grid where one cell blocks.
struct OnePillar {
    grid: RegularGrid<Hex3D>,
    pillar: GridPosition,
}

impl Obstacles for OnePillar {
    type System = Hex3D;

    fn grid(&self) -> &RegularGrid<Hex3D> {
        &self.grid
    }

    fn blocks_cell(&self, cell: GridPosition) -> bool {
        cell == self.pillar
    }

    fn blocks_edge(&self, _cell: GridPosition, _direction: HexDirection) -> bool {
        false
    }
}

/// A grid where every edge along a column blocks.
struct Rows(RegularGrid<Cartesian2D>);

impl Obstacles for Rows {
    type System = Cartesian2D;

    fn grid(&self) -> &RegularGrid<Cartesian2D> {
        &self.0
    }

    fn blocks_cell(&self, _cell: GridPosition) -> bool {
        false
    }

    fn blocks_edge(&self, _cell: GridPosition, direction: CartesianDirection) -> bool {
        matches!(
            direction,
            CartesianDirection::YForward | CartesianDirection::YBackward
        )
    }
}

#[test]
fn a_long_line_is_exact() {
    const SIZE: u32 = 60_000;

    let grid = RegularGrid::new_hex_3d(SIZE, SIZE, SIZE);
    let (from, to) = ((0, 0, 0).into(), (SIZE - 7, SIZE - 3, SIZE - 2).into());
    let cells: Vec<GridPosition> = sight::line(&grid, from, to).collect();
    assert_eq!((cells.first(), cells.last()), (Some(&from), Some(&to)));
    // This line does not go through a corner, so each cell is one step after the last one.
    let is_step = |pair: &[GridPosition]| grid.distance(pair[0], pair[1]) == 1;
    assert!(cells.windows(2).all(is_step));

    let middle = cells[cells.len() / 2];
    for (pillar, is_visible) in [(middle, false), (to, true), ((9, 0, 0).into(), true)] {
        let map = OnePillar {
            grid: grid.clone(),
            pillar,
        };
        assert_eq!(sight::has_line_of_sight(&map, from, to), is_visible);
    }
}

/// The numbers that describe this line are close to the largest ones that fit in 64 bits.
#[test]
fn a_line_with_large_numbers_is_exact() {
    const SIZE: u32 = 1 << 20;

    let grid = RegularGrid::new_cartesian_3d(SIZE, SIZE, SIZE);
    let (from, to) = ((0, 0, 0).into(), (SIZE - 1, SIZE - 3, SIZE - 5).into());
    assert!(sight::has_line_of_sight(&grid, from, to));
}

#[test]
fn nothing_is_seen_too_far_away() {
    let grid = RegularGrid::new_cartesian_2d(u32::MAX, 2);
    let (from, to) = ((0, 0).into(), (i32::MAX as u32, 1).into());
    assert!(!sight::has_line_of_sight(&grid, from, to));
    assert_eq!(sight::line(&grid, from, to).count(), 0);
}

#[test]
fn an_area_takes_little_memory_on_a_large_grid() {
    const SIZE: u32 = 1 << 30;

    let grid = RegularGrid::new_cartesian_2d(SIZE, SIZE);
    let grid = grid.looping_x().looping_y();
    let metric = Metric::new(Diagonals::One);
    // The cells of this ball are on the four corners of the grid.
    let ball = Area::ball((0, 0), 2, metric);
    let far_apart = [(5, 5), (2_000, 2_001)].map(GridPosition::from);
    let body = Area::ball(AreaOrigin::body(far_apart), 2, metric);
    for spread in [Spread::InSight, Spread::AroundCorners] {
        let ball = ball.clone().with_spread(spread);
        assert_eq!(ball.cells(&grid).count(), 25);
        assert_eq!(ball.cells(&Rows(grid.clone())).count(), 5);
        assert_eq!(body.clone().with_spread(spread).cells(&grid).count(), 50);
    }
    let without_corner = ball.clone().except(Area::cuboid((0, 0), (0, 0)));
    assert_eq!(without_corner.cells(&grid).count(), 24);
    let common = body.and(Area::ball((6, 6), 2, metric));
    assert_eq!(common.cells(&grid).count(), 16);
}
