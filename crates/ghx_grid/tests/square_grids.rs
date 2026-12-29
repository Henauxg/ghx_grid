//! The behavior of square grids, in 2D and 3D.

#![cfg(test)]

use std::collections::HashSet;
use std::f32::consts::PI;

use ghx_grid::cartesian::coordinates::{Cartesian2D, Cartesian3D};
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::cartesian::rotation::CartesianRotation;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::direction::GridDirection;
#[cfg(feature = "serde")]
use ghx_grid::edge_data::EdgeData;
use ghx_grid::grid::CellIndex;
use ghx_grid::grid_data::GridData;
use ghx_grid::position::{CellPosition, GridDelta};
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::rotation::Rotation;

const DIRECTIONS: [CartesianDirection; 6] = [
    CartesianDirection::XForward,
    CartesianDirection::YForward,
    CartesianDirection::XBackward,
    CartesianDirection::YBackward,
    CartesianDirection::ZForward,
    CartesianDirection::ZBackward,
];

#[test]
fn indices_follow_x_then_y_then_z() {
    let grid = RegularGrid::new_cartesian_3d(3, 4, 5);
    assert_eq!(grid.cell_count(), 60);
    assert!(grid.indexes().map(CellIndex::get).eq(0..60));
    assert_eq!(CellIndex::new(7).to_string(), "7");
    let mut indexes = grid.indexes();
    for z in 0..5 {
        for y in 0..4 {
            for x in 0..3 {
                let pos = CellPosition::new(x, y, z);
                let expected = indexes.next().unwrap();
                assert_eq!(grid.index_from_pos(pos), Some(expected));
                assert_eq!(grid.index_from_coords(x, y, z), Some(expected));
                assert_eq!(grid.index_from_pos_unchecked(pos), expected);
                assert_eq!(grid.pos_from_index(expected), Some(pos));
            }
        }
    }
}

#[test]
fn a_step_stops_at_the_edge() {
    let grid = RegularGrid::new_cartesian_3d(3, 4, 5);
    let step = |x, y, z, direction| {
        let next = grid.step(CellPosition::new(x, y, z), direction);
        next.map(|pos| (pos.x, pos.y, pos.z))
    };
    assert_eq!(step(1, 1, 1, CartesianDirection::XForward), Some((2, 1, 1)));
    assert_eq!(
        step(1, 1, 1, CartesianDirection::XBackward),
        Some((0, 1, 1))
    );
    assert_eq!(step(1, 1, 1, CartesianDirection::YForward), Some((1, 2, 1)));
    assert_eq!(
        step(1, 1, 1, CartesianDirection::YBackward),
        Some((1, 0, 1))
    );
    assert_eq!(step(1, 1, 1, CartesianDirection::ZForward), Some((1, 1, 2)));
    assert_eq!(
        step(1, 1, 1, CartesianDirection::ZBackward),
        Some((1, 1, 0))
    );
    assert_eq!(step(2, 3, 4, CartesianDirection::XForward), None);
    assert_eq!(step(2, 3, 4, CartesianDirection::YForward), None);
    assert_eq!(step(2, 3, 4, CartesianDirection::ZForward), None);
    assert_eq!(step(0, 0, 0, CartesianDirection::XBackward), None);
    assert_eq!(step(0, 0, 0, CartesianDirection::YBackward), None);
    assert_eq!(step(0, 0, 0, CartesianDirection::ZBackward), None);
}

