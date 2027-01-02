# Changelog

## Version 0.14.0 (not released)

### Added

- `cell_point::CellPoint`, the centre of a cell, one of its corners, or the middle of one of its sides. Areas can start there, and cones and lines can aim there
- `area::MAX_EXACT_AXIS`, the largest number of cells on an axis for which cones and lines are exact
- `Area::half_open_line`, a line without the cells that are exactly on one of its two edges. From the centre of a cell on a square grid, a line of width 2 along a row then covers 2 rows instead of 3
- `Aim::measured_in`, which counts the length of a cone or a line in a `Metric`. For example, 6 cells on a diagonal are 6 steps with `Diagonals::One`

### Changed

- `Aim` has private fields, so that a later version can add an option without breaking your code. Create it with `Aim::new`, which also takes a tuple or a `CellPoint`
- `AreaOrigin::corner` is now `CellPoint::corner`. `Area::ball`, `Area::ring`, `Area::cone` and `Area::line` take this point directly. To get an `AreaOrigin`, use `AreaOrigin::point`
- The cone or the line of a body no longer depends on the order of its cells if two of them are equally close to the target, for example if the body has the shape of an L. It can then start from another cell than in version 0.13
- With `serde` and in the scenes of Bevy, the saved format of cones, lines, `Aim` and areas that start at a corner is different. This version cannot read those of version 0.13 or earlier
- On a hex grid, the units of `cell_geometry::ExactOffset` are twice as fine, so that the middle of a side is a whole number. This only matters if you read these offsets, or if you wrote a `CoordinateSystem` with `Tiling::Hex`: multiply the numbers of its `exact_offset` by 2
- A cone or a line can contain wrong cells if an axis has more than 2^23 cells, instead of 2^24. On a hex grid, a line of sight cannot be longer than about 2^27 cells in some directions, instead of 2^28

To update:

| 0.13 | 0.14 |
| --- | --- |
| `Aim { towards, length }` | `Aim::new(towards, length)` |
| `AreaOrigin::corner(&grid, cell, side_a, side_b)` | `CellPoint::corner(&grid, cell, side_a, side_b)` |

If `towards` has an `.into()`, remove it: `Aim { towards: (3, 4).into(), length: 6 }` becomes `Aim::new((3, 4), 6)`.

## Version 0.13.0 (2027-01-01)

### Added

- `area::ConeShape`, the width of a cone and the shape of its end, such as `ConeShape::QUARTER_CIRCLE`. For another width, create it from an `area::ConeRatio`
- `area::Aim`, the direction and the length of a cone or a line

### Changed

- `Area::cone` and `Area::line` take an `Aim`, so that the origin and the cell `towards`, or the length and the width, cannot be swapped by mistake. `Area::cone` also takes a `ConeShape`, and `ConeShape::default()` gives the same cells as before. To update:

| 0.12 | 0.13 |
| --- | --- |
| `Area::cone(origin, towards, length)` | `Area::cone(origin, Aim { towards, length }, ConeShape::default())` |
| `Area::line(origin, towards, length, width)` | `Area::line(origin, Aim { towards, length }, width)` |

If `towards` is a tuple, add `.into()`, such as `Aim { towards: (3, 4).into(), length: 6 }`.

- With `serde`, a cone is saved with its shape. Formats with field names, such as JSON, can still read the cones saved by version 0.12. Formats without field names, such as `bincode`, cannot. Scenes of Bevy can still be read too
- A cone or a line can contain wrong cells if an axis has more than 2^24 cells, instead of 2^28

## Version 0.12.0 (2026-12-30)

This version renames `GridIndex` to `CellIndex` and `GridPosition` to `CellPosition`, without deprecated aliases. The indexes of cells, directions and rotations are now types of their own.

### Added

- `GridData::iter_with_index`, which returns the index of each cell with its value
- `RegularGrid::positions`, which returns the position of every cell

### Changed

- `CellIndex` is a type of its own instead of another name for `usize`. The compiler now rejects a plain number where it expects the index of a cell, so a count or the index of a direction cannot replace it by mistake. To update:
  - Create an index with `CellIndex::new(4)`, and get its number with `index.get()`. Most code does not need this, because the methods of the grid take and return `CellIndex`
  - Replace `data.iter().enumerate()` with `data.iter_with_index()`. With `data.iter_mut().enumerate()`, convert the number with `CellIndex::new`
  - Read a `Vec` of your own with `values[index.get()]`, or use a `GridData` instead
- `GridData::flood_fill` works on square and hex grids, in 2D and 3D, instead of only on 2D square grids. To update, remove the argument `pre_allocated_queue`. Other changes:
  - It starts from any `CellRef`, such as an index
  - It can call `condition` several times for the same cell
  - It is faster in open areas. On a square grid of 100 x 100 cells, it is 5 times as fast without walls, 2 times as fast with a wall on 1 cell in 16, and as fast as before with a wall on 1 cell in 3
