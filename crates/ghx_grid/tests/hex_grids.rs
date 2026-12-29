//! What is specific to hex grids, in 2D and 3D.

#![cfg(test)]

use ghx_grid::cartesian::rotation::CartesianRotation;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::direction::GridDirection;
use ghx_grid::grid::CellIndex;
use ghx_grid::hex::axial_position::AxialPosition;
use ghx_grid::hex::coordinates::{Hex2D, Hex3D, HexCoordinates};
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::hex::rotation::HexRotation;
use ghx_grid::position::{CellPosition, GridDelta};
use ghx_grid::regular_grid::{OddRowCountError, RegularGrid};
use ghx_grid::rotation::{GridRotation, Rotation};

/// The height of one row, for cells that are 1 wide.
const ROW_HEIGHT: f32 = 0.866_025_4;

/// Returns the centre of a cell that is 1 wide, in right-handed coordinates.
fn centre_2d(pos: CellPosition) -> [f32; 3] {
    let shift = (pos.y % 2) as f32 / 2.0;
    [
        pos.x as f32 + shift,
        pos.y as f32 * ROW_HEIGHT,
        pos.z as f32,
    ]
}

fn centre_3d(pos: CellPosition) -> [f32; 3] {
    let [x, y, z] = centre_2d(CellPosition::new(pos.x, pos.z, pos.y));
    [x, z, y]
}

fn offset_between(from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
}

/// Turns a point around Z, counter-clockwise when Z points towards the viewer.
fn turn_around_z([x, y, z]: [f32; 3], angle: f32) -> [f32; 3] {
    let (sin, cos) = angle.sin_cos();
    [x * cos - y * sin, x * sin + y * cos, z]
}

/// Turns a point around Y, counter-clockwise when Y points towards the viewer.
fn turn_around_y([x, y, z]: [f32; 3], angle: f32) -> [f32; 3] {
    let (sin, cos) = angle.sin_cos();
    [x * cos + z * sin, y, z * cos - x * sin]
}

fn assert_near(point: [f32; 3], expected: [f32; 3]) {
    let is_near = point
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 0.001);
    assert!(is_near, "{point:?} is not {expected:?}");
}

fn moved(from: CellPosition, delta: GridDelta) -> CellPosition {
    CellPosition {
        x: from.x.checked_add_signed(delta.dx).unwrap(),
        y: from.y.checked_add_signed(delta.dy).unwrap(),
        z: from.z.checked_add_signed(delta.dz).unwrap(),
    }
}

#[test]
fn each_side_points_60_degrees_further() {
    for (row, layer) in [(4, 1), (5, 1)] {
        let (in_2d, in_3d) = (
            CellPosition::new(4, row, 0),
            CellPosition::new(4, layer, row),
        );
        for (&side, &rotation) in Hex2D.directions().iter().zip(HexRotation::ALL) {
            let to = moved(in_2d, Hex2D.delta(in_2d, side, 1));
            let expected = turn_around_z([1.0, 0.0, 0.0], rotation.rad());
            assert_near(offset_between(centre_2d(in_2d), centre_2d(to)), expected);

            let to = moved(in_3d, Hex3D.delta(in_3d, side, 1));
            let expected = turn_around_y([1.0, 0.0, 0.0], rotation.rad());
            assert_near(offset_between(centre_3d(in_3d), centre_3d(to)), expected);
        }
        let up = moved(in_3d, Hex3D.delta(in_3d, HexDirection::Up, 1));
        assert_eq!(up, CellPosition::new(4, layer + 1, row));
        let down = moved(in_3d, Hex3D.delta(in_3d, HexDirection::Down, 1));
        assert_eq!(down, CellPosition::new(4, layer - 1, row));
    }
}

/// Returns where an offset leads in the world, from a cell in the middle of a 2D grid.
fn world_offset_2d(row: u32, offset: GridDelta) -> [f32; 3] {
    let anchor = CellPosition::new(20, row, 20);
    let to = moved(anchor, Hex2D.offset_at(anchor, offset));
    offset_between(centre_2d(anchor), centre_2d(to))
}

