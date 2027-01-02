# Changelog

## Version 0.14.0 (not released)

### Changed

- Updated `ghx_grid` to 0.14, which changes `Aim` and the corners from which areas start. Its [changelog](https://github.com/Henauxg/ghx_grid/blob/main/crates/ghx_grid/CHANGELOG.md) explains how to update

## Version 0.13.0 (2027-01-01)

### Changed

- Updated `ghx_grid` to 0.13, which changes the arguments of `Area::cone` and `Area::line`. Its [changelog](https://github.com/Henauxg/ghx_grid/blob/main/crates/ghx_grid/CHANGELOG.md) explains how to update

## Version 0.12.0 (2026-12-30)

### Added

- The example `explorer`, which shows paths, reachable cells and lines of sight on a square and a hex grid
- `debug_plugin::markers::despawn_markers`, which removes the markers of a grid. It queues a command, so the markers that you spawn after the call stay

### Changed

- Updated `ghx_grid` to 0.12, which renames `GridIndex` to `CellIndex` and `GridPosition` to `CellPosition`, and where the indexes of cells, directions and rotations are types of their own. Its [changelog](https://github.com/Henauxg/ghx_grid/blob/main/crates/ghx_grid/CHANGELOG.md) explains how to update

### Removed

- The message `MarkerDespawnEvent` and the system `despawn_debug_markers`. The message removed markers at the end of the frame, including those spawned after it was written. To update:

| 0.11 | 0.12 |
| --- | --- |
| `MarkerDespawnEvent::Marker(marker)` | `commands.entity(marker).try_despawn()` |
| `MarkerDespawnEvent::Grid(grid)` | `despawn_markers(&mut commands, grid)` |
| `MarkerDespawnEvent::All` | `despawn_markers` for each grid |

## Version 0.11.0 (2026-12-29)

- Updated to `ghx_grid` v0.11.0. Its [changelog](https://github.com/Henauxg/ghx_grid/blob/main/crates/ghx_grid/CHANGELOG.md) lists the renamed types, such as `CartesianGrid`, which is now `RegularGrid`.
- The manifest gives the oldest supported version of Rust, 1.97.1. Bevy 0.20 needs it
- Added the feature `pathfinding`, which turns on the feature of the same name in `ghx_grid`
- The debug plugin also draws hex grids, with a pointy or a flat top: see `DebugGridView::hex_top`
- Renamed `DebugGridView::node_size` to `cell_size`
- Replaced the `get_translation_from_grid_*` functions with the type `GridLayout` of `ghx_grid`. `DebugGridView::layout` returns the one of a view:

```rust
// 0.10
let translation = get_translation_from_grid_coords_3d(x, y, z, &view.node_size);

// 0.11
let translation = Vec3::from(view.layout().cell_centre(&grid, (x, y, z).into()));
```

- Fixed the markers, which were drawn twice in an app with one `GridDebugPlugin` for 2D grids and one for 3D grids
- Fixed the outline of a marker on a grid that is turned or scaled, which could turn the wrong way or have the wrong size
- Fixed the lines of a grid that is a child of another entity, which ignored the transform of its parents
- Markers now move when `GridMarker::pos`, the `DebugGridView` or the `RegularGrid` changes, or when they become children of another grid. On a grid that has a `DebugGridView`, the plugin also sets the translation of a marker that you spawn with a `Transform`. It keeps the rotation and the scale.
- The lines now use the gizmo settings of `GridViewGizmoGroup`, and the markers those of `MarkersGroup`. Settings of the default group no longer apply to them.
- The lines are now drawn in `PostUpdate`, after the transforms are propagated, instead of in `Update`
- The systems `insert_transform_on_new_markers`, `draw_debug_markers_3d` and `draw_debug_markers_2d` now take the coordinate system as a type parameter, such as `draw_debug_markers_3d::<Cartesian3D>`
- Added `Clone`, `Copy` and `Debug` to the public types, and `PartialEq` to the components, the bundles and `MarkerDespawnEvent`
- `GridMarker` is now `#[non_exhaustive]`: create it with `GridMarker::new` or `spawn_marker`
- `DebugGridView::new` no longer takes `bool` parameters. It displays the grid and its markers:

```rust
// 0.10
let view = DebugGridView::new(false, true, color, node_size);

// 0.11
let view = DebugGridView {
    display_grid: false,
    ..DebugGridView::new(color, cell_size)
};
```

## Version 0.10.0 (2026-10-13)

- Update to use `ghx_grid` v0.10.0 and `bevy` 0.20.0

## Version 0.9.0 (2026-08-23)

- Update to use `ghx_grid` v0.9.0 and `bevy` 0.19.0
- Added a `Default` implementation for `GridDebugPlugin`

## Version 0.8.0 (2026-01-18)

- Update to use `ghx_grid` v0.8.0 and `bevy` 0.18.0

## Version 0.7.0 (2025-10-15)

- Update to use `ghx_grid` v0.7.0 and `bevy` 0.17.0

## Version 0.6.0 (2025-06-24)

- Update to use `ghx_grid` v0.6.0 and `bevy` 0.16.0

## Version 0.5.0 (2025-03-12)

- Update to use `ghx_grid` v0.5 and `bevy` 0.15.0
- Rename `GridViewGroup` to `GridViewGizmoGroup`
- Require component `DebugGridView` for `DebugGridView2d` & `DebugGridView3d`

## Version 0.4.0 (2024-10-24)

- Update to use `ghx_grid` v0.4 and `bevy` 0.14.0

## Version 0.3.0 (2024-09-21)

- Update to use `ghx_grid` v0.3

## Version 0.2.1 (2024-05-16)

- Added `GizmoConfigGroup`: `MarkersGroup` and `GridViewGroup` 
