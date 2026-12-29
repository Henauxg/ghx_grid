//! The plugin that draws the grids and their markers.

use std::marker::PhantomData;

use bevy::app::{App, Plugin, PostUpdate};
use bevy::transform::TransformSystems;
use ghx_grid::coordinate_system::CoordinateSystem;

use super::markers::{
    draw_debug_markers_2d, draw_debug_markers_3d, insert_transform_on_new_markers,
    update_marker_positions, MarkersGroup,
};
use super::view::{draw_debug_grids_2d, draw_debug_grids_3d, GridViewGizmoGroup};

/// Draws every square or hex grid that has a [`DebugGridView3d`](super::view::DebugGridView3d) or a
/// [`DebugGridView2d`](super::view::DebugGridView2d), and the
/// [`GridMarker`](super::markers::GridMarker)s on it.
///
/// Add one plugin for each coordinate system that you use.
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

impl<C: CoordinateSystem> Plugin for GridDebugPlugin<C> {
    fn build(&self, app: &mut App) {
        use bevy::ecs::schedule::IntoScheduleConfigs;

        app.add_systems(
            PostUpdate,
            (
                (
                    insert_transform_on_new_markers::<C>,
                    update_marker_positions::<C>,
                )
                    .chain()
                    .before(TransformSystems::Propagate),
                (
                    draw_debug_grids_3d::<C>,
                    draw_debug_grids_2d::<C>,
                    draw_debug_markers_3d::<C>,
                    draw_debug_markers_2d::<C>,
                )
                    .after(TransformSystems::Propagate),
            ),
        );
        if !app.is_plugin_added::<SharedPlugin>() {
            app.add_plugins(SharedPlugin);
        }
    }
}

/// What does not depend on the coordinate system. It is added once.
struct SharedPlugin;