- `RegularGrid::indexes` and `GridData::indexes` return an iterator instead of a `Range`. If you need a range of numbers, use `0..grid.cell_count()`. Replace `grid.indexes().contains(&index)` with `index.get() < grid.cell_count()`
- `CellIndex` has no `Default`, because the index 0 is a real cell. In a type that derives `Default`, use an `Option<CellIndex>`
- `DirectionIndex` is a type of its own instead of another name for `usize`. Directions no longer convert into a number or an index with `from` or `into`. To update:
  - Import the trait `direction::GridDirection`, and get the index of a direction with `direction.index()`
  - Replace `usize::from(direction)` with `direction.index().get()`, for example to read the result of `neighbours_by_direction`
  - In a direction type of your own, implement `GridDirection::index` instead of `Into<usize>`
  - `DirectionIndex` has no `Default`, and does not support `serde` or `Reflect`. Store the direction itself, or its number
- `Rotation::index` returns a `RotationIndex` instead of a `usize`. To update:
  - Get the number with `rotation.index().get()`
  - In a rotation type of your own, return `RotationIndex::new(number)` from `index`
  - `RotationIndex` has no `Default`, and does not support `serde` or `Reflect`. Store the rotation itself, or its number
- `{:?}` prints the index of a cell as `CellIndex(4)` instead of `4`, the index of a direction as `DirectionIndex(4)`, and the index of a rotation as `RotationIndex(4)`. `{}` still prints `4`
- `serde` still writes the index of a cell as a number, and so does Bevy's reflection if the feature `serde` is on, as it is by default
- The type of the grid in `GridData` is `RegularGrid` by default: `GridData<Cartesian2D, bool>` is the same type as `GridData<Cartesian2D, bool, RegularGrid<Cartesian2D>>`. Code that names the grid still compiles

### Fixed

- With the feature `reflect`, Bevy can load a map whose keys, or a set whose values, are `CellPosition`, `GridDelta` or `AxialPosition`. Loading one panicked before

### Renamed

| 0.11 | 0.12 |
| --- | --- |
| `grid::GridIndex` | `grid::CellIndex` |
| `position::GridPosition` | `position::CellPosition` |

The type paths that Bevy's `Reflect` uses change in the same way. If a Bevy scene contains one of these components, replace its name:

- `ghx_grid::position::GridPosition` with `ghx_grid::position::CellPosition`
- `ghx_grid::pathfinding::Path<usize>` with `ghx_grid::pathfinding::Path<ghx_grid::grid::CellIndex>`

With `serde`, formats that write the names of structs, such as RON with `struct_names`, cannot read a `GridPosition` saved by version 0.11. Replace the name with `CellPosition` in these files. Other formats are not affected.

## Version 0.11.0 (2026-12-29)

This version adds hex grids in 2D and 3D, shapes that cover several cells, pathfinding, line of sight and areas. It renames many items, without deprecated aliases. For a cell outside the grid, most methods now return `None` instead of panicking or using another cell.

### Added

- Hex grids: `RegularGrid::new_hex_2d` and `RegularGrid::new_hex_3d`, with the coordinate systems `Hex2D` and `Hex3D`, `HexDirection` and `HexRotation`
- `OddRowCountError`, because the rows of a hex grid can only loop if their number is even. The method that makes them loop returns a `Result`: `looping_y` in 2D and `looping_z` in 3D. Reading a grid with `serde` checks the number of rows too
- `AxialPosition`, and the trait `HexCoordinates` that converts positions into axial coordinates and back
- `GridRotation`, a rotation on a square or a hex grid
- `CellShape`, a set of cells that moves and turns, such as a rectangle, a box or a hex disc. `RegularGrid::place` and `RegularGrid::place_clipped` return the cells that it covers
- The module `pathfinding`, behind the feature of the same name: `astar`, `nearest` and `reachable`, for actors that implement the trait `Movement`
- `Metric`, which counts distances. A diagonal can cost 1, 2, alternately 1 and 2, or its real length, on a layer and between layers
- `sight::line` and `sight::has_line_of_sight`
- `Area`: a ball, a ring, a cone, a line or a box, and their combinations. It can start at a cell, at a corner or from a body, and stop at obstacles
- `EdgeData`, a value for each edge between two cells, such as a wall
- `GridLayout`, which converts between cells and points of the world. Hexes can have a pointy or a flat top
- The trait `Obstacles`, which says which cells and edges block something, and `obstacles::body_fits`
- `IntoIterator` for `&GridData` and `&mut GridData`
- `RegularGrid`: `contains`, `neighbours`, `walk`, `distance`, `is_looping_x`, `is_looping_y` and `is_looping_z`
- `CellRef::to_pos`, which returns the position of a cell from its index, its position or its coordinates
- `GridData`: `from_fn`, `map`, `as_slice`, `as_mut_slice`, and `data[index]`
- `CoordinateSystem`: `up`, `delta`, `distance`, `rotate`, `offset_at`, `tiling`, `exact_offset`, `check_looping` and the `Rotation` type
- The module `cell_geometry`, with `Tiling` and `ExactOffset`, which a `CoordinateSystem` returns
- The `Rotation` trait and `CartesianRotation`. Every rotation converts into a `GridRotation`
- `serde` support for `CartesianDirection`
- `Debug`, `PartialEq` and `Eq` for `RegularGrid` and `GridData`
- `PartialEq`, `Eq` and `Hash` for `Cartesian2D` and `Cartesian3D`, and `Hash` for `GridDelta`
- The manifest gives the oldest supported version of Rust, 1.95. The features `bevy` and `reflect` need 1.97.1, because Bevy does

