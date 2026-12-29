//! Conversions between cells and points.

#![cfg(test)]

use ghx_grid::cartesian::coordinates::{Cartesian2D, Cartesian3D};
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::hex::coordinates::{Hex2D, Hex3D};
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::layout::{GridLayout, HexTop};
use ghx_grid::position::{GridDelta, GridPosition};
use ghx_grid::regular_grid::RegularGrid;

const TOPS: [HexTop; 2] = [HexTop::Pointy, HexTop::Flat];

fn positions<C: CoordinateSystem>(
    grid: &RegularGrid<C>,
) -> impl Iterator<Item = GridPosition> + '_ {
    grid.indexes()
        .filter_map(|index| grid.pos_from_index(index))
}

fn combine(a: [f32; 3], b: [f32; 3], combine: impl Fn(f32, f32) -> f32) -> [f32; 3] {
    [0, 1, 2].map(|axis| combine(a[axis], b[axis]))
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    combine(a, b, |a, b| (a - b).powi(2))
        .iter()
        .sum::<f32>()
        .sqrt()
}

fn assert_near(point: [f32; 3], expected: [f32; 3]) {
    assert!(
        distance(point, expected) < 0.001,
        "{point:?} is not {expected:?}"
    );
}

/// Checks a grid with several layouts, some of them stretched.
macro_rules! on_every_layout {
    ($check:ident) => {
        for top in TOPS {
            for size in [[1.0, 1.0, 1.0], [2.0, 0.5, 3.0]] {
                let layout = GridLayout::new(size).with_hex_top(top);
                $check(&RegularGrid::new_cartesian_2d(4, 3), &layout);
                $check(&RegularGrid::new_cartesian_3d(4, 3, 2), &layout);
                $check(&RegularGrid::new_hex_2d(4, 5), &layout);
                $check(&RegularGrid::new_hex_2d(3, 1), &layout);
                $check(&RegularGrid::new_hex_3d(4, 2, 4), &layout);
            }
        }
    };
}

#[test]
fn a_point_is_in_the_cell_with_these_corners() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>, layout: &GridLayout) {
        let up_axis = if layout
            .cell_corners::<C>()
            .iter()
            .all(|corner| corner[1] == 0.0)
        {
            1
        } else {
            2
        };
        for cell in positions(grid) {
            let centre = layout.cell_centre(grid, cell);
            assert_eq!(layout.cell_at(grid, centre), Some(cell));
            for corner in layout.cell_corners::<C>() {
                for side in [-0.98, 0.98] {
                    // A point near the top or the bottom, close to an edge of the cell
                    let mut inside =
                        combine(centre, corner, |centre, corner| centre + corner * 0.98);
                    inside[up_axis] += side * layout.cell_size[up_axis] / 2.0;
                    assert_eq!(
                        layout.cell_at(grid, inside),
                        Some(cell),
                        "{grid} {layout:?}"
                    );
                    let mut outside =
                        combine(centre, corner, |centre, corner| centre + corner * 1.02);
                    outside[up_axis] = inside[up_axis];
                    assert_ne!(
                        layout.cell_at(grid, outside),
                        Some(cell),
                        "{grid} {layout:?}"
                    );
                }
            }
        }
    }
    on_every_layout!(check);
}

#[test]
fn an_offset_is_the_way_between_two_cells() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>, layout: &GridLayout) {
        for from in positions(grid) {
            for to in positions(grid) {
                let delta = GridDelta::new(
                    to.x.checked_signed_diff(from.x).unwrap(),
                    to.y.checked_signed_diff(from.y).unwrap(),
                    to.z.checked_signed_diff(from.z).unwrap(),
                );
                let ends = [from, to].map(|cell| layout.cell_centre(grid, cell));
                let expected = combine(ends[1], ends[0], |to, from| to - from);
                assert_near(layout.offset::<C>(from, delta), expected);
            }
        }
    }
    on_every_layout!(check);
}

#[test]
fn the_grid_fills_its_box() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>, layout: &GridLayout) {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for cell in positions(grid) {
            let centre = layout.cell_centre(grid, cell);
            let half = layout.cell_size.map(|size| size / 2.0);
            min = combine(
                min,
                combine(centre, half, |centre, half| centre - half),
                f32::min,
            );
            max = combine(
                max,
                combine(centre, half, |centre, half| centre + half),
                f32::max,
            );
        }
        assert_near(min, [0.0; 3]);
        assert_near(max, layout.grid_size(grid));
        let outside = [min.map(|min| min - 0.01), max.map(|max| max + 0.01)];
        assert_eq!(outside.map(|point| layout.cell_at(grid, point)), [None; 2]);
    }
    on_every_layout!(check);
}

