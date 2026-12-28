//! The debug view of a grid.

use bevy::color::Color;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::gizmos::config::GizmoConfigGroup;
use bevy::gizmos::gizmos::Gizmos;
use bevy::math::{Vec2, Vec3};
use bevy::reflect::Reflect;
use bevy::transform::components::GlobalTransform;
use ghx_grid::cartesian::coordinates::CartesianCoordinates;
use ghx_grid::regular_grid::RegularGrid;

/// Draws the view of a grid for a `Camera3d`.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[require(DebugGridView)]
pub struct DebugGridView3d;

/// Draws the view of a grid for a `Camera2d`.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[require(DebugGridView)]
pub struct DebugGridView2d;

/// The group of gizmo settings for the lines of a grid.
#[derive(Default, Reflect, GizmoConfigGroup, Clone, Copy, Debug)]
pub struct GridViewGizmoGroup;

/// How to draw a grid. Each frame uses the current values.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct DebugGridView {
    /// Whether to draw the lines of the grid.
    pub display_grid: bool,
    /// Whether to draw the markers of the grid.
    pub display_markers: bool,
    /// The color of the lines.
    pub color: Color,
    /// The size of a cell on each axis, before the transform of the grid is applied. It is
    /// [`Vec3::ONE`] by default.
    pub cell_size: Vec3,
}

impl Default for DebugGridView {
    fn default() -> Self {
        Self {
            display_grid: true,
            display_markers: true,
            color: Default::default(),
            cell_size: Vec3::ONE,
        }
    }
}

impl DebugGridView {
    /// Creates a view that draws the grid and its markers. To hide one of them, change its field.
    #[must_use]
    pub fn new(color: Color, cell_size: Vec3) -> Self {
        Self {
            color,
            cell_size,
            ..Default::default()
        }
    }
}

/// The components that draw a grid for a `Camera3d`. Add them to an entity that has a
/// [`RegularGrid`] and a [`Transform`](bevy::transform::components::Transform).
#[derive(Bundle, Default, Clone, Copy, Debug, PartialEq)]
pub struct DebugGridView3dBundle {
    /// How to draw the grid.
    pub view: DebugGridView,
    /// The component that selects the 3D view.
    pub view_type: DebugGridView3d,
}

/// The components that draw a grid for a `Camera2d`. Add them to an entity that has a
/// [`RegularGrid`] and a [`Transform`](bevy::transform::components::Transform).
#[derive(Bundle, Default, Clone, Copy, Debug, PartialEq)]
pub struct DebugGridView2dBundle {
    /// How to draw the grid.
    pub view: DebugGridView,
    /// The component that selects the 2D view.
    pub view_type: DebugGridView2d,
}

/// Draws the lines of the grids that have a [`DebugGridView3d`], for one frame.
pub fn draw_debug_grids_3d<C: CartesianCoordinates>(
    mut gizmos: Gizmos<GridViewGizmoGroup>,
    debug_grids: Query<(&GlobalTransform, &RegularGrid<C>, &DebugGridView), With<DebugGridView3d>>,
) {
    for (transform, grid, view) in debug_grids.iter() {
        if !view.display_grid {
            continue;
        }
        let end = Vec3 {
            x: (grid.size_x() as f32) * view.cell_size.x,
            y: (grid.size_y() as f32) * view.cell_size.y,
            z: (grid.size_z() as f32) * view.cell_size.z,
        };
        for x in 0..=grid.size_x() {
            let current_x = x as f32 * view.cell_size.x;
            let points = vec![
                transform.transform_point(Vec3::new(current_x, 0., 0.)),
                transform.transform_point(Vec3::new(current_x, end.y, 0.)),
                transform.transform_point(Vec3::new(current_x, end.y, end.z)),
                transform.transform_point(Vec3::new(current_x, 0., end.z)),
                transform.transform_point(Vec3::new(current_x, 0., 0.)),
            ];
            gizmos.linestrip(points, view.color);
        }
        for y in 0..=grid.size_y() {
            let current_y = y as f32 * view.cell_size.y;
            let points = vec![
                transform.transform_point(Vec3::new(0., current_y, 0.)),
                transform.transform_point(Vec3::new(end.x, current_y, 0.)),
                transform.transform_point(Vec3::new(end.x, current_y, end.z)),
                transform.transform_point(Vec3::new(0., current_y, end.z)),
                transform.transform_point(Vec3::new(0., current_y, 0.)),
            ];
            gizmos.linestrip(points, view.color);
        }
        for z in 0..=grid.size_z() {
            let current_z = z as f32 * view.cell_size.z;
            let points = vec![
                transform.transform_point(Vec3::new(0., 0., current_z)),
                transform.transform_point(Vec3::new(end.x, 0., current_z)),
                transform.transform_point(Vec3::new(end.x, end.y, current_z)),
                transform.transform_point(Vec3::new(0., end.y, current_z)),
                transform.transform_point(Vec3::new(0., 0., current_z)),
            ];
            gizmos.linestrip(points, view.color);
        }
    }
}

/// Draws the lines of the grids that have a [`DebugGridView2d`], for one frame.
pub fn draw_debug_grids_2d<C: CartesianCoordinates>(
    mut gizmos: Gizmos<GridViewGizmoGroup>,
    debug_grids: Query<(&GlobalTransform, &RegularGrid<C>, &DebugGridView), With<DebugGridView2d>>,
) {
    use bevy::math::Vec3Swizzles;

    for (transform, grid, view) in debug_grids.iter() {
        if !view.display_grid {
            continue;
        }
        let end = Vec2 {
            x: (grid.size_x() as f32) * view.cell_size.x,
            y: (grid.size_y() as f32) * view.cell_size.y,
        };
        for y in 0..=grid.size_y() {
            let current_y = y as f32 * view.cell_size.y;
            let from = transform.transform_point(Vec3::new(0., current_y, 0.));
            let to = transform.transform_point(Vec3::new(end.x, current_y, 0.));
            gizmos.line_2d(from.xy(), to.xy(), view.color);
        }
        for x in 0..=grid.size_x() {
            let current_x = x as f32 * view.cell_size.x;
            let from = transform.transform_point(Vec3::new(current_x, 0., 0.));
            let to = transform.transform_point(Vec3::new(current_x, end.y, 0.));
            gizmos.line_2d(from.xy(), to.xy(), view.color);
        }
    }
}

/// Shows or hides the lines of every grid.
///
/// ```
/// use bevy::input::common_conditions::input_just_pressed;
/// use bevy::prelude::*;
/// use bevy_ghx_grid::debug_plugin::toggle_debug_grids_visibilities;
///
/// let toggle = toggle_debug_grids_visibilities.run_if(input_just_pressed(KeyCode::F1));
/// App::new().add_systems(Update, toggle);
/// ```
pub fn toggle_debug_grids_visibilities(mut grid_views: Query<&mut DebugGridView>) {
    for mut view in grid_views.iter_mut() {
        view.display_grid = !view.display_grid;
    }
}

/// Shows or hides the markers of every grid.
///
/// Use it like [`toggle_debug_grids_visibilities`].
pub fn toggle_grid_markers_visibilities(mut grid_views: Query<&mut DebugGridView>) {
    for mut view in grid_views.iter_mut() {
        view.display_markers = !view.display_markers;
    }
}
