//! Markers on the cells of a grid.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query};
use bevy::ecs::world::{Ref, World};
use bevy::gizmos::config::GizmoConfigGroup;
use bevy::gizmos::gizmos::Gizmos;
use bevy::math::Vec3;
use bevy::prelude::Visibility;
use bevy::reflect::Reflect;
use bevy::transform::components::{GlobalTransform, Transform};
use ghx_grid::cartesian::coordinates::Cartesian2D;
use ghx_grid::cell_geometry::Tiling;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;

use super::view::{self, DebugGridView, DebugGridView2d, DebugGridView3d};

/// A marker on a cell. It is a child of the grid, as [`spawn_marker`] creates it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GridMarker {
    /// The color of the outline.
    pub color: Color,
    /// The cell that has the marker.
    pub pos: CellPosition,
}

impl GridMarker {
    /// Creates a marker for the cell at `pos`. Spawn it as a child of the grid.
    #[must_use]
    pub fn new(color: Color, pos: CellPosition) -> Self {
        Self { color, pos }
    }
}

/// The group of gizmo settings for markers.
#[derive(Default, Reflect, GizmoConfigGroup, Clone, Copy, Debug)]
pub struct MarkersGroup;

/// Spawns a [`GridMarker`] as a child of a grid, and returns its entity.
pub fn spawn_marker(
    commands: &mut Commands,
    grid_entity: Entity,
    color: Color,
    pos: CellPosition,
) -> Entity {
    let marker_entity = commands.spawn(GridMarker { color, pos }).id();
    commands.entity(grid_entity).add_child(marker_entity);
    marker_entity
}

/// Removes every [`GridMarker`] that is a child of a grid. It does nothing if the grid no longer
/// exists.
///
/// The commands run in order, so the markers that you spawn after this call stay:
///
/// ```
/// use bevy::color::Color;
/// use bevy::ecs::entity::Entity;
/// use bevy::ecs::system::Commands;
/// use bevy_ghx_grid::debug_plugin::markers::{despawn_markers, spawn_marker};
/// use ghx_grid::position::CellPosition;
///
/// fn mark_only(commands: &mut Commands, grid: Entity, cell: CellPosition) {
///     despawn_markers(commands, grid);
///     spawn_marker(commands, grid, Color::WHITE, cell);
/// }
/// ```
///
/// To remove a single marker, despawn the entity that [`spawn_marker`] returned.
pub fn despawn_markers(commands: &mut Commands, grid_entity: Entity) {
    commands.queue(move |world: &mut World| {
        let Some(children) = world.get::<Children>(grid_entity) else {
            return;
        };
        let is_marker = |&child: &Entity| world.get::<GridMarker>(child).is_some();
        let markers: Vec<Entity> = children.iter().copied().filter(is_marker).collect();
        for marker in markers {
            world.despawn(marker);
        }
    });
}

/// Adds a `Transform` and a `Visibility` to each [`GridMarker`] that has no `Transform` and is a
/// child of an entity with a [`DebugGridView`] and a [`RegularGrid`].
pub fn insert_transform_on_new_markers<C: CoordinateSystem>(
    mut commands: Commands,
    debug_grids: Query<(&DebugGridView, &RegularGrid<C>)>,
    mut new_markers: Query<(&ChildOf, Entity, &GridMarker), Without<Transform>>,
) {
    for (grid_entity, marker_entity, marker) in &mut new_markers {
        if let Ok((view, grid)) = debug_grids.get(grid_entity.parent()) {
            let marker_translation: Vec3 = view.layout().cell_centre(grid, marker.pos).into();
            commands.entity(marker_entity).try_insert((
                Transform::from_translation(marker_translation),
                Visibility::default(),
            ));
        }
    }
}