/// Returns where an offset leads in the world, from a cell in the middle of a 3D grid.
fn world_offset_3d(row: u32, offset: GridDelta) -> [f32; 3] {
    let anchor = CellPosition::new(20, 20, row);
    let to = moved(anchor, Hex3D.offset_at(anchor, offset));
    offset_between(centre_3d(anchor), centre_3d(to))
}

fn small_offsets() -> impl Iterator<Item = GridDelta> {
    (-3..=3).flat_map(|dx| {
        (-3..=3).flat_map(move |dy| (-3..=3).map(move |dz| GridDelta::new(dx, dy, dz)))
    })
}

#[test]
fn an_offset_has_the_same_shape_on_odd_and_even_rows() {
    for offset in small_offsets() {
        assert_near(world_offset_2d(21, offset), world_offset_2d(20, offset));
        assert_near(world_offset_3d(21, offset), world_offset_3d(20, offset));
        let anchor = CellPosition::new(20, 20, 20);
        assert_eq!(Hex2D.offset_at(anchor, offset), offset);
        assert_eq!(Hex3D.offset_at(anchor, offset), offset);
    }
}

#[test]
fn an_offset_turns_as_in_the_world() {
    for offset in small_offsets() {
        for &rotation in HexRotation::ALL {
            for (axis, angle) in [
                (HexDirection::Up, rotation.rad()),
                (HexDirection::Down, -rotation.rad()),
            ] {
                let turned = world_offset_2d(20, Hex2D.rotate(offset, axis, rotation));
                assert_near(turned, turn_around_z(world_offset_2d(20, offset), angle));
                let turned = world_offset_3d(20, Hex3D.rotate(offset, axis, rotation));
                assert_near(turned, turn_around_y(world_offset_3d(20, offset), angle));
            }
            for &side in Hex2D.directions() {
                assert_eq!(Hex2D.rotate(offset, side, rotation), offset);
                assert_eq!(Hex3D.rotate(offset, side, rotation), offset);
            }
        }
    }
}

#[test]
fn a_rotation_follows_the_directions_around_its_axis() {
    let origin = CellPosition::default();
    for axis in [HexDirection::Up, HexDirection::Down] {
        let basis = axis.rotation_basis();
        assert_eq!(basis.len(), 6);
        for (start, &side) in basis.iter().enumerate() {
            for (turns, &rotation) in HexRotation::ALL.iter().enumerate() {
                let expected = basis[(start + turns) % 6];
                let turned = Hex2D.rotate(Hex2D.delta(origin, side, 1), axis, rotation);
                assert_eq!(turned, Hex2D.delta(origin, expected, 1));
                let turned = Hex3D.rotate(Hex3D.delta(origin, side, 1), axis, rotation);
                assert_eq!(turned, Hex3D.delta(origin, expected, 1));
            }
        }
    }
    for &side in Hex2D.directions() {
        assert!(side.rotation_basis().is_empty());
    }
    assert_eq!(Hex2D.up(), HexDirection::Up);
    assert_eq!(Hex3D.up(), HexDirection::Up);
}

#[test]
fn directions_are_listed_by_index() {
    assert_eq!(Hex2D.directions(), &Hex3D.directions()[..6]);
    for (index, &direction) in Hex3D.directions().iter().enumerate() {
        assert_eq!(direction.index().get(), index);
        assert_ne!(direction.opposite(), direction);
        assert_eq!(direction.opposite().opposite(), direction);
    }
    assert_eq!(Hex2D.directions_count(), 6);
    assert_eq!(Hex3D.directions_count(), 8);
}

