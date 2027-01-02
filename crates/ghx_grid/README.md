<div align="center">

# Ghx Grid

[![ghx_grid on crates.io](https://img.shields.io/crates/v/ghx_grid)](https://crates.io/crates/ghx_grid)
[![ghx_grid on docs.rs](https://docs.rs/ghx_grid/badge.svg)](https://docs.rs/ghx_grid)

</div>

Structures and utilities to manipulate 2D and 3D grid data, on square and hex grids.

The [changelog](https://github.com/Henauxg/ghx_grid/blob/main/crates/ghx_grid/CHANGELOG.md) lists the changes of each version, and how to update from the previous one.

```rust
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;

// Leaving the grid on the left leads to its right side.
let grid = RegularGrid::new_cartesian_2d(8, 4).looping_x();
let corner = CellPosition::new_xy(0, 0);
let left = grid.step(corner, CartesianDirection::XBackward);
assert_eq!(left, Some(CellPosition::new_xy(7, 0)));

let mut heights = grid.new_grid_data(0);
assert!(heights.set(corner, 3));
assert_eq!(heights.get(corner), Some(&3));
assert_eq!(heights.get((8, 0)), None);
```

Moves, distances and data work in the same way on hex grids, which have their own directions and rotations. By default, the cells have a pointy top, the odd rows are shifted by half a cell to the right, and `Side0` to `Side5` are the sides of a cell, counter-clockwise from the right:

```rust
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;

// 4 columns, 2 layers and 6 rows
let grid = RegularGrid::new_hex_3d(4, 2, 6);
let start = CellPosition::new(1, 0, 2);
assert_eq!(grid.step(start, HexDirection::Side0), Some(CellPosition::new(2, 0, 2)));
assert_eq!(grid.step(start, HexDirection::Up), Some(CellPosition::new(1, 1, 2)));
// 3 steps on the layer, and 1 up
assert_eq!(grid.distance(start, CellPosition::new(3, 1, 4)), 4);
```

A `CellShape` covers several cells, such as the body of a large actor or the cells of a spell. It can turn, and `RegularGrid::place` tells whether it fits in the grid:

```rust
use ghx_grid::cartesian::rotation::CartesianRotation;
use ghx_grid::cell_shape::CellShape;
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;

let grid = RegularGrid::new_cartesian_2d(8, 4);
let ogre = CellShape::rect(2, 2);
let rotation = CartesianRotation::Rot0;
assert!(grid.place(CellPosition::new_xy(6, 2), &ogre, rotation).is_some());
assert!(grid.place(CellPosition::new_xy(7, 2), &ogre, rotation).is_none());
```

## Distances, sight and areas

- `metric` counts distances. A diagonal can cost 1, 2, alternately 1 and 2, or its real length.
- `sight` finds the cells on a straight line, and says whether something blocks this line.
- `area` describes explosions, auras, cones and lines. They can start at the centre, a corner or a side of a cell, or from a large body, and stop at obstacles. Cones and lines can aim at the same points. A cone can have any width, and a flat or a round end. Along the rows and columns of a square grid, `Area::half_open_line` covers exactly the width of the line. The length of a cone or a line can follow the same rule for diagonals as your game.
- `cell_point` has these points: the centre, the corners, and the middle of each side.
- `edge_data` stores a value for each edge between two cells, such as a wall or a door.
- `obstacles` has the trait `Obstacles`, which says what blocks movement or sight on your map. `GridData<_, bool>` and `EdgeData<_, bool>` already implement it. A `RegularGrid` also implements it, and nothing blocks there.

```rust
use ghx_grid::area::{Area, Spread};
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::edge_data::EdgeData;
use ghx_grid::metric::{Diagonals, Metric};
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::sight;

let grid = RegularGrid::new_cartesian_2d(8, 8);
let explosion = Area::ball((2, 0), 2, Metric::new(Diagonals::Alternating));
assert!(explosion.contains(&grid, (3, 0).into()));

// A wall on the right of the cell (2, 0)
let mut is_wall = EdgeData::new(grid, false);
assert!(is_wall.set((2, 0), CartesianDirection::XForward, true));
assert!(!sight::has_line_of_sight(&is_wall, (2, 0).into(), (3, 0).into()));

let in_sight = explosion.clone().with_spread(Spread::InSight);
assert!(!in_sight.contains(&is_wall, (3, 0).into()));
let around_corners = explosion.with_spread(Spread::AroundCorners);
assert!(around_corners.contains(&is_wall, (3, 0).into()));
```

## Positions in the world

`GridLayout` converts between the cells of a grid and points, for example to draw a cell or to find the one under the mouse. Hexes can have a pointy or a flat top:

```rust
use ghx_grid::hex::coordinates::Hex2D;
use ghx_grid::layout::{GridLayout, HexTop};
use ghx_grid::regular_grid::RegularGrid;

let grid = RegularGrid::new_hex_2d(4, 6);
// Neighbours are 32 pixels apart. Without a height, `cell_at` ignores the Z of a point.
let layout = GridLayout::regular::<Hex2D>(32.0, 0.0, HexTop::Pointy);
let [x, y, _] = layout.cell_centre(&grid, (2, 0).into());
assert_eq!(x, 80.0);
assert_eq!(layout.cell_at(&grid, [x + 10.0, y, 0.0]), Some((2, 0).into()));
```

## Pathfinding

The feature `pathfinding` adds the module of the same name. Implement its trait `Movement` to say which moves an actor can make and what they cost. Then call:

- `astar` for the cheapest path to a cell
- `nearest` for the cheapest path to a cell that passes a test
- `reachable` for every cell within a movement budget

Three examples print their result to the terminal:

| Example | Content |
| --- | --- |
| [`pawn`](examples/pawn.rs) | An actor that climbs 3D tiles |
| [`horse`](examples/horse.rs) | An actor of two cells that needs room to turn |
| [`alternating_diagonals`](examples/alternating_diagonals.rs) | Diagonals that alternately cost 1 and 2 |

```sh
cargo run -p ghx_grid --features pathfinding --example pawn
```

The example [`explorer`](https://github.com/Henauxg/ghx_grid/blob/main/crates/bevy_ghx_grid/examples/explorer.rs) of `bevy_ghx_grid` shows paths and reachable cells in a window.

## Cargo features

*Find the list and description in [Cargo.toml](Cargo.toml)*

The crate needs Rust 1.95. With the features `bevy` or `reflect`, it needs Rust 1.97.1.

## For Bevy users

#### Compatible Bevy versions

 | **ghx_grid** | **bevy**  |
 | :----------- | :-------- |
 | 0.10-0.14    | 0.20      |
 | 0.9          | 0.19      |
 | 0.8          | 0.18      |
 | 0.7          | 0.16-0.17 |
 | 0.6          | 0.16      |
 | 0.5          | 0.15      |
 | 0.4          | 0.14      |
 | 0.2-0.3      | 0.13      |
 | 0.1          | 0.12      |

See the [`bevy_ghx_grid`](https://github.com/Henauxg/ghx_grid/tree/main/crates/bevy_ghx_grid) crate which uses and exposes `ghx_grid`, as well as additional plugins and utilities dedicated to [`Bevy`](https://github.com/bevyengine/bevy).

## Misc

#### Why "ghx" ?
- It serves as a namespace to avoid picking cargo names such as `grid` or `bevy_grid`

## License

### Code

ghx_grid is free and open source. All code in this repository is dual-licensed under either:

* MIT License ([LICENSE-MIT](LICENSE-MIT) or [http://opensource.org/licenses/MIT](http://opensource.org/licenses/MIT))
* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or [http://www.apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