#[test]
fn a_step_continues_on_the_other_side_of_a_looping_axis() {
    let grid = RegularGrid::new_cartesian_3d(3, 4, 5)
        .looping_x()
        .looping_z();
    let looping = |grid: &RegularGrid<Cartesian3D>| {
        [
            grid.is_looping_x(),
            grid.is_looping_y(),
            grid.is_looping_z(),
        ]
    };
    assert_eq!(looping(&grid), [true, false, true]);
    let still = RegularGrid::new_cartesian_3d(3, 4, 5);
    assert_eq!(looping(&still.clone().looping_x()), [true, false, false]);
    assert_eq!(looping(&still.looping_y()), [false, true, false]);
    let step = |pos, direction| grid.step(pos, direction);
    let first = CellPosition::new(0, 0, 0);
    let last = CellPosition::new(2, 3, 4);
    assert_eq!(
        step(first, CartesianDirection::XBackward),
        Some((2, 0, 0).into())
    );
    assert_eq!(step(first, CartesianDirection::YBackward), None);
    assert_eq!(
        step(first, CartesianDirection::ZBackward),
        Some((0, 0, 4).into())
    );
    assert_eq!(
        step(last, CartesianDirection::XForward),
        Some((0, 3, 4).into())
    );
    assert_eq!(step(last, CartesianDirection::YForward), None);
    assert_eq!(
        step(last, CartesianDirection::ZForward),
        Some((2, 3, 0).into())
    );
}

#[test]
fn several_units_move_as_far() {
    let grid = RegularGrid::new_cartesian_2d(8, 4).looping_x();
    let from = CellPosition::new_xy(6, 1);
    let step_by = |direction, units| {
        let next = grid.step_by(from, direction, units)?;
        grid.index_from_pos(next).map(CellIndex::get)
    };
    assert_eq!(step_by(CartesianDirection::XForward, 3), Some(9));
    assert_eq!(step_by(CartesianDirection::XForward, -7), Some(15));
    assert_eq!(step_by(CartesianDirection::XBackward, 6), Some(8));
    assert_eq!(step_by(CartesianDirection::YForward, 2), Some(30));
    assert_eq!(step_by(CartesianDirection::YForward, 3), None);
    assert_eq!(step_by(CartesianDirection::YBackward, 0), Some(14));
}

#[test]
fn a_delta_can_cross_several_axes() {
    let grid = RegularGrid::new_cartesian_3d(4, 4, 4).looping_y();
    let from = CellPosition::new(1, 1, 1);
    let next = |dx, dy, dz| grid.offset(from, GridDelta::new(dx, dy, dz));
    assert_eq!(next(2, -2, 1), Some((3, 3, 2).into()));
    assert_eq!(next(3, 0, 0), None);
}

#[test]
fn neighbours_are_ordered_by_direction() {
    let grid = RegularGrid::new_cartesian_2d(3, 3).looping_y();
    let mut neighbours = vec![None; grid.directions_count()];
    grid.neighbours_by_direction(CellIndex::new(0), &mut neighbours);
    let expected = [Some(1), Some(3), None, Some(6)];
    assert_eq!(neighbours, expected.map(|next| next.map(CellIndex::new)));

    let grid = RegularGrid::new_cartesian_3d(3, 3, 3);
    let mut neighbours = vec![None; grid.directions_count()];
    grid.neighbours_by_direction(CellIndex::new(13), &mut neighbours);
    let expected = [14, 16, 12, 10, 22, 4];
    assert_eq!(neighbours, expected.map(|next| Some(CellIndex::new(next))));
}

#[test]
fn an_approximate_direction_looks_at_x_first_then_y() {
    let grid = RegularGrid::new_cartesian_3d(3, 3, 3);
    let direction = |from: (u32, u32, u32), to: (u32, u32, u32)| {
        let index = |pos: (u32, u32, u32)| grid.index_from_pos(pos.into()).unwrap();
        grid.direction(index(from), index(to))
    };
    assert_eq!(
        direction((1, 1, 1), (2, 0, 0)),
        Some(CartesianDirection::XForward)
    );
    assert_eq!(
        direction((1, 1, 1), (0, 2, 2)),
        Some(CartesianDirection::XBackward)
    );
    assert_eq!(
        direction((1, 1, 1), (1, 2, 0)),
        Some(CartesianDirection::YForward)
    );
    assert_eq!(
        direction((1, 1, 1), (1, 0, 2)),
        Some(CartesianDirection::YBackward)
    );
    assert_eq!(
        direction((1, 1, 1), (1, 1, 2)),
        Some(CartesianDirection::ZForward)
    );
    assert_eq!(
        direction((1, 1, 1), (1, 1, 0)),
        Some(CartesianDirection::ZBackward)
    );
    assert_eq!(direction((1, 1, 1), (1, 1, 1)), None);
    let (first, outside) = (CellIndex::new(0), CellIndex::new(27));
    assert_eq!(grid.direction(first, outside), None);
    assert_eq!(grid.direction(outside, first), None);
}

