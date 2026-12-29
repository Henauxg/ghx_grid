//! Bevy plugins and utilities for the 2D and 3D grids of [`ghx_grid`], which this crate exports.
//!
//! With the feature `debug-plugin`, which is on by default, a square or hex grid can be drawn
//! with markers on some of its cells:
//!
#![cfg_attr(feature = "debug-plugin", doc = "```no_run")]
#![cfg_attr(not(feature = "debug-plugin"), doc = "```ignore")]
//! use bevy::prelude::*;
//! use bevy_ghx_grid::debug_plugin::markers::spawn_marker;
//! use bevy_ghx_grid::debug_plugin::view::DebugGridView;
//! use bevy_ghx_grid::debug_plugin::{DebugGridView3dBundle, GridDebugPlugin};
//! use bevy_ghx_grid::ghx_grid::cartesian::coordinates::Cartesian3D;
//! use bevy_ghx_grid::ghx_grid::position::CellPosition;
//! use bevy_ghx_grid::ghx_grid::regular_grid::RegularGrid;
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, GridDebugPlugin::<Cartesian3D>::new()))
//!         .add_systems(Startup, spawn_grid)
//!         .run();
//! }
//!
//! fn spawn_grid(mut commands: Commands) {
//!     commands.spawn((
//!         Camera3d::default(),
//!         Transform::from_xyz(4.0, 10.0, 20.0).looking_at(Vec3::new(4.0, 1.0, 4.0), Vec3::Y),
//!     ));
//!     let view = DebugGridView::new(Color::WHITE, Vec3::ONE);
//!     let grid = commands
//!         .spawn((
//!             RegularGrid::new_cartesian_3d(8, 2, 8),
//!             DebugGridView3dBundle { view, ..default() },
//!             Transform::default(),
//!         ))
//!         .id();
//!     let red = Color::srgb(1.0, 0.0, 0.0);
//!     spawn_marker(&mut commands, grid, red, CellPosition::new(3, 0, 5));
//! }
//! ```

pub use ghx_grid;

#[cfg(feature = "debug-plugin")]
pub mod debug_plugin;
