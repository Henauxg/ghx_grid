//! Shapes that move and turn on square and hex grids.

#![cfg(test)]

use std::collections::HashSet;

use ghx_grid::cartesian::coordinates::Cartesian2D;
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::cartesian::rotation::CartesianRotation;
use ghx_grid::cell_shape::CellShape;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::hex::coordinates::{Hex2D, Hex3D};
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::hex::rotation::HexRotation;
use ghx_grid::position::{GridDelta, GridPosition};
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::rotation::Rotation;

/// Returns the cells that the shape covers. All of them must be in the grid, and different.
fn cells<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
    anchor: GridPosition,
    shape: &CellShape<C>,
    rotation: C::Rotation,
) -> HashSet<GridPosition> {
    let cells: Vec<_> = grid.place(anchor, shape, rotation).unwrap().collect();
    let set: HashSet<_> = cells.iter().copied().collect();
    assert_eq!(set.len(), cells.len());
    assert!(grid.place_clipped(anchor, shape, rotation).eq(cells));
    set
}

fn set_2d<const N: usize>(cells: [(u32, u32); N]) -> HashSet<GridPosition> {
    cells.into_iter().map(GridPosition::from).collect()
}

fn set_3d<const N: usize>(cells: [(u32, u32, u32); N]) -> HashSet<GridPosition> {
    cells.into_iter().map(GridPosition::from).collect()
}

#[test]
fn a_square_body_covers_the_same_cells_in_every_rotation() {
    let grid = RegularGrid::new_cartesian_2d(8, 8);
    let body = CellShape::rect(2, 2);
    for &rotation in CartesianRotation::ALL {
        assert_eq!(
            cells(&grid, GridPosition::new_xy(3, 4), &body, rotation),
            set_2d([(3, 4), (4, 4), (3, 5), (4, 5)]),
            "{rotation:?}"
        );
    }

    let grid = RegularGrid::new_cartesian_3d(8, 8, 8);
    let body = CellShape::cuboid(2, 3, 2);
    let anchor = GridPosition::new(1, 2, 3);
    let unturned = cells(&grid, anchor, &body, CartesianRotation::Rot0);
    assert_eq!(unturned.len(), 12);
    assert!(unturned.contains(&GridPosition::new(2, 4, 4)));
    for &rotation in CartesianRotation::ALL {
        assert_eq!(cells(&grid, anchor, &body, rotation), unturned);
    }
}

#[test]
fn a_box_between_two_cells_moves_towards_the_lowest_coordinates() {
    let grid = RegularGrid::new_cartesian_2d(8, 8);
    let body = CellShape::rect(2, 3);
    let anchor = GridPosition::new_xy(3, 3);
    let upright = set_2d([(3, 3), (4, 3), (3, 4), (4, 4), (3, 5), (4, 5)]);
    let lying = set_2d([(2, 3), (3, 3), (4, 3), (2, 4), (3, 4), (4, 4)]);
    let mut rotation = CartesianRotation::Rot0;
    // The second turn shows that the shape does not drift.
    for _ in 0..2 {
        for expected in [&upright, &lying, &upright, &lying] {
            assert_eq!(&cells(&grid, anchor, &body, rotation), expected);
            rotation = rotation.next();
        }
    }
}

#[test]
fn a_box_can_turn_around_its_anchor() {
    let grid = RegularGrid::new_cartesian_2d(8, 8);
    let body = CellShape::rect(3, 1).pivot_on_anchor();
    let expected = [
        [(3, 3), (4, 3), (5, 3)],
        [(3, 3), (3, 4), (3, 5)],
        [(3, 3), (2, 3), (1, 3)],
        [(3, 3), (3, 2), (3, 1)],
    ];
    for (&rotation, expected) in CartesianRotation::ALL.iter().zip(expected) {
        assert_eq!(
            cells(&grid, GridPosition::new_xy(3, 3), &body, rotation),
            set_2d(expected)
        );
    }
}