#[test]
fn opposite_directions_come_in_pairs() {
    for direction in DIRECTIONS {
        assert_ne!(direction.opposite(), direction);
        assert_eq!(direction.opposite().opposite(), direction);
        let basis = direction.rotation_basis();
        assert_eq!(basis.len(), 4);
        assert_eq!(basis[0].opposite(), basis[2]);
        assert_eq!(basis[1].opposite(), basis[3]);
        assert!(!basis.contains(&direction));
        // Seen from the other side, the same rotation turns the other way.
        let mut other: Vec<CartesianDirection> = direction.opposite().rotation_basis().to_vec();
        other.reverse();
        let start = other.iter().position(|&one| one == basis[0]).unwrap();
        other.rotate_left(start);
        assert_eq!(other, basis);
    }
}

#[test]
fn a_value_is_set_on_a_plane_or_a_line() {
    type Flags = GridData<Cartesian3D, bool, RegularGrid<Cartesian3D>>;

    let grid = RegularGrid::new_cartesian_3d(3, 4, 5);
    let all: Vec<CellPosition> = grid.positions().collect();
    let check = |name: &str, set: &dyn Fn(&mut Flags), is_in: &dyn Fn(&CellPosition) -> bool| {
        let mut data = grid.new_grid_data(false);
        set(&mut data);
        let expected: Vec<bool> = all.iter().map(is_in).collect();
        assert_eq!(data.as_slice(), expected, "{name}");
    };
    check("x", &|data| data.set_all_x(1, true), &|pos| pos.x == 1);
    check("y", &|data| data.set_all_y(2, true), &|pos| pos.y == 2);
    check("z", &|data| data.set_all_z(3, true), &|pos| pos.z == 3);
    check("xy", &|data| data.set_all_xy(1, 2, true), &|pos| {
        pos.x == 1 && pos.y == 2
    });
    check("xz", &|data| data.set_all_xz(1, 3, true), &|pos| {
        pos.x == 1 && pos.z == 3
    });
    check("yz", &|data| data.set_all_yz(2, 3, true), &|pos| {
        pos.y == 2 && pos.z == 3
    });
}

#[test]
fn a_flood_fill_stops_at_the_walls() {
    let map = ["..#..", "..#..", "###..", "....."];
    let fill = |is_looping| {
        let mut grid = RegularGrid::new_cartesian_2d(5, 4);
        if is_looping {
            grid = grid.looping_x();
        }
        let mut data = grid.new_grid_data('.');
        for (y, row) in (0..).zip(map) {
            for (x, cell) in (0..).zip(row.chars()) {
                assert!(data.set((x, y), cell));
            }
        }
        let mut changes = 0;
        let start = CellPosition::new_xy(0, 0);
        data.flood_fill(
            start,
            |cell| *cell == '.',
            |cell| {
                *cell = 'o';
                changes += 1;
            },
        );
        let filled = data.iter_with_index().filter(|&(_, &cell)| cell == 'o');
        let filled: HashSet<usize> = filled.map(|(index, _)| index.get()).collect();
        // Each cell is changed once.
        assert_eq!(filled.len(), changes);
        filled
    };
    assert_eq!(fill(false), HashSet::from([0, 1, 5, 6]));
    // Around the edge, the right side is connected.
    assert_eq!(fill(true).len(), 15);
}

#[test]
fn data_starts_with_one_value_everywhere() {
    let grid = RegularGrid::new_cartesian_2d(2, 3);
    let mut data = grid.new_grid_data(7);
    assert_eq!(data.iter().copied().collect::<Vec<_>>(), [7; 6]);
    assert!(data.set((1, 2), 1));
    assert!(data.set(CellIndex::new(0), 2));
    assert_eq!(data.iter().copied().collect::<Vec<_>>(), [2, 7, 7, 7, 7, 1]);
    assert_eq!(data.get(CellPosition::new_xy(1, 2)), Some(&1));
    data.fill(3);
    assert_eq!(data.iter().copied().collect::<Vec<_>>(), [3; 6]);
    assert!(grid.default_grid_data::<u8>().iter().all(|&cell| cell == 0));
}

