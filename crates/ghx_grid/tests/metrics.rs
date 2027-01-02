//! Distances between cells and bodies.

#![cfg(test)]

use ghx_grid::area::Area;
use ghx_grid::metric::{Diagonals, Metric};
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;

#[test]
fn a_diagonal_costs_what_the_metric_says() {
    let square = RegularGrid::new_cartesian_2d(8, 8);
    let hex = RegularGrid::new_hex_2d(8, 8);
    let pairs = [((0, 0), (5, 3)), ((5, 0), (0, 3))];
    for (diagonals, square_distances, hex_distances) in [
        (Diagonals::One, [5, 5], [7, 6]),
        (Diagonals::Alternating, [6, 6], [7, 6]),
        (Diagonals::Two, [8, 8], [7, 6]),
        // The centres are 5.8 cells away from each other, and 6.1 or 5.2 on the hex grid.
        (Diagonals::StraightLine, [6, 6], [7, 6]),
    ] {
        let metric = Metric::new(diagonals);
        let square_distance =
            pairs.map(|(from, to)| metric.distance(&square, from.into(), to.into()));
        assert_eq!(square_distance, square_distances, "{diagonals:?}");
        let hex_distance = pairs.map(|(from, to)| metric.distance(&hex, from.into(), to.into()));
        assert_eq!(hex_distance, hex_distances, "{diagonals:?}");
    }
}

#[test]
fn a_ball_has_as_many_cells_as_expected() {
    let square = RegularGrid::new_cartesian_2d(11, 11);
    let hex = RegularGrid::new_hex_2d(11, 11);
    let count = |radius, diagonals| {
        let ball = Area::ball((5, 5), radius, Metric::new(diagonals));
        [ball.cells(&square).count(), ball.cells(&hex).count()]
    };
    for (diagonals, expected) in [
        (Diagonals::One, [[1, 1], [9, 7], [25, 19], [49, 37]]),
        (Diagonals::Alternating, [[1, 1], [9, 7], [21, 19], [37, 37]]),
        (Diagonals::Two, [[1, 1], [5, 7], [13, 19], [25, 37]]),
        (
            Diagonals::StraightLine,
            [[1, 1], [5, 7], [13, 19], [29, 37]],
        ),
    ] {
        let counts = [0, 1, 2, 3].map(|radius| count(radius, diagonals));
        assert_eq!(counts, expected, "{diagonals:?}");
    }
}

#[test]
fn the_height_has_a_setting_of_its_own() {
    let grid = RegularGrid::new_cartesian_3d(8, 8, 8);
    // 4 columns, 2 rows and 3 layers
    let (from, to) = (CellPosition::new(1, 1, 1), CellPosition::new(5, 4, 3));
    let distance = |diagonals, vertical| {
        let metric = Metric::new(diagonals).with_vertical(vertical);
        metric.distance(&grid, from, to)
    };
    assert_eq!(distance(Diagonals::Two, Some(Diagonals::Two)), 9);
    assert_eq!(distance(Diagonals::Two, Some(Diagonals::One)), 6);
    assert_eq!(distance(Diagonals::Two, None), 6);
    assert_eq!(distance(Diagonals::One, None), 4);
    assert_eq!(distance(Diagonals::One, Some(Diagonals::Alternating)), 5);
    // The square root of 29, the square root of 20, and this rounded root plus 3 layers. The last
    // one is the square root of 4 * 4 + 3 * 3.
    let straight = Diagonals::StraightLine;
    assert_eq!(distance(straight, Some(straight)), 6);
    assert_eq!(distance(straight, None), 5);
    assert_eq!(distance(straight, Some(Diagonals::Two)), 8);
    assert_eq!(distance(Diagonals::One, Some(straight)), 5);
}

#[test]
fn the_layers_of_a_hex_grid_count_as_one_cell_each() {
    let grid = RegularGrid::new_hex_3d(9, 9, 9);
    // 3 columns and 5 layers
    let (from, to) = (CellPosition::new(1, 1, 1), CellPosition::new(4, 6, 1));
    let straight = Diagonals::StraightLine;
    for (diagonals, vertical, expected) in [
        (Diagonals::Two, Some(Diagonals::Two), 8),
        (Diagonals::Two, Some(Diagonals::One), 5),
        (Diagonals::Two, Some(Diagonals::Alternating), 6),
        (Diagonals::Two, None, 3),
        // The square root of 3 * 3 + 5 * 5
        (straight, Some(straight), 6),
        (Diagonals::Two, Some(straight), 6),
        (straight, Some(Diagonals::Two), 8),
    ] {
        let metric = Metric::new(diagonals).with_vertical(vertical);
        let distance = metric.distance(&grid, from, to);
        assert_eq!(distance, expected, "{diagonals:?}, {vertical:?}");
    }

    let ball = |vertical| {
        let metric = Metric::new(Diagonals::Two).with_vertical(Some(vertical));
        Area::ball((4, 4, 4), 2, metric).cells(&grid).count()
    };
    // 19 cells on the layer of the centre, 7 on the layers next to it, and 1 on the next ones
    assert_eq!(ball(Diagonals::Two), 19 + 2 * 7 + 2);
    assert_eq!(ball(Diagonals::One), 5 * 19);
}

#[test]
fn a_distance_can_go_around_a_loop() {
    let grid = RegularGrid::new_hex_2d(8, 8).looping_x();
    let metric = Metric::new(Diagonals::StraightLine);
    assert_eq!(metric.distance(&grid, (0, 0).into(), (7, 0).into()), 1);
}

#[test]
fn bodies_are_as_far_as_their_closest_cells() {
    let grid = RegularGrid::new_cartesian_2d(9, 9);
    let metric = Metric::new(Diagonals::One);
    let giant = || Area::cuboid((0, 0), (2, 2)).cells(&grid);
    let horse = |x: u32| [(x, 2), (x + 1, 2)].map(CellPosition::from);
    assert_eq!(metric.body_distance(&grid, giant(), horse(5)), Some(3));
    assert_eq!(
        metric.body_distance(&grid, horse(5), giant().collect::<Vec<_>>()),
        Some(3)
    );
    assert_eq!(metric.body_distance(&grid, giant(), horse(3)), Some(1));
    assert_eq!(metric.body_distance(&grid, giant(), horse(2)), Some(0));
    assert_eq!(metric.body_distance(&grid, giant(), []), None);
}