#[test]
fn a_square_3d_shape_can_turn_around_another_axis() {
    let grid = RegularGrid::new_cartesian_3d(8, 8, 8);
    let anchor = GridPosition::new(3, 3, 3);
    let body = CellShape::cuboid(2, 1, 1).pivot_on_anchor();
    assert_eq!(
        cells(&grid, anchor, &body, CartesianRotation::Rot90),
        set_3d([(3, 3, 3), (3, 3, 2)])
    );
    let body = body.with_rotation_axis(CartesianDirection::ZForward);
    assert_eq!(
        cells(&grid, anchor, &body, CartesianRotation::Rot90),
        set_3d([(3, 3, 3), (3, 4, 3)])
    );
    // A box still turns around its centre: here, a pillar falls over.
    let pillar = CellShape::cuboid(1, 3, 1).with_rotation_axis(CartesianDirection::ZForward);
    assert_eq!(
        cells(&grid, anchor, &pillar, CartesianRotation::Rot90),
        set_3d([(2, 4, 3), (3, 4, 3), (4, 4, 3)])
    );
}

#[test]
fn a_hex_radius_covers_the_cells_up_to_this_distance() {
    let grid = RegularGrid::new_hex_2d(12, 12);
    let layers = RegularGrid::new_hex_3d(12, 4, 12);
    for (radius, count) in [(0, 1), (1, 7), (2, 19), (3, 37)] {
        for row in [5, 6] {
            for &rotation in HexRotation::ALL {
                let anchor = GridPosition::new_xy(5, row);
                let body = cells(&grid, anchor, &CellShape::<Hex2D>::radius(radius), rotation);
                assert_eq!(body.len(), count);
                assert!(body
                    .iter()
                    .all(|&cell| grid.distance(anchor, cell) <= radius));

                let anchor = GridPosition::new(5, 1, row);
                let shape = CellShape::<Hex3D>::radius(radius, 2);
                let body = cells(&layers, anchor, &shape, rotation);
                assert_eq!(body.len(), 2 * count);
                for cell in body {
                    assert!((1..=2).contains(&cell.y));
                    let on_layer = GridPosition { y: 1, ..cell };
                    assert!(layers.distance(anchor, on_layer) <= radius);
                }
            }
        }
    }
}

#[test]
fn a_hex_shape_turns_from_side_to_side() {
    let start = GridPosition::default();
    let grid = RegularGrid::new_hex_2d(8, 8);
    let shape = CellShape::from_offsets([Hex2D.delta(start, HexDirection::Side0, 2)]);
    for row in [3, 4] {
        let anchor = GridPosition::new_xy(4, row);
        for (&rotation, &side) in HexRotation::ALL.iter().zip(Hex2D.directions()) {
            let expected = grid.step_by(anchor, side, 2).unwrap();
            let body = cells(&grid, anchor, &shape, rotation);
            assert_eq!(body, HashSet::from([expected]), "{side:?}");
        }
    }

    let grid = RegularGrid::new_hex_3d(8, 2, 8);
    let shape = CellShape::from_offsets([Hex3D.delta(start, HexDirection::Side0, 2)]);
    for row in [3, 4] {
        let anchor = GridPosition::new(4, 1, row);
        for (&rotation, &side) in HexRotation::ALL.iter().zip(Hex3D.directions()) {
            let expected = grid.step_by(anchor, side, 2).unwrap();
            let body = cells(&grid, anchor, &shape, rotation);
            assert_eq!(body, HashSet::from([expected]), "{side:?}");
        }
    }
}

#[test]
fn another_anchor_does_not_change_the_cells() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>, shape: &CellShape<C>) {
        let default = C::Rotation::default();
        // An offset starts from an even row, and is then converted for the row of the anchor.
        for anchor in [GridPosition::new(5, 5, 5), GridPosition::new(5, 6, 6)] {
            let covered = cells(grid, anchor, shape, default);
            for dx in -2..=2 {
                for (dy, dz) in [(-2, 1), (-1, 0), (0, -1), (1, 2), (2, -2)] {
                    let offset = GridDelta::new(dx, dy, dz);
                    let moved = grid.coord_system().offset_at(anchor, offset);
                    let new_anchor = grid.offset(anchor, moved).unwrap();
                    let shape = shape.clone().with_anchor(offset);
                    assert_eq!(cells(grid, new_anchor, &shape, default), covered);
                }
            }
        }
    }
    check(
        &RegularGrid::new_cartesian_3d(12, 12, 12),
        &CellShape::cuboid(3, 1, 2),
    );
    check(
        &RegularGrid::new_hex_3d(12, 12, 12),
        &CellShape::<Hex3D>::radius(2, 2),
    );
}

