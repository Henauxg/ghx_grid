//! Markers on the cells of a grid.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::{Message, MessageReader};
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query};
use bevy::ecs::world::Ref;
use bevy::gizmos::config::GizmoConfigGroup;
use bevy::gizmos::gizmos::Gizmos;
use bevy::math::Vec2;
use bevy::prelude::Visibility;
use bevy::reflect::Reflect;
use bevy::transform::components::{GlobalTransform, Transform};
use ghx_grid::position::GridPosition;

use super::translation::get_translation_from_grid_pos_3d;
use super::view::{DebugGridView, DebugGridView2d, DebugGridView3d};

/// A message that removes markers.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerDespawnEvent {
    /// Removes this marker.
    Marker(Entity),
    /// Removes every marker of this grid.
    Grid(Entity),
    /// Removes every marker of every grid.
    All,
}

/// A marker on a cell. It is a child of the grid, as [`spawn_marker`] creates it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GridMarker {
    /// The color of the outline.
    pub color: Color,
    /// The cell that has the marker.
    pub pos: GridPosition,
}

impl GridMarker {
    /// Creates a marker for the cell at `pos`. Spawn it as a child of the grid.
    #[must_use]
    pub fn new(color: Color, pos: GridPosition) -> Self {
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
    pos: GridPosition,
) -> Entity {
    let marker_entity = commands.spawn(GridMarker { color, pos }).id();
    commands.entity(grid_entity).add_child(marker_entity);
    marker_entity
}

/// Removes the markers that each [`MarkerDespawnEvent`] names, and skips those that no longer
/// exist.
///
/// [`GridDebugPlugin`](super::plugin::GridDebugPlugin) runs this system in
/// [`PostUpdate`](bevy::app::PostUpdate). If you add it yourself, run it after the systems that
/// write the messages.
pub fn despawn_debug_markers(
    mut commands: Commands,
    mut marker_events: MessageReader<MarkerDespawnEvent>,
    markers: Query<(&ChildOf, Entity), With<GridMarker>>,
) {
    for marker_event in marker_events.read() {
        match marker_event {
            MarkerDespawnEvent::Marker(marker_entity) => {
                if markers.get(*marker_entity).is_ok() {
                    commands.entity(*marker_entity).despawn();
                }
            }
            MarkerDespawnEvent::Grid(grid_entity) => {
                for (parent_grid, marker_entity) in markers.iter() {
                    if parent_grid.parent() == *grid_entity {
                        commands.entity(marker_entity).despawn();
                    }
                }
            }
            MarkerDespawnEvent::All => {
                for (_parent_grid, marker_entity) in markers.iter() {
                    commands.entity(marker_entity).despawn();
                }
            }
        }
    }
}

/// Adds a `Transform` and a `Visibility` to each [`GridMarker`] that has no `Transform` and is a
/// child of an entity with a [`DebugGridView`].
pub fn insert_transform_on_new_markers(
    mut commands: Commands,
    debug_grid_views: Query<&DebugGridView>,
    mut new_markers: Query<(&ChildOf, Entity, &GridMarker), Without<Transform>>,
) {
    for (grid_entity, marker_entity, marker) in &mut new_markers {
        if let Ok(view) = debug_grid_views.get(grid_entity.parent()) {
            let marker_translation = get_translation_from_grid_pos_3d(&marker.pos, &view.cell_size);
            commands.entity(marker_entity).try_insert((
                Transform::from_translation(marker_translation),
                Visibility::default(),
            ));
        }
    }
}

/// Moves each marker to its cell when it is spawned, when its [`GridMarker`] or the
/// [`DebugGridView`] of its grid changes, or when it becomes a child of another grid.
///
/// Between these changes, it keeps a translation that you set yourself.
pub fn update_marker_positions(
    debug_grid_views: Query<Ref<DebugGridView>>,
    mut markers: Query<(Ref<ChildOf>, Ref<GridMarker>, &mut Transform)>,
) {
    use bevy::ecs::change_detection::DetectChanges;

    for (parent_grid, marker, mut transform) in &mut markers {
        let Ok(view) = debug_grid_views.get(parent_grid.parent()) else {
            continue;
        };
        if marker.is_changed() || view.is_changed() || parent_grid.is_changed() {
            let translation = get_translation_from_grid_pos_3d(&marker.pos, &view.cell_size);
            // A write makes Bevy compute the global transform again.
            if transform.translation != translation {
                transform.translation = translation;
            }
        }
    }
}

/// Draws the markers of the grids that have a [`DebugGridView3d`], for one frame.
pub fn draw_debug_markers_3d(
    mut gizmos: Gizmos<MarkersGroup>,
    debug_grid_views: Query<&DebugGridView, With<DebugGridView3d>>,
    markers: Query<(&ChildOf, &GlobalTransform, &GridMarker)>,
) {
    for (parent_grid, global_transform, marker) in markers.iter() {
        if let Ok(view) = debug_grid_views.get(parent_grid.parent()) {
            if !view.display_markers {
                continue;
            }
            gizmos.cube(
                // Scale a bit so that it is not on the grid outlines.
                global_transform.mul_transform(Transform::from_scale(view.cell_size * 1.05)),
                marker.color,
            );
        }
    }
}

/// Draws the markers of the grids that have a [`DebugGridView2d`], for one frame.
pub fn draw_debug_markers_2d(
    mut gizmos: Gizmos<MarkersGroup>,
    debug_grid_views: Query<&DebugGridView, With<DebugGridView2d>>,
    markers: Query<(&ChildOf, &GlobalTransform, &GridMarker)>,
) {
    use bevy::math::Vec3Swizzles;

    for (parent_grid, global_transform, marker) in markers.iter() {
        if let Ok(view) = debug_grid_views.get(parent_grid.parent()) {
            if !view.display_markers {
                continue;
            }
            // The corners of the cell, seen from its center. The lines of the grid are at the back
            // of the cell. Scale a bit so that the marker is not on them.
            let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| {
                let corner = (Vec2::new(x, y) * 1.05).extend(-0.5) * view.cell_size;
                global_transform.transform_point(corner).xy()
            });
            gizmos.lineloop_2d(corners, marker.color);
        }
    }
}