#[test]
fn a_long_move_goes_around_a_looping_axis_several_times() {
    let grid = RegularGrid::new_cartesian_2d(8, 4).looping_x();
    let x_after = |x, units| {
        let from = CellPosition::new_xy(x, 0);
        let next = grid.step_by(from, CartesianDirection::XForward, units);
        next.map(|pos| pos.x)
    };
    assert_eq!(x_after(0, -9), Some(7));
    assert_eq!(x_after(0, 17), Some(1));
    // 2^31 is a multiple of 8.
    assert_eq!(x_after(3, i32::MIN), Some(3));
    assert_eq!(x_after(0, i32::MAX), Some(7));
    let backward = |units| {
        let start = CellPosition::new_xy(0, 0);
        let next = grid.step_by(start, CartesianDirection::XBackward, units);
        next.map(|pos| pos.x)
    };
    assert_eq!(backward(i32::MAX), Some(1));
    // `i32::MIN` has no opposite, so the move ends one cell too early.
    assert_eq!(backward(i32::MIN), Some(7));
    let up = |units| grid.step_by((0, 0).into(), CartesianDirection::YBackward, units);
    assert_eq!(up(i32::MIN), None);
    assert_eq!(up(i32::MAX), None);
}

#[test]
fn a_cell_outside_the_grid_is_not_found() {
    // The axes that loop change the moves, not the positions that exist.
    let grid = RegularGrid::new_cartesian_3d(3, 4, 5).looping_x();
    let mut data = grid.new_grid_data(0);
    for (x, y, z) in [(3, 0, 0), (0, 4, 0), (0, 0, 5), (u32::MAX, 0, 0)] {
        let pos = CellPosition::new(x, y, z);
        assert!(!grid.contains(pos));
        assert_eq!(grid.index_from_pos(pos), None);
        assert_eq!(grid.index_from_coords(x, y, z), None);
        assert_eq!(data.get(pos), None);
        assert_eq!(data.get((x, y, z)), None);
        assert_eq!(data.get_mut(pos), None);
        assert!(!data.set(pos, 1));
        for direction in DIRECTIONS {
            assert_eq!(grid.step(pos, direction), None);
        }
    }
    assert!(grid.contains(CellPosition::new(2, 3, 4)));
    let outside = CellIndex::new(60);
    assert_eq!(grid.pos_from_index(outside), None);
    assert_eq!(data.get(outside), None);
    assert!(!data.set(outside, 1));
    assert!(data.set(CellIndex::new(59), 0));

    data.set_all_x(3, 1);
    data.set_all_xy(0, 4, 1);
    data.set_all_yz(0, 5, 1);
    assert!(data.iter().all(|&cell| cell == 0));

    let mut neighbours = [Some(CellIndex::new(7)); 6];
    grid.neighbours_by_direction(outside, &mut neighbours);
    assert_eq!(neighbours, [None; 6]);
    assert_eq!(grid.neighbours(outside).count(), 0);
}

#[test]
fn a_grid_without_cells_has_no_position() {
    for grid in [
        RegularGrid::new_cartesian_3d(0, 2, 2),
        RegularGrid::new_cartesian_3d(2, 0, 2),
        RegularGrid::new_cartesian_3d(2, 2, 0),
    ] {
        let grid = grid.looping_x().looping_y().looping_z();
        assert_eq!(grid.cell_count(), 0);
        let first = CellIndex::new(0);
        assert_eq!(grid.pos_from_index(first), None);
        assert_eq!(grid.index_from_coords(0, 0, 0), None);
        assert_eq!(grid.neighbours(first).count(), 0);
        let start = CellPosition::default();
        let along_z = grid.walk(start, CartesianDirection::ZForward);
        assert_eq!(along_z.count(), 0);
        assert_eq!(grid.new_grid_data(1).iter().count(), 0);
    }
}