impl Plugin for SharedPlugin {
    fn build(&self, app: &mut App) {
        use bevy::gizmos::AppGizmoBuilder;

        app.init_gizmo_group::<GridViewGizmoGroup>()
            .init_gizmo_group::<MarkersGroup>();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use std::any::TypeId;
    use std::f32::consts::FRAC_PI_6;

    use bevy::app::App;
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
    use ghx_grid::coordinate_system::CoordinateSystem;
    use ghx_grid::hex::coordinates::{Hex2D, Hex3D};
    use ghx_grid::layout::{GridLayout, HexTop};
    use ghx_grid::position::CellPosition;
    use ghx_grid::regular_grid::RegularGrid;

    use super::super::markers::{despawn_markers, spawn_marker, GridMarker, MarkersGroup};
    use super::super::view::{
        DebugGridView, DebugGridView2dBundle, DebugGridView3dBundle, GridViewGizmoGroup,
    };
    use super::GridDebugPlugin;

    fn new_app_without_plugin() -> App {
        use bevy::asset::AssetApp;

        let mut app = App::new();
        app.add_plugins((AssetPlugin::default(), TimePlugin, TransformPlugin));
        app.init_asset::<GizmoAsset>();
        app
    }

    fn new_app() -> App {
        let mut app = new_app_without_plugin();
        app.add_plugins(GridDebugPlugin::<Cartesian3D>::new());
        app.add_plugins(GridDebugPlugin::<Cartesian2D>::new());
        app.add_plugins(GridDebugPlugin::<Hex2D>::new());
        app.add_plugins(GridDebugPlugin::<Hex3D>::new());
        app
    }

    fn add_marker(app: &mut App, grid: Entity, x: u32, y: u32) -> Entity {
        let pos = CellPosition::new_xy(x, y);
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

    fn centre(points: &[Vec3]) -> Vec3 {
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
    fn a_marker_is_drawn_once_with_two_coordinate_systems() {
        let count_points = |app: &mut App| {
            let grid = RegularGrid::new_cartesian_3d(2, 2, 2);
            let view = DebugGridView3dBundle::default();
            let grid = app.world_mut().spawn((grid, view, Transform::default()));
            let grid = grid.id();
            add_marker(app, grid, 0, 0);
            drawn_points::<MarkersGroup>(app).len()
        };
        let mut with_one_plugin = new_app_without_plugin();
        with_one_plugin.add_plugins(GridDebugPlugin::<Cartesian3D>::new());
        let expected = count_points(&mut with_one_plugin);
        assert!(expected > 0);
        assert_eq!(count_points(&mut new_app()), expected);
    }

    #[test]
    fn the_marker_of_a_2d_grid_is_drawn_around_its_cell() {
        let turned = Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_6));
        let tilted = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_6));
        let stretched = turned.with_scale(Vec3::new(3.0, 1.0, 1.0));
        for transform in [turned, tilted, stretched] {
            check_square_marker_in_2d(RegularGrid::new_cartesian_2d(2, 2), transform);
            check_square_marker_in_2d(RegularGrid::new_cartesian_3d(2, 2, 2), transform);
        }
    }

    fn check_square_marker_in_2d<C: CoordinateSystem>(grid: RegularGrid<C>, transform: Transform) {
        let mut app = new_app();
        let grid = app
            .world_mut()
            .spawn((grid, DebugGridView2dBundle::default(), transform))
            .id();
        add_marker(&mut app, grid, 0, 0);

        let points = drawn_points::<MarkersGroup>(&mut app);
        // The outline is 1.05 wide, around the centre of the cell.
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
        assert_near(centre(&lines), Vec3::new(14.0, 22.0, 31.0));
        let marker = drawn_points::<MarkersGroup>(&mut app);
        assert_near(centre(&marker), Vec3::new(13.0, 21.0, 31.0));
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
        let marker_centre = |app: &mut App| centre(&drawn_points::<MarkersGroup>(app));
        assert_near(marker_centre(&mut app), Vec3::new(1.5, 0.5, 0.5));

        app.world_mut().get_mut::<GridMarker>(marker).unwrap().pos = CellPosition::new_xy(2, 3);
        assert_near(marker_centre(&mut app), Vec3::new(2.5, 3.5, 0.5));

        app.world_mut()
            .get_mut::<DebugGridView>(grid)
            .unwrap()
            .cell_size = Vec3::splat(2.0);
        assert_near(marker_centre(&mut app), Vec3::new(5.0, 7.0, 1.0));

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
        assert_near(marker_centre(&mut app), Vec3::new(2.5, 3.5, 0.5));
    }

    #[test]
    fn only_the_markers_that_a_grid_already_has_are_removed() {
        let mut app = new_app();
        let grid = app.world_mut().spawn(RegularGrid::new_hex_2d(2, 2)).id();
        let other_grid = app.world_mut().spawn(RegularGrid::new_hex_2d(2, 2)).id();
        let first = add_marker(&mut app, grid, 0, 0);
        let second = add_marker(&mut app, grid, 1, 0);
        let on_other_grid = add_marker(&mut app, other_grid, 0, 0);
        let other_child = app.world_mut().spawn(Transform::default()).id();
        app.world_mut().entity_mut(grid).add_child(other_child);

        let mut commands = app.world_mut().commands();
        let same_frame = spawn_marker(&mut commands, grid, Color::WHITE, CellPosition::default());
        despawn_markers(&mut commands, grid);
        let new = spawn_marker(&mut commands, grid, Color::WHITE, CellPosition::default());
        app.world_mut().flush();

        let all = [first, second, same_frame, on_other_grid, other_child, new];
        let exists = |entity: &Entity| app.world().get_entity(*entity).is_ok();
        let remaining: Vec<Entity> = all.into_iter().filter(exists).collect();
        assert_eq!(remaining, [on_other_grid, other_child, new]);
    }

    #[test]
    fn markers_of_a_despawned_grid_are_ignored() {
        let mut app = new_app();
        let grid = app.world_mut().spawn(RegularGrid::new_hex_2d(2, 2)).id();
        add_marker(&mut app, grid, 0, 0);
        app.world_mut().despawn(grid);
        despawn_markers(&mut app.world_mut().commands(), grid);
        app.world_mut().flush();
    }

    #[test]
    fn a_hex_grid_and_its_marker_have_the_shape_of_the_layout() {
        for hex_top in [HexTop::Pointy, HexTop::Flat] {
            let cell_size = Vec3::new(2.0, 3.0, 4.0);
            let view = DebugGridView {
                hex_top,
                ..DebugGridView::new(Color::WHITE, cell_size)
            };
            let layout = GridLayout::new(cell_size.to_array()).with_hex_top(hex_top);

            let mut app = new_app();
            let grid = RegularGrid::new_hex_3d(3, 2, 4);
            let grid_size = Vec3::from(layout.grid_size(&grid));
            let pos = CellPosition::new_xy(1, 1);
            let marker_centre = Vec3::from(layout.cell_centre(&grid, pos));
            let view_3d = DebugGridView3dBundle {
                view,
                ..Default::default()
            };
            let grid = app
                .world_mut()
                .spawn((grid, view_3d, Transform::default()))
                .id();
            add_marker(&mut app, grid, pos.x, pos.y);
            let (min, max) = bounds(&drawn_points::<GridViewGizmoGroup>(&mut app));
            assert_near(min, Vec3::ZERO);
            assert_near(max, grid_size);
            let marker = drawn_points::<MarkersGroup>(&mut app);
            assert_near(centre(&marker), marker_centre);
            let (min, max) = bounds(&marker);
            assert_near(max - min, cell_size * 1.05);

            let mut app = new_app();
            let grid = RegularGrid::new_hex_2d(3, 4);
            let grid_size = Vec3::from(layout.grid_size(&grid));
            let view_2d = DebugGridView2dBundle {
                view,
                ..Default::default()
            };
            app.world_mut().spawn((grid, view_2d, Transform::default()));
            let (min, max) = bounds(&drawn_points::<GridViewGizmoGroup>(&mut app));
            assert_near(min, Vec3::ZERO);
            assert_near(max, grid_size.with_z(0.0));
        }
    }

    /// With a flat top, the place of a cell depends on the size of the grid: in 2D, column 0 is at
    /// the top.
    #[test]
    fn a_marker_follows_the_size_of_its_grid() {
        let view = DebugGridView {
            hex_top: HexTop::Flat,
            ..Default::default()
        };
        let pos = CellPosition::new_xy(1, 1);
        let mut app = new_app();
        let view = DebugGridView2dBundle {
            view,
            ..Default::default()
        };
        let small = RegularGrid::new_hex_2d(2, 2);
        let grid = app
            .world_mut()
            .spawn((small, view, Transform::default()))
            .id();
        add_marker(&mut app, grid, pos.x, pos.y);
        app.update();
        let large = RegularGrid::new_hex_2d(5, 5);
        let expected = view.view.layout().cell_centre(&large, pos);
        app.world_mut().entity_mut(grid).insert(large);
        let marker = drawn_points::<MarkersGroup>(&mut app);
        assert_near(centre(&marker), Vec3::from(expected).with_z(0.0));
    }

    #[test]
    fn each_edge_of_a_hex_grid_is_drawn_once() {
        // 9 cells with 6 sides. 16 edges are shared by two cells.
        let (edge_count, outer_count) = (9 * 6 - 16, 9 * 6 - 2 * 16);

        let mut app = new_app();
        let grid = RegularGrid::new_hex_2d(3, 3).looping_x();
        let view = DebugGridView2dBundle::default();
        app.world_mut().spawn((grid, view, Transform::default()));
        let points = drawn_points::<GridViewGizmoGroup>(&mut app);
        assert_eq!(points.len(), 2 * edge_count);

        let mut app = new_app();
        let grid = RegularGrid::new_hex_3d(3, 2, 3).looping_x();
        let view = DebugGridView3dBundle::default();
        app.world_mut().spawn((grid, view, Transform::default()));
        let points = drawn_points::<GridViewGizmoGroup>(&mut app);
        // All the edges at the bottom and at the top, those of the outside in between, and the
        // upright ones from the bottom to the top
        let line_count = 2 * edge_count + outer_count + outer_count;
        assert_eq!(points.len(), 2 * line_count);
        let in_mm = |point: &Vec3| (*point * 1000.0).round().as_ivec3().to_array();
        let lines: HashSet<[[i32; 3]; 2]> = points
            .chunks(2)
            .filter_map(|line| line.iter().map(in_mm).collect::<Vec<_>>().try_into().ok())
            .map(|mut line: [[i32; 3]; 2]| {
                line.sort_unstable();
                line
            })
            .collect();
        assert_eq!(lines.len(), line_count);
    }
}