### Fixed

- A move that goes around a looping axis more than once now ends on the right cell. Before, it panicked or returned another cell.
- `flood_fill` does nothing if it starts outside the grid. Before, it panicked or started from another cell.
- Grids with more than `u32::MAX` cells no longer overflow.
- `GridDelta * i32` stops at the limits of `i32` instead of overflowing.
- `set_all_x`, `set_all_y` and the similar methods no longer change other cells when a coordinate is outside the grid.

### Renamed

| 0.10 | 0.11 |
| --- | --- |
| `cartesian::grid::CartesianGrid` | `regular_grid::RegularGrid` |
| `cartesian::coordinates::CartesianPosition` | `position::GridPosition` |
| `cartesian::coordinates::GridDelta` | `position::GridDelta` |
| `direction::Direction` | `cartesian::direction::CartesianDirection` |
| `direction::DirectionTrait` | `direction::GridDirection` |
| `grid::GridData` | `grid_data::GridData` |
| `grid::NodeRef` | `grid::CellRef` |
| `total_size` | `cell_count` |
| `get_next_pos_in_direction` | `step` |
| `get_next_pos` | `offset` |
| `get_neighbours_in_all_directions` | `neighbours_by_direction` |
| `GridData::reset` | `GridData::fill` |

The type paths that Bevy's `Reflect` uses change in the same way.

### Removed

| 0.10 | Use instead |
| --- | --- |
| `get_next_index_in_direction` | `step`, then `index_from_pos` |
| `get_index_in_direction` | `step_by`, which returns a position |
| `get_index_2d`, `get_index_from_pos_2d` | `index_from_coords`, `index_from_pos`. They do not ignore `z`, which must be 0 in 2D |
| `get_2d`, `get_3d`, `get_from_pos` | `get`, which accepts an index, a position or coordinates |
| `get_2d_mut`, `get_3d_mut`, `get_mut_from_pos` | `get_mut` |
| `set_raw` | `set`, or `data[index] = value` |
| `size`, `size_xy` | `size_x`, `size_y` and `size_z` |
| `GridData::new` | `GridData::try_new`, which returns an error if there is not one value for each cell, or `GridData::from_fn` |
| `CartesianPosition::manhattan_distance` | `RegularGrid::distance`, which also takes the looping axes into account |
| `CartesianCoordinates::deltas`, `CARTESIAN_2D_DELTAS`, `CARTESIAN_3D_DELTAS` | `CoordinateSystem::delta` |

### Changed

Positions and deltas are passed by value, and the constructors no longer take `bool` parameters:

```rust
// 0.10
let grid = CartesianGrid::new_cartesian_2d(8, 4, true, false);
let next = grid.get_next_pos_in_direction(&pos, Direction::XForward);

// 0.11
let grid = RegularGrid::new_cartesian_2d(8, 4).looping_x();
let next = grid.step(pos, CartesianDirection::XForward);

// 0.11, with a variable
let mut grid = RegularGrid::new_cartesian_2d(8, 4);
if is_looping_x {
    grid = grid.looping_x();
}
```

`looping_z` only exists on 3D grids. `step`, `step_by` and `offset` return `None` if the start is outside the grid.

`get`, `get_mut`, `index_from_pos`, `index_from_coords` and `pos_from_index` return `None` outside the grid. `index_from_pos_unchecked` skips the check. For an index that comes from the grid, `data[index]` gives the value directly:

```rust
// 0.10
let height = heights.get_from_pos(&pos);
let first = heights.get(0);

// 0.11
let height: Option<&i32> = heights.get(pos);
let first: &i32 = &heights[0];
```

`set` returns `false` outside the grid. `direction` returns `None` if the two cells are the same, or if one is outside the grid:

```rust
// 0.10
let direction = grid.direction(from, to);

// 0.11
if let Some(direction) = grid.direction(from, to) {
    // ...
}
```

`step` and `step_by` replace the methods that moved in a direction and returned an index. They return a position, so call `index_from_pos` if you need the index. `distance` is now a method of the grid:

```rust
// 0.10
let next = grid.get_next_index_in_direction(&pos, direction);
let far = grid.get_index_in_direction(&pos, direction, 3);
let distance = pos.manhattan_distance(&other);

// 0.11
let next = grid.step(pos, direction).and_then(|pos| grid.index_from_pos(pos));
let far = grid.step_by(pos, direction, 3).and_then(|pos| grid.index_from_pos(pos));
let distance = grid.distance(pos, other);
```

`neighbours_by_direction` writes into a slice, `try_new` returns a `Result`, and `set` returns a `bool`:

```rust
// 0.10
let mut neighbours = vec![None; grid.directions_count()];
grid.get_neighbours_in_all_directions(index, &mut neighbours);
let mut heights = GridData::new(grid, values);
heights.set(pos, 3);

// 0.11
let mut neighbours = vec![None; grid.directions_count()];
grid.neighbours_by_direction(index, &mut neighbours);
let mut heights = GridData::try_new(grid, values)?;
if !heights.set(pos, 3) {
    // `pos` is outside the grid.
}
```

- Reading a `GridData` with `serde` fails if there is not one value for each cell.
- If the slice given to `neighbours_by_direction` is too short, the method leaves out the directions that do not fit, instead of panicking.
- A `CoordinateSystem`, a `Grid` or a `CellRef` implemented outside this crate needs the new items and signatures.
- `CartesianGrid` was serialized with a `size_xy` field, which `RegularGrid` does not have. Formats with field names, such as JSON, can still read older data. Formats without field names, such as `bincode`, cannot. Formats that write the names of structs cannot either, such as RON with `struct_names`.
- `RegularGrid::new` accepts any `CoordinateSystem`.

## Version 0.10.0 (2026-10-13)

- Compatible with Bevy 0.20

## Version 0.9.0 (2026-08-23)

- Compatible with Bevy 0.19

## Version 0.8.0 (2026-01-18)

- Compatible with Bevy 0.18

## Version 0.7.0 (2025-10-15)

- Compatible with Bevy 0.17

## Version 0.6.0 (2025-06-24)

- Updated to use Bevy 0.16
- Added impl of `NodeRef<C, CartesianGrid<C>>` for `(u32, u32)` and `(u32, u32, u32)`
- Added impl of `From<(u32, u32)>` and `From<(u32, u32, u32)>` for `CartesianPosition`
- Added `manhattan_distance` on `CartesianPosition`
- Added a `direction` helper on `<C: CartesianCoordinates> CartesianGrid<C>`

## Version 0.5.0 (2025-03-12)

- Updated to use Bevy 0.15
- Changed `NodeRef` trait to be generic over the concrete `Grid` type
- Implemented `NodeRef` for `CartesianPosition`

## Version 0.4.1 (2024-11-07)

- Fixed the `total_size` implementation in `CartesianGrid`
- Fixed some code documentation/links

## Version 0.4.0 (2024-10-24)

- Updated to use Bevy 0.14
- Ignore `PhantomData` with the `reflect` and `serde` features
- Derive `Hash` on `CartesianPosition`
- Set `index_from_pos` and `pos_from_index` to `pub` on `CartesianGrid`
- Removed `nodes` method on `GridData` 
- Added `indexes` method to `GridData`
- Added `iter` and `iter_mut` to `GridData`
- Added `get_from_pos` and `get_from_pos_mut` to Cartesian `GridData`
- Added a `flood_fill` algorithm for `Cartesian2D` `GridData`
- Added a `serde` feature to derive `Serialize` and `Deserialize` on most types

## Version 0.3.2 (2024-11-07)

(backport of the 0.4.1 fix) 
- Fix the `total_size` implementation in `CartesianGrid`

## Version 0.3.1 (2024-09-21)

- Fix the `reflect` feature

## Version 0.3.0 (2024-06-13)

Support more grid types than just cartesian grids:

  - Added `DirectionTrait`
  - Added `DirectionIndex` type alias
  - Changed `CoordinateSystem` trait:
    - Added `directions_count` function
    - Added an associated type `Direction`
  - Added `Grid` generic trait to represent a generic topology
  - Added a generic `Grid` parameter to `GridData`
  - Added a `cartesian` module to contain cartesian specific implementations:
    - Changed `GridDefinition` to `CartesianGrid`
    - Added `CartesianCoordinates` trait

## Version 0.2.0 (2024-03-06)

- Update to use Bevy 0.13
