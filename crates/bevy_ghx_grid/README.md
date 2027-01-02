<div align="center">

# Bevy Ghx Grid

[![Bevy tracking](https://img.shields.io/badge/Bevy%20tracking-released%20version-lightblue)](https://bevy.org/learn/quick-start/plugin-development/#main-branch-tracking)
[![bevy_ghx_grid on crates.io](https://img.shields.io/crates/v/bevy_ghx_grid)](https://crates.io/crates/bevy_ghx_grid)
[![bevy_ghx_grid on docs.rs](https://docs.rs/bevy_ghx_grid/badge.svg)](https://docs.rs/bevy_ghx_grid)

Uses and exports [`ghx_grid`](https://github.com/Henauxg/ghx_grid/tree/main/crates/ghx_grid), as well as additional plugins and utilities dedicated to [`Bevy`](https://github.com/bevyengine/bevy).

</div>

## Grid debug plugin

`GridDebugPlugin` draws the square and hex grids of `ghx_grid`, for debugging:
  - the lines of a 2D or 3D grid
  - markers on some of its cells. `spawn_marker` adds a marker, and `despawn_markers` removes those of a grid.

Add one plugin for each coordinate system that you use, `Cartesian2D`, `Cartesian3D`, `Hex2D` or `Hex3D`, then add `DebugGridView3d` to the entity of the grid. With a `Camera2d`, add `DebugGridView2d` instead, which does not support `Hex3D`:

```rust
app.add_plugins(GridDebugPlugin::<Cartesian3D>::new());

commands.spawn((
    RegularGrid::new_cartesian_3d(8, 2, 8),
    DebugGridView3d,
    Transform::default(),
));
```

`DebugGridView` sets the size of the cells, the color, and whether hexes have a pointy or a flat top. Its method `layout` returns a `GridLayout`, which converts between cells and points. The points are relative to the grid. To place your own entities on the grid, spawn them as its children, with a translation from this layout:

```rust
let grid = RegularGrid::new_hex_3d(8, 2, 8);
let layout = GridLayout::regular::<Hex3D>(1.0, 0.5, HexTop::Pointy);
let view = DebugGridView {
    hex_top: layout.hex_top,
    ..DebugGridView::new(Color::WHITE, layout.cell_size.into())
};
let translation: Vec3 = view.layout().cell_centre(&grid, (3, 0, 5).into()).into();
```

<p align="center">
  <img alt="debug_grid_and_markers" src="docs/assets/debug_grid_and_markers.png" width="60%">
</p>

## Example

The example [`explorer`](examples/explorer.rs) shows a square and a hex grid, which start with the same map. It draws the path to the cell under the mouse, the cells that an actor can reach in 5 steps, and those that it sees. Click with the left button to move the actor, and with the right button to add or remove a wall:

```sh
cargo run -p bevy_ghx_grid --features pathfinding --example explorer
```

## Cargo features

*Find the list and description in [Cargo.toml](Cargo.toml)*

- `debug-plugin` *[default]*: compiles the grid debug plugin and its systems.
- `reflect` *[default]*: enables `ghx_grid` reflect feature.
- `serde`: enables the `serde` feature of `ghx_grid`.
- `pathfinding`: enables the `pathfinding` feature of `ghx_grid`.

*See also the [main crate](https://github.com/Henauxg/ghx_grid/tree/main/crates/ghx_grid#cargo-features) cargo features*

## Compatible Bevy versions

| **bevy_ghx_grid** | **ghx_grid** | **bevy** |
| :---------------- | :----------- | :------- |
| 0.14              | 0.14         | 0.20     |
| 0.13              | 0.13         | 0.20     |
| 0.12              | 0.12         | 0.20     |
| 0.11              | 0.11         | 0.20     |
| 0.10              | 0.10         | 0.20     |
| 0.9               | 0.9          | 0.19     |
| 0.8               | 0.8          | 0.18     |
| 0.7               | 0.7          | 0.17     |
| 0.6               | 0.6          | 0.16     |
| 0.5               | 0.5          | 0.15     |
| 0.4               | 0.4          | 0.14     |
| 0.3               | 0.3          | 0.13     |
| 0.2               | 0.2          | 0.13     |
| 0.1               | 0.1          | 0.12     |

The [changelog](https://github.com/Henauxg/ghx_grid/blob/main/crates/bevy_ghx_grid/CHANGELOG.md) lists the changes of each version, and how to update from the previous one.

## License

### Code

bevy_ghx_grid is free and open source. All code in this repository is dual-licensed under either:

* MIT License ([LICENSE-MIT](LICENSE-MIT) or [http://opensource.org/licenses/MIT](http://opensource.org/licenses/MIT))
* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or [http://www.apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