#[test]
fn neighbours_leave_out_the_directions_without_a_cell() {
    let grid = RegularGrid::new_cartesian_2d(3, 3);
    let neighbours = |index| {
        let neighbours = grid.neighbours(CellIndex::new(index));
        neighbours.map(CellIndex::get).collect::<Vec<_>>()
    };
    assert_eq!(neighbours(0), [1, 3]);
    assert_eq!(neighbours(4), [5, 7, 3, 1]);
    assert_eq!(neighbours(8), [7, 5]);

    // The buffer is too short for the last two directions.
    let mut buffer = [None; 2];
    grid.neighbours_by_direction(CellIndex::new(4), &mut buffer);
    assert_eq!(buffer, [5, 7].map(|next| Some(CellIndex::new(next))));
}

#[test]
fn a_walk_ends_at_the_edge_or_where_it_started() {
    let grid = RegularGrid::new_cartesian_2d(4, 3).looping_x();
    let walk = |x, y, direction| {
        let cells = grid.walk(CellPosition::new_xy(x, y), direction);
        cells.map(|pos| (pos.x, pos.y)).collect::<Vec<_>>()
    };
    assert_eq!(walk(1, 0, CartesianDirection::YForward), [(1, 1), (1, 2)]);
    assert_eq!(walk(1, 0, CartesianDirection::YBackward), []);
    let around = [(0, 1), (3, 1), (2, 1)];
    assert_eq!(walk(1, 1, CartesianDirection::XBackward), around);
    assert_eq!(walk(4, 1, CartesianDirection::XBackward), []);

    let single = RegularGrid::new_cartesian_2d(1, 1).looping_x();
    let cells = single.walk((0, 0).into(), CartesianDirection::XForward);
    assert_eq!(cells.count(), 0);
}

#[test]
fn a_distance_can_be_as_long_as_an_i32() {
    let size = i32::MAX.unsigned_abs();
    let grid = RegularGrid::new_cartesian_2d(size, 1);
    let last = CellPosition::new_xy(size - 1, 0);
    assert_eq!(grid.distance(CellPosition::default(), last), size - 1);
    assert_eq!(grid.distance(last, CellPosition::default()), size - 1);
}

#[test]
fn the_default_rotation_axis_is_z_in_2d_and_y_in_3d() {
    assert_eq!(Cartesian2D.up(), CartesianDirection::ZForward);
    assert_eq!(Cartesian3D.up(), CartesianDirection::YForward);
}

#[test]
fn an_offset_is_the_same_from_every_cell() {
    let offset = GridDelta::new(1, -2, 3);
    for anchor in [CellPosition::new(0, 0, 0), CellPosition::new(4, 5, 6)] {
        assert_eq!(Cartesian2D.offset_at(anchor, offset), offset);
        assert_eq!(Cartesian3D.offset_at(anchor, offset), offset);
    }
    assert_eq!(offset * -2, GridDelta::new(-2, 4, -6));
    let limits = GridDelta::new(i32::MAX, i32::MIN, 0);
    assert_eq!(limits * 2, limits);
}

#[test]
fn a_rotation_follows_the_directions_around_its_axis() {
    let origin = CellPosition::default();
    let offset = |direction, units| Cartesian3D.delta(origin, direction, units);
    for axis in DIRECTIONS {
        let basis = axis.rotation_basis();
        for (turns, &rotation) in CartesianRotation::ALL.iter().enumerate() {
            for (start, &direction) in basis.iter().enumerate() {
                let turned = Cartesian3D.rotate(offset(direction, 3), axis, rotation);
                let expected = basis[(start + turns) % basis.len()];
                assert_eq!(turned, offset(expected, 3), "{direction:?}, {axis:?}");
            }
            let along = Cartesian3D.rotate(offset(axis, 2), axis, rotation);
            assert_eq!(along, offset(axis, 2));
        }
    }
    // Counter-clockwise in right-handed coordinates.
    let offset = GridDelta::new(1, 2, 3);
    let quarter = |axis| Cartesian3D.rotate(offset, axis, CartesianRotation::Rot90);
    let [x, y, z] = [
        CartesianDirection::XForward,
        CartesianDirection::YForward,
        CartesianDirection::ZForward,
    ];
    assert_eq!(quarter(x), GridDelta::new(1, -3, 2));
    assert_eq!(quarter(y), GridDelta::new(3, 2, -1));
    assert_eq!(quarter(z), GridDelta::new(-2, 1, 3));
    assert_eq!(quarter(x.opposite()), GridDelta::new(1, 3, -2));
    assert_eq!(quarter(y.opposite()), GridDelta::new(-3, 2, 1));
    assert_eq!(quarter(z.opposite()), GridDelta::new(2, -1, 3));
    // Counter-clockwise around Z, X+ turns to Y+.
    let turned = Cartesian2D.rotate(
        GridDelta::new(2, 1, 0),
        Cartesian2D.up(),
        CartesianRotation::Rot90,
    );
    assert_eq!(turned, GridDelta::new(-1, 2, 0));
}