/// Each side of a hex points 60° further counter-clockwise, seen from above. A flat top turns all
/// of them by 90° clockwise.
#[test]
fn neighbours_are_in_the_direction_of_their_side() {
    fn check<C: CoordinateSystem<Direction = HexDirection>>(
        grid: &RegularGrid<C>,
        cell: GridPosition,
        to_world: impl Fn(f32, f32) -> [f32; 3],
    ) {
        for (top, first_angle) in [(HexTop::Pointy, 0.0_f32), (HexTop::Flat, -90.0)] {
            let layout = GridLayout::regular::<C>(2.0, 1.0, top);
            let centre = layout.cell_centre(grid, cell);
            let sides = grid.coord_system().directions().iter().take(6);
            for (index, &side) in sides.enumerate() {
                let angle = (first_angle + 60.0 * index as f32).to_radians();
                let next = layout.cell_centre(grid, grid.step(cell, side).unwrap());
                let expected = to_world(2.0 * angle.cos(), 2.0 * angle.sin());
                assert_near(
                    combine(next, centre, |next, centre| next - centre),
                    expected,
                );

                let corner_angle = angle + 30.0_f32.to_radians();
                let radius = 2.0 / 3.0_f32.sqrt();
                let corner = to_world(radius * corner_angle.cos(), radius * corner_angle.sin());
                assert_near(layout.cell_corners::<C>()[index], corner);
            }
        }
    }
    let in_2d = RegularGrid::new_hex_2d(5, 5);
    let in_3d = RegularGrid::new_hex_3d(5, 2, 5);
    for row in [1, 2] {
        check(&in_2d, (2, row).into(), |x, y| [x, y, 0.0]);
        check(&in_3d, (2, 1, row).into(), |x, y| [x, 0.0, -y]);
    }
    let layout = GridLayout::regular::<Hex3D>(2.0, 1.0, HexTop::Flat);
    let [bottom, top] = [0, 1].map(|layer| layout.cell_centre(&in_3d, (2, layer, 2).into()));
    assert_near(
        combine(top, bottom, |top, bottom| top - bottom),
        [0.0, 1.0, 0.0],
    );
}

#[test]
fn regular_cells_have_the_same_size_everywhere() {
    let square = GridLayout::regular::<Cartesian2D>(2.0, 1.0, HexTop::Flat);
    assert_eq!(square.cell_size, [2.0, 2.0, 1.0]);
    let square = GridLayout::regular::<Cartesian3D>(2.0, 1.0, HexTop::Pointy);
    assert_eq!(square.cell_size, [2.0, 1.0, 2.0]);
    let long = 4.0 / 3.0_f32.sqrt();
    let size = |top| GridLayout::regular::<Hex2D>(2.0, 1.0, top).cell_size;
    assert_near(size(HexTop::Pointy), [2.0, long, 1.0]);
    assert_near(size(HexTop::Flat), [long, 2.0, 1.0]);
}

#[test]
fn strange_points_and_sizes_are_in_no_cell() {
    let grid = RegularGrid::new_hex_2d(3, 3);
    let layout = GridLayout::new([1.0; 3]);
    for value in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
    ] {
        for point in [[value, 1.0, 0.5], [1.0, value, 0.5], [1.0, 1.0, value]] {
            assert_eq!(layout.cell_at(&grid, point), None, "{point:?}");
        }
    }
    let flat = GridLayout::new([1.0, 0.0, 1.0]);
    assert_eq!(flat.cell_at(&grid, [1.0, 1.0, 0.5]), None);
    let empty = RegularGrid::new_hex_2d(0, 3);
    assert_eq!(layout.grid_size(&empty), [0.0, 2.5, 1.0]);
    let empty = RegularGrid::new_hex_2d(3, 0);
    assert_eq!(layout.grid_size(&empty), [3.0, 0.0, 1.0]);
    assert_eq!(layout.cell_at(&empty, [0.5, 0.5, 0.5]), None);
}

#[test]
fn cells_without_height_are_found_at_any_height() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>, cell_size: [f32; 3], above: [f32; 3]) {
        let layout = GridLayout::new(cell_size);
        for cell in positions(grid) {
            let centre = layout.cell_centre(grid, cell);
            assert_eq!(layout.cell_at(grid, centre), Some(cell));
            let point = combine(centre, above, |centre, above| centre + above);
            assert_eq!(layout.cell_at(grid, point), Some(cell));
        }
    }
    let (in_2d, above) = ([2.0, 1.0, 0.0], [0.0, 0.0, 3.0]);
    check(&RegularGrid::new_cartesian_2d(4, 3), in_2d, above);
    check(&RegularGrid::new_hex_2d(4, 3), in_2d, above);
    let (in_3d, above) = ([2.0, 0.0, 1.0], [0.0, 3.0, 0.0]);
    check(&RegularGrid::new_hex_3d(4, 1, 3), in_3d, above);
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    let layout = GridLayout::new([1.0, 2.5, 3.0]).with_hex_top(HexTop::Flat);
    let json = r#"{"cell_size":[1.0,2.5,3.0],"hex_top":"Flat"}"#;
    assert_eq!(serde_json::to_string(&layout).unwrap(), json);
    assert_eq!(serde_json::from_str::<GridLayout>(json).unwrap(), layout);
    assert_eq!(
        serde_json::to_string(&TOPS).unwrap(),
        r#"["Pointy","Flat"]"#
    );
}

#[test]
fn a_flat_top_changes_nothing_on_a_square_grid() {
    let pointy = GridLayout::new([2.0, 0.5, 3.0]);
    let flat = pointy.with_hex_top(HexTop::Flat);
    let grid = RegularGrid::new_cartesian_2d(4, 3);
    for cell in positions(&grid) {
        assert_eq!(
            flat.cell_centre(&grid, cell),
            pointy.cell_centre(&grid, cell)
        );
    }
    let corners = pointy.cell_corners::<Cartesian3D>();
    assert_eq!(flat.cell_corners::<Cartesian3D>(), corners);
}
