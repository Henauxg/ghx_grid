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
use ghx_grid::cell_geometry::Tiling;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::layout::{GridLayout, HexTop};
use ghx_grid::position::GridPosition;
use ghx_grid::regular_grid::RegularGrid;

/// Draws the view of a grid for a `Camera3d`.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[require(DebugGridView)]
pub struct DebugGridView3d;

/// Draws the view of a grid for a `Camera2d`, which looks at the X and Y axes.
///
/// It does not support [`Hex3D`](ghx_grid::hex::coordinates::Hex3D) grids, whose layers are only
/// lines from this side. Use a `Hex2D` grid or a [`DebugGridView3d`] instead.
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
    /// [`Vec3::ONE`] by default, which gives hexes that are a bit too short between two opposite
    /// corners. For hexes with equal sides, use the `cell_size` of [`GridLayout::regular`].
    pub cell_size: Vec3,
    /// What is at the top of a cell of a hex grid. On such a grid, `cell_size` is the size of the
    /// box around a cell.
    pub hex_top: HexTop,
}

impl Default for DebugGridView {
    fn default() -> Self {
        Self {
            display_grid: true,
            display_markers: true,
            color: Default::default(),
            cell_size: Vec3::ONE,
            hex_top: HexTop::default(),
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

    /// Returns the layout that converts between cells and points, relative to the grid.
    #[must_use]
    pub fn layout(&self) -> GridLayout {
        GridLayout::new(self.cell_size.to_array()).with_hex_top(self.hex_top)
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
pub fn draw_debug_grids_3d<C: CoordinateSystem>(
    mut gizmos: Gizmos<GridViewGizmoGroup>,
    debug_grids: Query<(&GlobalTransform, &RegularGrid<C>, &DebugGridView), With<DebugGridView3d>>,
) {
    for (transform, grid, view) in debug_grids.iter() {
        if !view.display_grid {
            continue;
        }
        if grid.coord_system().tiling() == Tiling::Hex {
            for line in hex_lines_3d(grid, view.layout()) {
                let [from, to] = line.map(|point| transform.transform_point(point));
                gizmos.line(from, to, view.color);
            }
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
pub fn draw_debug_grids_2d<C: CoordinateSystem>(
    mut gizmos: Gizmos<GridViewGizmoGroup>,
    debug_grids: Query<(&GlobalTransform, &RegularGrid<C>, &DebugGridView), With<DebugGridView2d>>,
) {
    use bevy::math::Vec3Swizzles;

    for (transform, grid, view) in debug_grids.iter() {
        if !view.display_grid {
            continue;
        }
        if grid.coord_system().tiling() == Tiling::Hex {
            for line in hex_lines_2d(grid, view.layout()) {
                let [from, to] = line.map(|point| transform.transform_point(point));
                gizmos.line_2d(from.xy(), to.xy(), view.color);
            }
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

/// Returns the difference between the centres of a cell and of the one above it.
pub(super) fn layer_offset<C: CoordinateSystem>(layout: &GridLayout) -> Vec3 {
    let system = C::default();
    let cell = GridPosition::default();
    layout
        .offset::<C>(cell, system.delta(cell, system.up(), 1))
        .into()
}

/// A side of a hex, at half the height of the cell.
struct HexSide {
    corners: [Vec3; 2],
    /// Whether there is no cell behind this side.
    is_outer: bool,
}

/// The bottom layer of a hex grid. Every layer has the same shape.
struct HexLayer<C: CoordinateSystem> {
    /// A grid with this layer only. Its axes do not loop, so that the lines show where the grid
    /// ends.
    grid: RegularGrid<C>,
    layout: GridLayout,
    /// The two corners of each side of a cell, from its centre.
    side_corners: Vec<[Vec3; 2]>,
    /// How many layers the whole grid has.
    layer_count: u32,
}

impl<C: CoordinateSystem> HexLayer<C> {
    fn new(grid: &RegularGrid<C>, layout: GridLayout) -> Self {
        let system = grid.coord_system().clone();
        let (size_x, size_y, size_z) = (grid.size_x(), grid.size_y(), grid.size_z());
        let up = system.delta(GridPosition::default(), system.up(), 1);
        let (layer_count, grid) = if up.dy == 0 {
            (size_z, RegularGrid::new(size_x, size_y, 1, system))
        } else {
            (size_y, RegularGrid::new(size_x, 1, size_z, system))
        };
        let corners = layout.cell_corners::<C>();
        let mut side_corners = Vec::new();
        if let Some(&last) = corners.last() {
            let mut previous = last;
            for corner in corners {
                side_corners.push([previous, corner].map(Vec3::from));
                previous = corner;
            }
        }
        Self {
            grid,
            layout,
            side_corners,
            layer_count,
        }
    }

    /// Returns the sides of every cell. A side between two cells is only returned once.
    fn sides(&self) -> impl Iterator<Item = HexSide> + '_ {
        let indexes = self.grid.indexes();
        let cells = indexes.filter_map(|index| self.grid.pos_from_index(index));
        cells.flat_map(move |cell| {
            let centre = Vec3::from(self.layout.cell_centre(&self.grid, cell));
            let directions = self.grid.coord_system().directions().iter();
            let sides = directions.zip(&self.side_corners).enumerate();
            sides.filter_map(move |(index, (&direction, corners))| {
                let is_outer = self.grid.step(cell, direction).is_none();
                let is_drawn = is_outer || index < self.side_corners.len() / 2;
                is_drawn.then(|| HexSide {
                    corners: corners.map(|corner| centre + corner),
                    is_outer,
                })
            })
        })
    }
}

/// Returns the lines around each cell of a hex grid, at the back of the cells.
fn hex_lines_2d<C: CoordinateSystem>(grid: &RegularGrid<C>, layout: GridLayout) -> Vec<[Vec3; 2]> {
    let half_height = layer_offset::<C>(&layout) / 2.0;
    let layer = HexLayer::new(grid, layout);
    let lines = layer.sides().map(|side| side.corners);
    lines
        .map(|line| line.map(|corner| corner - half_height))
        .collect()
}

/// Returns the lines on the outside of a hex grid: around each cell at the bottom and at the top,
/// around each layer, and upright at each outer corner.
fn hex_lines_3d<C: CoordinateSystem>(grid: &RegularGrid<C>, layout: GridLayout) -> Vec<[Vec3; 2]> {
    let height = layer_offset::<C>(&layout);
    let layer = HexLayer::new(grid, layout);
    if layer.layer_count == 0 {
        return Vec::new();
    }
    let to_top = height * layer.layer_count as f32;
    let mut lines = Vec::new();
    for HexSide { corners, is_outer } in layer.sides() {
        let bottom = corners.map(|corner| corner - height / 2.0);
        lines.extend([bottom, bottom.map(|corner| corner + to_top)]);
        if is_outer {
            let between = (1..layer.layer_count).map(|index| height * index as f32);
            lines.extend(between.map(|height| bottom.map(|corner| corner + height)));
            // Each corner on the outside is the first one of a side, and the last one of another.
            let [first, _last] = bottom;
            lines.push([first, first + to_top]);
        }
    }
    lines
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