#[test]
fn quarter_turns_add_up() {
    for (index, &rotation) in CartesianRotation::ALL.iter().enumerate() {
        assert_eq!(rotation.index(), index);
        assert_eq!(rotation.rad(), index as f32 * PI / 2.0);
        assert_eq!(rotation.next(), rotation.rotated(CartesianRotation::Rot90));
        assert_eq!(
            rotation.opposite(),
            rotation.rotated(CartesianRotation::Rot180)
        );
        for (other_index, &other) in CartesianRotation::ALL.iter().enumerate() {
            let expected = CartesianRotation::ALL[(index + other_index) % 4];
            assert_eq!(rotation.rotated(other), expected);
        }
    }
    assert_eq!(CartesianRotation::default().index(), 0);
}

#[test]
fn data_gives_access_to_all_its_values() {
    let grid = RegularGrid::new_cartesian_2d(2, 2);
    let mut data = grid.default_grid_data::<u8>();
    let last = CellIndex::new(3);
    data[last] = 4;
    data.as_mut_slice()[0] = 1;
    assert_eq!(data[last], 4);
    assert_eq!(data.as_slice(), [1, 0, 0, 4]);
    assert!(data.indexes().map(CellIndex::get).eq(0..4));
    assert_eq!(data.iter_with_index().last(), Some((last, &4)));
    for value in &mut data {
        *value *= 2;
    }
    assert_eq!((&data).into_iter().sum::<u8>(), 10);
    assert_eq!(data.iter_mut().count(), 4);
    assert_eq!(data.as_slice(), [2, 0, 0, 8]);
    let texts = data.map(|value| value.to_string());
    assert_eq!(texts.as_slice(), ["2", "0", "0", "8"]);
    assert_eq!(texts.grid(), &grid);

    let next = |x, y, direction| data.get_next_in_direction((x, y).into(), direction);
    assert_eq!(next(1, 0, CartesianDirection::YForward), Some(&8));
    assert_eq!(next(1, 0, CartesianDirection::XForward), None);
}