#[test]
fn neighbours_depend_on_the_parity_of_the_row() {
    // Rows of 4 cells. The odd rows are shifted to the right.
    let grid = RegularGrid::new_hex_2d(4, 4);
    let neighbours = |index| {
        let neighbours = grid.neighbours(CellIndex::new(index));
        neighbours.map(CellIndex::get).collect::<Vec<_>>()
    };
    assert_eq!(neighbours(5), [6, 10, 9, 4, 1, 2]);
    assert_eq!(neighbours(9), [10, 13, 12, 8, 4, 5]);
    assert_eq!(neighbours(0), [1, 4]);

    // Around the top and the bottom edge, and the left and right one.
    let grid = grid.looping_x().looping_y().unwrap();
    let neighbours = |index| {
        let neighbours = grid.neighbours(CellIndex::new(index));
        neighbours.map(CellIndex::get).collect::<Vec<_>>()
    };
    assert_eq!(neighbours(0), [1, 4, 7, 3, 15, 12]);

    // In 3D, the next row is lower.
    let grid = RegularGrid::new_hex_3d(4, 2, 4);
    let cell = grid.index_from_coords(1, 0, 1).unwrap();
    let mut neighbours = [None; 8];
    grid.neighbours_by_direction(cell, &mut neighbours);
    let at = |x, y, z| grid.index_from_coords(x, y, z);
    let expected = [
        at(2, 0, 1),
        at(2, 0, 0),
        at(1, 0, 0),
        at(0, 0, 1),
        at(1, 0, 2),
        at(2, 0, 2),
        at(1, 1, 1),
        None,
    ];
    assert_eq!(neighbours, expected);
}

#[test]
fn a_step_always_adds_the_same_axial_coordinates() {
    fn check<C: HexCoordinates>(system: C, grid: &RegularGrid<C>) {
        for &direction in system.directions() {
            let mut steps = Vec::new();
            for from in grid.positions() {
                let axial = system.axial_from_pos(from);
                assert_eq!(system.pos_from_axial(axial), Some(from));
                if let Some(to) = grid.step(from, direction) {
                    let to = system.axial_from_pos(to);
                    steps.push((to.q - axial.q, to.r - axial.r, to.layer - axial.layer));
                }
            }
            steps.dedup();
            assert_eq!(steps.len(), 1, "{direction:?}: {steps:?}");
        }
    }
    check(Hex2D, &RegularGrid::new_hex_2d(5, 6));
    check(Hex3D, &RegularGrid::new_hex_3d(5, 3, 6));

    let axial = Hex2D.axial_from_pos(CellPosition::new(0, 5, 0));
    assert_eq!(axial, AxialPosition::new(-2, 5, 0));
    let axial = Hex3D.axial_from_pos(CellPosition::new(3, 7, 4));
    assert_eq!(axial, AxialPosition::new(1, 4, 7));
    for (q, r, layer) in [(-1, 1, 0), (0, -1, 0), (0, 0, -1)] {
        let axial = AxialPosition::new(q, r, layer);
        assert_eq!(Hex2D.pos_from_axial(axial), None);
        assert_eq!(Hex3D.pos_from_axial(axial), None);
    }
}

#[test]
fn an_odd_number_of_rows_cannot_loop() {
    let error = RegularGrid::new_hex_2d(4, 3).looping_y().unwrap_err();
    assert_eq!(error, OddRowCountError { row_count: 3 });
    let message = "the rows of a hex grid can only loop if their number is even, but there are 3";
    assert_eq!(error.to_string(), message);
    let grid = RegularGrid::new_hex_3d(4, 2, 5);
    assert_eq!(grid.looping_z().unwrap_err().row_count, 5);
}

