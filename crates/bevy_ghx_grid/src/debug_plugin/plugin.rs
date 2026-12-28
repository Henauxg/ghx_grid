//! The plugin that draws the grids and their markers.

use std::marker::PhantomData;

use bevy::app::{App, Plugin, PostUpdate};
use bevy::transform::TransformSystems;
use ghx_grid::cartesian::coordinates::CartesianCoordinates;
use ghx_grid::coordinate_system::CoordinateSystem;

use super::markers::{
    despawn_debug_markers, draw_debug_markers_2d, draw_debug_markers_3d,
    insert_transform_on_new_markers, update_marker_positions, MarkerDespawnEvent, MarkersGroup,
};
use super::view::{draw_debug_grids_2d, draw_debug_grids_3d, GridViewGizmoGroup};

/// Draws every square grid that has a [`DebugGridView3d`](super::view::DebugGridView3d) or a
/// [`DebugGridView2d`](super::view::DebugGridView2d), and the
/// [`GridMarker`](super::markers::GridMarker)s on it.
///
/// Add one plugin for each square coordinate system that you use.
#[derive(Clone, Copy, Debug)]
pub struct GridDebugPlugin<C: CoordinateSystem> {
    typestate: PhantomData<C>,
}

impl<C: CoordinateSystem> GridDebugPlugin<C> {
    /// Creates the plugin for the grids that use the coordinate system `C`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            typestate: PhantomData,
        }
    }
}

impl<C: CoordinateSystem> Default for GridDebugPlugin<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: CartesianCoordinates> Plugin for GridDebugPlugin<C> {
    fn build(&self, app: &mut App) {
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::gizmos::AppGizmoBuilder;

        app.add_systems(
            PostUpdate,
            (draw_debug_grids_3d::<C>, draw_debug_grids_2d::<C>).after(TransformSystems::Propagate),
        )
        .init_gizmo_group::<GridViewGizmoGroup>();
        if !app.is_plugin_added::<MarkerPlugin>() {
            app.add_plugins(MarkerPlugin);
        }
    }
}

/// Draws the markers of every grid. It is added once, because the markers do not depend on the
/// coordinate system.
struct MarkerPlugin;

impl Plugin for MarkerPlugin {
    fn build(&self, app: &mut App) {
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::gizmos::AppGizmoBuilder;

        app.add_systems(
            PostUpdate,
            (
                (
                    despawn_debug_markers,
                    insert_transform_on_new_markers,
                    update_marker_positions,
                )
                    .chain()
                    .before(TransformSystems::Propagate),
                (draw_debug_markers_3d, draw_debug_markers_2d).after(TransformSystems::Propagate),
            ),
        )
        .add_message::<MarkerDespawnEvent>()
        .init_gizmo_group::<MarkersGroup>();
    }
}

#[cfg(test)]
mod tests {
    use std::any::TypeId;
    use std::f32::consts::FRAC_PI_6;

    use bevy::app::{App, PostUpdate};
    use bevy::asset::{AssetPlugin, Assets};
    use bevy::color::Color;
    use bevy::ecs::entity::Entity;
    use bevy::gizmos::config::GizmoConfigGroup;
    use bevy::gizmos::{GizmoAsset, GizmoHandles};
    use bevy::math::{Quat, Vec3};
    use bevy::time::TimePlugin;
    use bevy::transform::components::Transform;
    use bevy::transform::TransformPlugin;
    use ghx_grid::cartesian::coordinates::{Cartesian2D, Cartesian3D};
    use ghx_grid::position::GridPosition;
    use ghx_grid::regular_grid::RegularGrid;

    use super::super::markers::{spawn_marker, GridMarker, MarkersGroup};
    use super::super::view::{
        DebugGridView, DebugGridView2dBundle, DebugGridView3dBundle, GridViewGizmoGroup,
    };
    use super::GridDebugPlugin;

    fn new_app() -> App {
        use bevy::asset::AssetApp;

        let mut app = App::new();
        app.add_plugins((AssetPlugin::default(), TimePlugin, TransformPlugin));
        app.init_asset::<GizmoAsset>();
        app.add_plugins(GridDebugPlugin::<Cartesian3D>::new());
        app.add_plugins(GridDebugPlugin::<Cartesian2D>::new());
        app
    }

    fn add_marker(app: &mut App, grid: Entity, x: u32, y: u32) -> Entity {
        let pos = GridPosition::new_xy(x, y);
        let marker = spawn_marker(&mut app.world_mut().commands(), grid, Color::WHITE, pos);
        app.world_mut().flush();
        marker
    }

    /// Runs a frame, and returns the points that it draws with the settings of the group `G`.
    fn drawn_points<G: GizmoConfigGroup>(app: &mut App) -> Vec<Vec3> {
        app.update();
        let handles = app.world().resource::<GizmoHandles>().handles();
        let Some(Some(handle)) = handles.get(&TypeId::of::<G>()) else {
            return Vec::new();
        };
        let assets = app.world().resource::<Assets<GizmoAsset>>();
        let buffer = assets.get(handle).unwrap().buffer().buffer();
        let points = buffer.list_positions.iter().chain(buffer.strip_positions);
        points.copied().filter(|point| point.is_finite()).collect()
    }

    fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
        let min = points.iter().copied().reduce(Vec3::min).unwrap();
        let max = points.iter().copied().reduce(Vec3::max).unwrap();
        (min, max)
    }

    fn center(points: &[Vec3]) -> Vec3 {
        let (min, max) = bounds(points);
        (min + max) / 2.0
    }

    fn assert_near(point: Vec3, expected: Vec3) {
        assert!(
            point.distance(expected) < 0.001,
            "{point} is not {expected}"
        );
    }

    #[test]
    fn two_coordinate_systems_share_the_marker_systems() {
        let system_count = |app: &App| app.get_schedule(PostUpdate).unwrap().graph().systems.len();
        let mut app = App::new();
        app.add_plugins(GridDebugPlugin::<Cartesian3D>::new());
        let with_one_plugin = system_count(&app);
        app.add_plugins(GridDebugPlugin::<Cartesian2D>::new());
        // The systems that draw the lines, in 2D and in 3D.
        assert_eq!(system_count(&app), with_one_plugin + 2);
    }

    #[test]
    fn the_marker_of_a_2d_grid_is_drawn_around_its_cell() {
        let turned = Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_6));
        let tilted = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_6));
        let stretched = turned.with_scale(Vec3::new(3.0, 1.0, 1.0));
        for transform in [turned, tilted, stretched] {
            let mut app = new_app();
            let grid = RegularGrid::new_cartesian_2d(2, 2);
            let grid = app
                .world_mut()
                .spawn((grid, DebugGridView2dBundle::default(), transform))
                .id();
            add_marker(&mut app, grid, 0, 0);

            let points = drawn_points::<MarkersGroup>(&mut app);
            // The outline is 1.05 wide, around the center of the cell.
            for (x, y) in [
                (-0.025, -0.025),
                (1.025, -0.025),
                (1.025, 1.025),
                (-0.025, 1.025),
            ] {
                let corner = transform.transform_point(Vec3::new(x, y, 0.0));
                let corner = corner.with_z(0.0);
                let is_drawn = points.iter().any(|point| point.distance(corner) < 0.001);
                assert!(is_drawn, "{corner} is not in {points:?}");
            }
        }
    }

    #[test]
    fn a_grid_and_its_markers_follow_a_parent() {
        let mut app = new_app();
        let parent = app
            .world_mut()
            .spawn(Transform::from_xyz(10.0, 20.0, 30.0).with_scale(Vec3::splat(2.0)))
            .id();
        let grid = RegularGrid::new_cartesian_3d(4, 2, 1);
        let grid = app
            .world_mut()
            .spawn((grid, DebugGridView3dBundle::default(), Transform::default()))
            .id();
        app.world_mut().entity_mut(parent).add_child(grid);
        add_marker(&mut app, grid, 1, 0);

        let lines = drawn_points::<GridViewGizmoGroup>(&mut app);
        assert_near(center(&lines), Vec3::new(14.0, 22.0, 31.0));
        let marker = drawn_points::<MarkersGroup>(&mut app);
        assert_near(center(&marker), Vec3::new(13.0, 21.0, 31.0));
        let (min, max) = bounds(&marker);
        assert_near(max - min, Vec3::splat(2.1));
    }

    #[test]
    fn a_marker_moves_with_its_position_the_cell_size_and_the_grid() {
        let mut app = new_app();
        let grid = RegularGrid::new_cartesian_3d(4, 4, 1);
        let grid = app
            .world_mut()
            .spawn((grid, DebugGridView3dBundle::default(), Transform::default()))
            .id();
        let marker = add_marker(&mut app, grid, 1, 0);
        let marker_center = |app: &mut App| center(&drawn_points::<MarkersGroup>(app));
        assert_near(marker_center(&mut app), Vec3::new(1.5, 0.5, 0.5));

        app.world_mut().get_mut::<GridMarker>(marker).unwrap().pos = GridPosition::new_xy(2, 3);
        assert_near(marker_center(&mut app), Vec3::new(2.5, 3.5, 0.5));

        app.world_mut()
            .get_mut::<DebugGridView>(grid)
            .unwrap()
            .cell_size = Vec3::splat(2.0);
        assert_near(marker_center(&mut app), Vec3::new(5.0, 7.0, 1.0));

        let other = RegularGrid::new_cartesian_3d(4, 4, 1);
        let other = app
            .world_mut()
            .spawn((
                other,
                DebugGridView3dBundle::default(),
                Transform::default(),
            ))
            .id();
        app.update();
        app.world_mut().entity_mut(other).add_child(marker);
        assert_near(marker_center(&mut app), Vec3::new(2.5, 3.5, 0.5));
    }
}