#[test]
fn a_box_turns_around_its_centre_with_any_anchor() {
    let grid = RegularGrid::new_cartesian_2d(8, 8);
    // The anchor is outside the box, below its middle.
    let body = CellShape::rect(3, 1).with_anchor(GridDelta::new(1, -1, 0));
    let anchor = GridPosition::new_xy(3, 3);
    assert_eq!(
        cells(&grid, anchor, &body, CartesianRotation::Rot0),
        set_2d([(2, 4), (3, 4), (4, 4)])
    );
    assert_eq!(
        cells(&grid, anchor, &body, CartesianRotation::Rot90),
        set_2d([(3, 3), (3, 4), (3, 5)])
    );
}

#[test]
fn a_shape_can_leave_the_grid() {
    let grid = RegularGrid::new_cartesian_2d(4, 4);
    let body = CellShape::rect(2, 2);
    let corner = GridPosition::new_xy(3, 3);
    let rotation = CartesianRotation::Rot0;
    assert!(grid.place(corner, &body, rotation).is_none());
    assert!(grid.place_clipped(corner, &body, rotation).eq([corner]));

    let outside = GridPosition::new_xy(4, 3);
    assert!(grid.place(outside, &body, rotation).is_none());
    assert_eq!(grid.place_clipped(outside, &body, rotation).count(), 0);
    let empty = CellShape::<Cartesian2D>::from_offsets([]);
    assert!(grid.place(outside, &empty, rotation).is_none());
    assert_eq!(cells(&grid, corner, &empty, rotation), HashSet::new());

    let looping = grid.looping_x().looping_y();
    assert_eq!(
        cells(&looping, corner, &body, rotation),
        set_2d([(3, 3), (0, 3), (3, 0), (0, 0)])
    );
}

#[test]
fn an_offset_given_twice_counts_once() {
    let step = GridDelta::new(1, 0, 0);
    let shape = CellShape::<Cartesian2D>::from_offsets([step, GridDelta::default(), step]);
    let expected = CellShape::from_offsets([step, GridDelta::default()]);
    assert_eq!(shape, expected);
}

#[cfg(feature = "serde")]
#[test]
fn an_offset_read_twice_counts_once() {
    let step = r#"{"dx":1,"dy":0,"dz":0}"#;
    let json = format!(r#"{{"offsets":[{step},{step}],"pivot":"Anchor","axis":"ZForward"}}"#);
    let read: CellShape<Cartesian2D> = serde_json::from_str(&json).unwrap();
    assert_eq!(read, CellShape::from_offsets([GridDelta::new(1, 0, 0)]));
}

#[test]
fn a_shape_turns_around_its_new_anchor() {
    let grid = RegularGrid::new_cartesian_2d(8, 8);
    let line = [GridDelta::default(), GridDelta::new(1, 0, 0)];
    let shape = CellShape::from_offsets(line).with_anchor(GridDelta::new(1, 0, 0));
    let anchor = GridPosition::new_xy(3, 3);
    assert_eq!(
        cells(&grid, anchor, &shape, CartesianRotation::Rot90),
        set_2d([(3, 3), (3, 2)])
    );
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    let body = CellShape::rect(1, 1);
    let json = r#"{"offsets":[{"dx":0,"dy":0,"dz":0}],"pivot":"Centre","axis":"ZForward"}"#;
    assert_eq!(serde_json::to_string(&body).unwrap(), json);
    let read: CellShape<Cartesian2D> = serde_json::from_str(json).unwrap();
    assert_eq!(read, body);

    let json = json.replace("Centre", "Anchor");
    let body = body.pivot_on_anchor();
    assert_eq!(serde_json::to_string(&body).unwrap(), json);
    let read: CellShape<Cartesian2D> = serde_json::from_str(&json).unwrap();
    assert_eq!(read, body);
}

#[cfg(feature = "serde")]
#[test]
fn a_shape_can_be_saved() {
    let body = CellShape::cuboid(1, 3, 2)
        .with_rotation_axis(CartesianDirection::XForward)
        .with_anchor(GridDelta::new(0, 1, 0));
    for body in [body.clone(), body.pivot_on_anchor()] {
        let json = serde_json::to_string(&body).unwrap();
        let read: CellShape<_> = serde_json::from_str(&json).unwrap();
        assert_eq!(read, body);
    }
}
