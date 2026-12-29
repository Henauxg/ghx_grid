//! Values on the edges between cells.

#![cfg(test)]

use std::collections::HashSet;

use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::cartesian::rotation::CartesianRotation;
use ghx_grid::cell_shape::CellShape;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::direction::GridDirection;
use ghx_grid::edge_data::EdgeData;
use ghx_grid::grid::CellIndex;
use ghx_grid::hex::coordinates::Hex2D;
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::hex::rotation::HexRotation;
use ghx_grid::obstacles;
use ghx_grid::regular_grid::RegularGrid;

/// Gives a different value to each edge from one of its cells, and reads it from the other one.
fn check_both_sides<C: CoordinateSystem>(grid: &RegularGrid<C>) {
    let mut edges = EdgeData::new(grid.clone(), 0);
    let mut edge_count = 0;
    for from in grid.indexes() {
        let pos = grid.pos_from_index(from).unwrap();
        for &direction in grid.coord_system().directions() {
            let Some(next) = grid.step(pos, direction) else {
                assert_eq!(edges.get(from, direction), None);
                assert!(!edges.set(from, direction, 1));
                continue;
            };
            if edges.get(from, direction) == Some(&0) {
                edge_count += 1;
                assert!(edges.set(from, direction, edge_count));
            }
            let value = edges.get(from, direction);
            assert!(value.is_some_and(|&value| value > 0));
            assert_eq!(edges.get(next, direction.opposite()), value);
        }
    }

    let listed: Vec<_> = edges.iter().collect();
    assert_eq!(listed.len(), edge_count);
    let values: HashSet<_> = listed.iter().map(|(_, _, value)| **value).collect();
    assert_eq!(values.len(), edge_count);
    for (cell, direction, value) in listed {
        assert_eq!(edges.get(cell, direction), Some(value));
    }
}

#[test]
fn an_edge_has_the_same_value_from_both_cells() {
    check_both_sides(&RegularGrid::new_cartesian_2d(4, 3));
    check_both_sides(&RegularGrid::new_cartesian_2d(4, 3).looping_x().looping_y());
    check_both_sides(&RegularGrid::new_cartesian_2d(2, 1).looping_x());
    check_both_sides(&RegularGrid::new_cartesian_2d(1, 1).looping_x());
    check_both_sides(&RegularGrid::new_cartesian_3d(3, 4, 2).looping_z());
    check_both_sides(&RegularGrid::new_hex_2d(4, 5));
    check_both_sides(
        &RegularGrid::new_hex_2d(3, 4)
            .looping_x()
            .looping_y()
            .unwrap(),
    );
    check_both_sides(&RegularGrid::new_hex_3d(3, 2, 5).looping_y());
}

#[test]
fn a_cell_outside_the_grid_has_no_edges() {
    let mut edges = EdgeData::new(RegularGrid::new_cartesian_2d(2, 2), 0);
    assert_eq!(edges.get((2, 0), CartesianDirection::XBackward), None);
    let outside = CellIndex::new(9);
    assert_eq!(edges.get(outside, CartesianDirection::XBackward), None);
    assert!(edges
        .get_mut((2, 0), CartesianDirection::XBackward)
        .is_none());
    // A direction that a 2D grid does not have
    assert_eq!(edges.get((0, 0), CartesianDirection::ZForward), None);
    let empty = EdgeData::new(RegularGrid::new_hex_2d(0, 3), 0);
    assert_eq!(empty.iter().count(), 0);
}

#[test]
fn a_body_does_not_stand_across_a_wall() {
    let grid = RegularGrid::new_cartesian_2d(4, 4);
    let ogre = CellShape::rect(2, 2);
    let mut is_wall = EdgeData::new(grid.clone(), false);
    // Named from the cell on its right
    assert!(is_wall.set((2, 1), CartesianDirection::XBackward, true));
    for (x, y) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1), (1, 2)] {
        let cells = grid.place((x, y).into(), &ogre, CartesianRotation::Rot0);
        let is_across = x == 1 && y < 2;
        let fits = obstacles::body_fits(&is_wall, cells.unwrap());
        assert_eq!(fits, !is_across, "{x} {y}");
    }

    let grid = RegularGrid::new_hex_2d(5, 5);
    let disc = CellShape::<Hex2D>::radius(1);
    let fits = |edges: &EdgeData<_, bool>| {
        let cells = grid.place((2, 2).into(), &disc, HexRotation::Rot0);
        obstacles::body_fits(edges, cells.unwrap())
    };
    let mut is_wall = EdgeData::new(grid.clone(), false);
    // On the outside of the body
    assert!(is_wall.set((3, 2), HexDirection::Side0, true));
    assert!(fits(&is_wall));
    assert!(is_wall.set((3, 2), HexDirection::Side3, true));
    assert!(!fits(&is_wall));

    let mut is_pillar = grid.new_grid_data(false);
    let cells = || grid.place((2, 2).into(), &disc, HexRotation::Rot0).unwrap();
    assert!(obstacles::body_fits(&is_pillar, cells()));
    assert!(is_pillar.set((1, 2), true));
    assert!(!obstacles::body_fits(&is_pillar, cells()));
    assert!(!obstacles::body_fits(&grid, [(5, 0).into()]));
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    let mut edges = EdgeData::new(RegularGrid::new_cartesian_2d(2, 2), 0);
    assert!(edges.set((0, 0), CartesianDirection::XForward, 1));
    assert!(edges.set((1, 1), CartesianDirection::YBackward, 2));
    let json = concat!(
        r#"{"grid":{"size_x":2,"size_y":2,"size_z":1,"#,
        r#""looping_x":false,"looping_y":false,"looping_z":false,"coord_system":null},"#,
        r#""data":[1,0,0,2,0,0,0,0]}"#,
    );
    assert_eq!(serde_json::to_string(&edges).unwrap(), json);
    let read: EdgeData<_, i32> = serde_json::from_str(json).unwrap();
    assert_eq!(read, edges);

    // The values of a cell are in the order X, Y, Z.
    let mut edges_3d = EdgeData::new(RegularGrid::new_cartesian_3d(2, 2, 2), 0);
    assert!(edges_3d.set((0, 0, 0), CartesianDirection::XForward, 1));
    assert!(edges_3d.set((0, 0, 0), CartesianDirection::YForward, 2));
    assert!(edges_3d.set((0, 0, 0), CartesianDirection::ZForward, 3));
    let saved = serde_json::to_string(&edges_3d).unwrap();
    assert!(saved.contains(r#""data":[1,2,3,0,"#), "{saved}");

    let too_short = json.replace("[1,0,", "[");
    let result: Result<EdgeData<_, i32>, _> = serde_json::from_str(&too_short);
    let error = result.map(|read| read == edges).unwrap_err();
    let message = "the edges of the grid need 8 values, but there are 6";
    assert!(error.to_string().starts_with(message), "{error}");
}