#[test]
fn extreme_values_do_not_overflow() {
    let size = i32::MAX.unsigned_abs() - 1;
    let grid = RegularGrid::new_hex_2d(size, 1).looping_x();
    let last = CellPosition::new_xy(size - 1, 0);
    assert_eq!(grid.distance(CellPosition::default(), last), 1);
    let limits = GridDelta::new(i32::MIN, i32::MIN, i32::MIN);
    let corner = CellPosition::new(u32::MAX, u32::MAX, u32::MAX);
    for &direction in Hex3D.directions() {
        for units in [i32::MIN, i32::MAX] {
            let there = Hex3D.delta(corner, direction, units);
            let back = Hex3D.delta(corner, direction.opposite(), units);
            assert_eq!(there.dz, -back.dz);
        }
    }
    assert_eq!(Hex3D.distance(corner, limits), u32::MAX);
    let turned = Hex2D.rotate(limits, HexDirection::Up, HexRotation::Rot60);
    assert_eq!(turned.dy, i32::MIN);
    let axial = Hex3D.axial_from_pos(corner);
    assert_eq!(axial, AxialPosition::new(i32::MAX, i32::MAX, i32::MAX));
    let max = i32::MAX.unsigned_abs();
    let pos = CellPosition::new(max + max / 2, max, max);
    assert_eq!(Hex3D.pos_from_axial(axial), Some(pos));
}

#[test]
fn a_grid_rotation_has_the_angle_of_its_kind() {
    let square = GridRotation::from(CartesianRotation::Rot90);
    let hex = GridRotation::from(HexRotation::Rot60);
    assert_eq!(square.rad(), std::f32::consts::FRAC_PI_2);
    assert_eq!(hex.rad(), std::f32::consts::FRAC_PI_3);
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    fn check<T>(value: &T, json: &str)
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        assert_eq!(serde_json::to_string(value).unwrap(), json);
        assert_eq!(&serde_json::from_str::<T>(json).unwrap(), value);
    }
    check(
        &Hex3D.directions().to_vec(),
        r#"["Side0","Side1","Side2","Side3","Side4","Side5","Up","Down"]"#,
    );
    check(
        &HexRotation::ALL.to_vec(),
        r#"["Rot0","Rot60","Rot120","Rot180","Rot240","Rot300"]"#,
    );
    let hex = GridRotation::Hex(HexRotation::Rot60);
    check(&hex, r#"{"Hex":"Rot60"}"#);
    let square = GridRotation::Square(CartesianRotation::Rot90);
    check(&square, r#"{"Square":"Rot90"}"#);
    check(&AxialPosition::new(-1, 2, 3), r#"{"q":-1,"r":2,"layer":3}"#);
    check(&(Hex2D, Hex3D), "[null,null]");
}

#[cfg(feature = "serde")]
#[test]
fn a_grid_with_an_odd_number_of_looping_rows_is_not_read() {
    let looping = |json: String, axis: &str| {
        let from = format!(r#""looping_{axis}":false"#);
        let changed = json.replace(&from, &format!(r#""looping_{axis}":true"#));
        assert_ne!(changed, json);
        changed
    };
    let read_2d = |rows, axis: &str| {
        let json = serde_json::to_string(&RegularGrid::new_hex_2d(4, rows)).unwrap();
        serde_json::from_str::<RegularGrid<Hex2D>>(&looping(json, axis))
    };
    let read_3d = |rows, axis: &str| {
        let json = serde_json::to_string(&RegularGrid::new_hex_3d(4, 3, rows)).unwrap();
        serde_json::from_str::<RegularGrid<Hex3D>>(&looping(json, axis))
    };
    let expected = RegularGrid::new_hex_2d(4, 2).looping_y().unwrap();
    assert_eq!(read_2d(2, "y").unwrap(), expected);
    let expected = RegularGrid::new_hex_3d(4, 3, 2).looping_z().unwrap();
    assert_eq!(read_3d(2, "z").unwrap(), expected);
    assert!(read_2d(3, "x").is_ok());
    assert!(read_3d(3, "y").is_ok());
    for error in [read_2d(3, "y").unwrap_err(), read_3d(3, "z").unwrap_err()] {
        assert!(error.to_string().contains("but there are 3"), "{error}");
    }
}