/// Moves each marker to its cell when it is spawned, when its [`GridMarker`] or the
/// [`RegularGrid`] or the [`DebugGridView`] of its parent changes, or when it becomes a child of
/// another grid.
///
/// Between these changes, it keeps a translation that you set yourself.
pub fn update_marker_positions<C: CoordinateSystem>(
    debug_grids: Query<(Ref<DebugGridView>, Ref<RegularGrid<C>>)>,
    mut markers: Query<(Ref<ChildOf>, Ref<GridMarker>, &mut Transform)>,
) {
    use bevy::ecs::change_detection::DetectChanges;

    for (parent_grid, marker, mut transform) in &mut markers {
        let Ok((view, grid)) = debug_grids.get(parent_grid.parent()) else {
            continue;
        };
        let is_grid_changed = view.is_changed() || grid.is_changed() || parent_grid.is_changed();
        if marker.is_changed() || is_grid_changed {
            let translation: Vec3 = view.layout().cell_centre(&grid, marker.pos).into();
            // A write makes Bevy compute the global transform again.
            if transform.translation != translation {
                transform.translation = translation;
            }
        }
    }
}

/// How much larger than its cell a marker is, so that it is not on the lines of the grid.
const MARKER_SCALE: f32 = 1.05;

/// Draws the markers of the grids that have a [`DebugGridView3d`], for one frame.
pub fn draw_debug_markers_3d<C: CoordinateSystem>(
    mut gizmos: Gizmos<MarkersGroup>,
    debug_grid_views: Query<&DebugGridView, (With<DebugGridView3d>, With<RegularGrid<C>>)>,
    markers: Query<(&ChildOf, &GlobalTransform, &GridMarker)>,
) {
    for (parent_grid, global_transform, marker) in markers.iter() {
        let Ok(view) = debug_grid_views.get(parent_grid.parent()) else {
            continue;
        };
        if !view.display_markers {
            continue;
        }
        let [bottom, top] = marker_outlines::<C>(view, global_transform, MARKER_SCALE);
        for (&bottom, &top) in bottom.iter().zip(&top) {
            gizmos.line(bottom, top, marker.color);
        }
        gizmos.lineloop(bottom, marker.color);
        gizmos.lineloop(top, marker.color);
    }
}

/// Draws the markers of the grids that have a [`DebugGridView2d`], for one frame.
pub fn draw_debug_markers_2d<C: CoordinateSystem>(
    mut gizmos: Gizmos<MarkersGroup>,
    debug_grid_views: Query<&DebugGridView, (With<DebugGridView2d>, With<RegularGrid<C>>)>,
    markers: Query<(&ChildOf, &GlobalTransform, &GridMarker)>,
) {
    use bevy::math::Vec3Swizzles;

    for (parent_grid, global_transform, marker) in markers.iter() {
        let Ok(view) = debug_grid_views.get(parent_grid.parent()) else {
            continue;
        };
        if !view.display_markers {
            continue;
        }
        // The back of the marker stays in the plane of the lines of the grid. This view shows a
        // square grid along X and Y, also if its layers follow Y.
        let [back, _front] = match C::default().tiling() {
            Tiling::Square => marker_outlines::<Cartesian2D>(view, global_transform, 1.0),
            Tiling::Hex => marker_outlines::<C>(view, global_transform, 1.0),
        };
        gizmos.lineloop_2d(back.into_iter().map(|corner| corner.xy()), marker.color);
    }
}

/// Returns the corners of a marker: those at the bottom, and those at the top. In 2D, they are
/// those at the back and those at the front.
fn marker_outlines<C: CoordinateSystem>(
    view: &DebugGridView,
    transform: &GlobalTransform,
    height_scale: f32,
) -> [Vec<Vec3>; 2] {
    let half_height = view::layer_offset::<C>(&view.layout()) / 2.0 * height_scale;
    let corners = view.layout().cell_corners::<C>();
    let heights = [-half_height, half_height];
    heights.map(|height| {
        let corners = corners
            .iter()
            .map(|&corner| Vec3::from(corner) * MARKER_SCALE + height);
        corners
            .map(|corner| transform.transform_point(corner))
            .collect()
    })
}
