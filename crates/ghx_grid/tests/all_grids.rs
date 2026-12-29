//! What must be true on every grid: square or hex, in 2D and 3D, with or without axes that loop.

#![cfg(test)]

use std::collections::VecDeque;
use std::fmt::Debug;

use ghx_grid::cartesian::coordinates::{Cartesian2D, Cartesian3D};
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::direction::GridDirection;
use ghx_grid::grid::CellIndex;
use ghx_grid::grid_data::GridData;
use ghx_grid::hex::coordinates::{Hex2D, Hex3D};
use ghx_grid::position::GridDelta;
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::rotation::GridRotation;

const SIZES_2D: [(u32, u32); 7] = [(1, 1), (2, 2), (1, 6), (6, 1), (5, 4), (3, 7), (4, 10)];
const SIZES_3D: [(u32, u32, u32); 5] = [(1, 1, 1), (2, 2, 2), (3, 4, 2), (4, 1, 6), (3, 2, 5)];

/// Runs a check on grids of several sizes, with every combination of axes that can loop.
macro_rules! on_every_grid {
    ($check:ident) => {
        for (size_x, size_y) in SIZES_2D {
            let square = RegularGrid::new_cartesian_2d(size_x, size_y);
            let hex = RegularGrid::new_hex_2d(size_x, size_y);
            for square in [square.clone(), square.looping_x()] {
                $check(&square);
                $check(&square.looping_y());
            }
            for hex in [hex.clone(), hex.looping_x()] {
                $check(&hex);
                assert_eq!(hex.clone().looping_y().is_ok(), size_y % 2 == 0);
                if let Ok(hex) = hex.looping_y() {
                    $check(&hex);
                }
            }
        }
        for (size_x, size_y, size_z) in SIZES_3D {
            let square = RegularGrid::new_cartesian_3d(size_x, size_y, size_z);
            let hex = RegularGrid::new_hex_3d(size_x, size_y, size_z);
            for square in [square.clone(), square.looping_x()] {
                for square in [square.clone(), square.looping_y()] {
                    $check(&square);
                    $check(&square.looping_z());
                }
            }
            for hex in [hex.clone(), hex.looping_x()] {
                for hex in [hex.clone(), hex.looping_y()] {
                    $check(&hex);
                    assert_eq!(hex.clone().looping_z().is_ok(), size_z % 2 == 0);
                    if let Ok(hex) = hex.looping_z() {
                        $check(&hex);
                    }
                }
            }
        }
    };
}

#[test]
fn an_index_gives_a_position_that_gives_the_same_index() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        assert_eq!(grid.positions().count(), grid.cell_count());
        assert_eq!(grid.indexes().len(), grid.cell_count());
        for (index, pos) in grid.indexes().zip(grid.positions()) {
            assert_eq!(grid.pos_from_index(index), Some(pos), "{grid}");
            assert_eq!(grid.index_from_pos(pos), Some(index), "{grid}");
        }
    }
    on_every_grid!(check);
}

#[test]
fn a_step_back_returns_to_the_start() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        for pos in grid.positions() {
            for &direction in grid.coord_system().directions() {
                if let Some(next) = grid.step(pos, direction) {
                    let back = grid.step(next, direction.opposite());
                    assert_eq!(back, Some(pos), "{grid}");
                }
            }
        }
    }
    on_every_grid!(check);
}

/// Counts the steps from `start` to each cell by visiting the neighbours.
fn steps_from<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
    start: CellIndex,
) -> GridData<C, Option<u32>, RegularGrid<C>> {
    let mut steps = grid.new_grid_data(None);
    steps[start] = Some(0);
    let mut queue = VecDeque::from([(start, 0)]);
    while let Some((index, count)) = queue.pop_front() {
        for next in grid.neighbours(index) {
            if steps[next].is_none() {
                steps[next] = Some(count + 1);
                queue.push_back((next, count + 1));
            }
        }
    }
    steps
}

#[test]
fn the_distance_is_the_smallest_number_of_steps() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        for (start, from) in grid.indexes().zip(grid.positions()) {
            let steps_from_start = steps_from(grid, start);
            for (to, &steps) in grid.positions().zip(steps_from_start.iter()) {
                let distance = grid.distance(from, to);
                assert_eq!(Some(distance), steps, "{from} to {to}, {grid}");
            }
        }
    }
    on_every_grid!(check);
}

#[test]
fn several_units_are_as_many_steps() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>) {
        for pos in grid.positions() {
            for &direction in grid.coord_system().directions() {
                let mut forward = Some(pos);
                for units in 0..12 {
                    let moved = grid.step_by(pos, direction, units);
                    assert_eq!(moved, forward, "{units} from {pos}, {grid}");
                    let backward = grid.step_by(pos, direction.opposite(), -units);
                    assert_eq!(backward, moved, "{units} from {pos}, {grid}");
                    forward = forward.and_then(|pos| grid.step(pos, direction));
                }
            }
        }
    }
    on_every_grid!(check);
}

#[test]
fn a_full_turn_changes_nothing() {
    fn check<C: CoordinateSystem>(system: C)
    where
        C::Direction: Debug,
    {
        use ghx_grid::rotation::Rotation;

        let turns = C::Rotation::ALL;
        let step = turns[1];
        for &axis in system.directions() {
            for dx in -3..=3 {
                for dy in -3..=3 {
                    let offset = GridDelta::new(dx, dy, 2);
                    let mut turned = offset;
                    for &rotation in turns {
                        let at_once = system.rotate(offset, axis, rotation);
                        assert_eq!(at_once, turned, "{offset:?}, {rotation:?}, {axis:?}");
                        turned = system.rotate(turned, axis, step);
                    }
                    assert_eq!(turned, offset, "{axis:?}");
                }
            }
        }
        for (index, &rotation) in turns.iter().enumerate() {
            assert_eq!(rotation.index(), index);
            assert_eq!(rotation.next(), rotation.rotated(step));
            assert_eq!(
                rotation.opposite(),
                rotation.rotated(turns[turns.len() / 2])
            );
            for (other_index, &other) in turns.iter().enumerate() {
                let sum = turns[(index + other_index) % turns.len()];
                assert_eq!(rotation.rotated(other), sum);
            }
            let angle = std::f32::consts::TAU * index as f32 / turns.len() as f32;
            assert!((rotation.rad() - angle).abs() < 0.0001);
            let rotation: GridRotation = rotation.into();
            assert!((rotation.rad() - angle).abs() < 0.0001, "{rotation:?}");
        }
    }
    check(Cartesian2D);
    check(Cartesian3D);
    check(Hex2D);
    check(Hex3D);
}
