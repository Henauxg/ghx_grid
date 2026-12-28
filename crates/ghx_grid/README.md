<div align="center">

# Ghx Grid

[![ghx_grid on crates.io](https://img.shields.io/crates/v/ghx_grid)](https://crates.io/crates/ghx_grid)
[![ghx_grid on docs.rs](https://docs.rs/ghx_grid/badge.svg)](https://docs.rs/ghx_grid)

</div>

Structures and utilities to manipulate 2D and 3D grid data, on square and hex grids.

```rust
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::position::GridPosition;
use ghx_grid::regular_grid::RegularGrid;

// Leaving the grid on the left leads to its right side.
let grid = RegularGrid::new_cartesian_2d(8, 4).looping_x();
let corner = GridPosition::new_xy(0, 0);
let left = grid.step(corner, CartesianDirection::XBackward);
assert_eq!(left, Some(GridPosition::new_xy(7, 0)));

let mut heights = grid.new_grid_data(0);
assert!(heights.set(corner, 3));
assert_eq!(heights.get(corner), Some(&3));
assert_eq!(heights.get((8, 0)), None);
```

Moves, distances and data work in the same way on hex grids, which have their own directions and rotations. The cells have a pointy top, and the odd rows are shifted by half a cell to the right. `Side0` to `Side5` are the sides of a cell, counter-clockwise from the right:

```rust
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::position::GridPosition;
use ghx_grid::regular_grid::RegularGrid;

// 4 columns, 2 layers and 6 rows
let grid = RegularGrid::new_hex_3d(4, 2, 6);
let start = GridPosition::new(1, 0, 2);
assert_eq!(grid.step(start, HexDirection::Side0), Some(GridPosition::new(2, 0, 2)));
assert_eq!(grid.step(start, HexDirection::Up), Some(GridPosition::new(1, 1, 2)));
// 3 steps on the layer, and 1 up
assert_eq!(grid.distance(start, GridPosition::new(3, 1, 4)), 4);
```

## Cargo features

*Find the list and description in [Cargo.toml](Cargo.toml)*

## For Bevy users

#### Compatible Bevy versions

 | **ghx_grid** | **bevy**  |
 | :----------- | :-------- |
 | 0.10-0.11    | 0.20      |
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