#[test]
fn data_needs_one_value_for_each_cell() {
    let grid = RegularGrid::new_cartesian_2d(2, 2);
    let doubled = GridData::from_fn(grid.clone(), |index| index.get() * 2);
    assert_eq!(doubled.as_slice(), [0, 2, 4, 6]);
    let new = |values: &[i32]| GridData::try_new(grid.clone(), values.to_vec());
    assert_eq!(new(&[1, 2, 3, 4]).unwrap().get((0, 1)), Some(&3));
    for values in [&[1, 2, 3][..], &[1, 2, 3, 4, 5]] {
        let error = new(values).unwrap_err();
        assert_eq!((error.cell_count, error.data_len), (4, values.len()));
    }
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn an_index_outside_the_grid_panics() {
    let data = RegularGrid::new_cartesian_2d(2, 2).new_grid_data(0);
    let _ = data[CellIndex::new(4)];
}

#[test]
fn a_flood_fill_that_starts_outside_the_grid_changes_nothing() {
    let mut data = RegularGrid::new_cartesian_2d(2, 2).new_grid_data(0);
    data.flood_fill((2, 0), |&cell| cell == 0, |cell| *cell = 1);
    data.flood_fill(CellIndex::new(4), |&cell| cell == 0, |cell| *cell = 1);
    assert_eq!(data.as_slice(), [0; 4]);

    let mut empty = RegularGrid::new_cartesian_2d(0, 2).new_grid_data(0);
    empty.flood_fill((0, 0), |&cell| cell == 0, |cell| *cell = 1);
    assert!(empty.as_slice().is_empty());
}

#[cfg(feature = "serde")]
#[test]
fn data_is_read_back_from_json() {
    let grid = RegularGrid::new_cartesian_2d(2, 2).looping_x();
    let mut data = grid.new_grid_data(CartesianDirection::XForward);
    data[CellIndex::new(3)] = CartesianDirection::YBackward;
    let json = serde_json::to_string(&data).unwrap();
    let read: GridData<Cartesian2D, CartesianDirection, RegularGrid<Cartesian2D>> =
        serde_json::from_str(&json).unwrap();
    assert_eq!(read, data);

    let short = json.replacen(r#""XForward","#, "", 1);
    assert_ne!(short, json);
    let error = serde_json::from_str::<
        GridData<Cartesian2D, CartesianDirection, RegularGrid<Cartesian2D>>,
    >(&short);
    let message = error.unwrap_err().to_string();
    assert_eq!(message, "the grid has 4 cells, but there are 3 values");

    // Version 0.10 also wrote `size_xy`.
    let old = r#"{"size_x":2,"size_y":2,"size_z":1,"looping_x":true,"looping_y":false,"looping_z":false,"coord_system":null,"size_xy":4}"#;
    let read: RegularGrid<Cartesian2D> = serde_json::from_str(old).unwrap();
    assert_eq!(read, grid);
}

/// Fails with the name of the struct that is read, which some formats compare with the written one.
#[cfg(feature = "serde")]
struct StructName;

#[cfg(feature = "serde")]
impl<'de> serde::Deserializer<'de> for StructName {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom("not a struct"))
    }

    fn deserialize_struct<V: serde::de::Visitor<'de>>(
        self,
        name: &'static str,
        _: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom(name))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
    }
}

#[cfg(feature = "serde")]
#[test]
fn data_is_read_with_the_name_it_is_written_with() {
    type Data = GridData<Cartesian2D, u8, RegularGrid<Cartesian2D>>;
    let error = <Data as serde::Deserialize>::deserialize(StructName).unwrap_err();
    assert_eq!(error.to_string(), "GridData");
    type Grid = RegularGrid<Cartesian2D>;
    let error = <Grid as serde::Deserialize>::deserialize(StructName).unwrap_err();
    assert_eq!(error.to_string(), "RegularGrid");
    type Edges = EdgeData<Cartesian2D, u8>;
    let error = <Edges as serde::Deserialize>::deserialize(StructName).unwrap_err();
    assert_eq!(error.to_string(), "EdgeData");
}

/// Checks both ways, so that a new name in the code cannot change the saved format.
#[cfg(feature = "serde")]
fn check_json<T>(value: &T, json: &str)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_string(value).unwrap(), json);
    assert_eq!(&serde_json::from_str::<T>(json).unwrap(), value);
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    let data = RegularGrid::new_cartesian_3d(1, 2, 1)
        .looping_z()
        .new_grid_data(7);
    let grid = concat!(
        r#"{"size_x":1,"size_y":2,"size_z":1,"#,
        r#""looping_x":false,"looping_y":false,"looping_z":true,"coord_system":null}"#
    );
    check_json(data.grid(), grid);
    check_json(&data, &format!(r#"{{"grid":{grid},"data":[7,7]}}"#));
    check_json(&CellPosition::new(1, 2, 3), r#"{"x":1,"y":2,"z":3}"#);
    check_json(&GridDelta::new(1, -2, 3), r#"{"dx":1,"dy":-2,"dz":3}"#);
    check_json(
        &DIRECTIONS,
        r#"["XForward","YForward","XBackward","YBackward","ZForward","ZBackward"]"#,
    );
    let rotations: Vec<CartesianRotation> = CartesianRotation::ALL.to_vec();
    check_json(&rotations, r#"["Rot0","Rot90","Rot180","Rot270"]"#);
}
