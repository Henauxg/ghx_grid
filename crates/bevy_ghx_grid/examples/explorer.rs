//! Shows paths, reachable cells and lines of sight on a square and a hex grid, which start with
//! the same map.
//!
//! - Move the mouse over a cell to see the path to it.
//! - Click with the left button to move the actor there.
//! - Click with the right button to add or remove a wall.

use bevy::prelude::*;
use bevy_ghx_grid::debug_plugin::markers::{self, GridMarker};
use bevy_ghx_grid::debug_plugin::view::{DebugGridView, DebugGridView2dBundle};
use bevy_ghx_grid::debug_plugin::GridDebugPlugin;
use bevy_ghx_grid::ghx_grid::cartesian::coordinates::Cartesian2D;
use bevy_ghx_grid::ghx_grid::coordinate_system::CoordinateSystem;
use bevy_ghx_grid::ghx_grid::grid::CellIndex;
use bevy_ghx_grid::ghx_grid::grid_data::GridData;
use bevy_ghx_grid::ghx_grid::hex::coordinates::Hex2D;
use bevy_ghx_grid::ghx_grid::layout::{GridLayout, HexTop};
use bevy_ghx_grid::ghx_grid::pathfinding::{self, Movement};
use bevy_ghx_grid::ghx_grid::position::CellPosition;
use bevy_ghx_grid::ghx_grid::regular_grid::RegularGrid;
use bevy_ghx_grid::ghx_grid::sight;

/// The map of both grids. A `#` is a wall, and the first line is the top row.
const MAP: [&str; 11] = [
    "............",
    "..###..#....",
    "....#..#....",
    "....#..###..",
    "............",
    ".#....#.....",
    ".#....#..##.",
    ".####.#...#.",
    "......#...#.",
    "..#.......#.",
    "............",
];
const START: (u32, u32) = (5, 5);
/// The cells up to this number of steps away are shown as reachable. A click can move the actor
/// further.
const MAX_STEPS: u32 = 5;

/// The distance between the centres of two neighbours, in pixels.
const CELL_WIDTH: f32 = 44.0;
/// The space between the two grids, and on the left of the legend.
const MARGIN: f32 = 40.0;
const FONT_SIZE: f32 = 17.0;

const BACKGROUND: Color = Color::srgb(0.07, 0.08, 0.10);
const LINES: Color = Color::srgb(0.20, 0.22, 0.26);
const WALL: Color = Color::srgb(0.60, 0.62, 0.68);
const REACHABLE: Color = Color::srgb(0.16, 0.42, 0.72);
const REACHABLE_HIDDEN: Color = Color::srgb(0.10, 0.23, 0.38);
const IN_SIGHT: Color = Color::srgb(0.22, 0.24, 0.29);
const HIDDEN: Color = Color::srgb(0.11, 0.12, 0.15);
const ACTOR: Color = Color::srgb(1.0, 1.0, 1.0);
const PATH: Color = Color::srgb(1.0, 0.65, 0.15);

fn main() {
    let window = Window {
        title: "Grid explorer".into(),
        resolution: (1180, 640).into(),
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(window))
        .add_plugins((
            ExplorerPlugin::<Cartesian2D> {
                name: "Square",
                new_grid: RegularGrid::new_cartesian_2d,
                side: Vec2::NEG_X,
            },
            ExplorerPlugin::<Hex2D> {
                name: "Hex",
                new_grid: RegularGrid::new_hex_2d,
                side: Vec2::X,
            },
        ))
        .insert_resource(ClearColor(BACKGROUND))
        .add_systems(Startup, (spawn_camera, spawn_legend))
        .run();
}

/// Whether there is a wall on each cell. It is a component of the grid.
type Walls<C> = GridData<C, bool, RegularGrid<C>>;

/// The cell of the actor.
#[derive(Component, PartialEq)]
struct ActorCell(CellPosition);

/// The cell under the mouse.
#[derive(Component, PartialEq)]
struct PointedCell(Option<CellPosition>);

/// The colored shape of a cell. It is a child of the grid.
#[derive(Component)]
struct Tile(CellPosition);

/// The disc that shows the actor. It is a child of the grid.
#[derive(Component)]
struct ActorDisc;

/// The text above a grid, with the length of the path.
#[derive(Component)]
struct Title(&'static str);

/// Adds a grid with the coordinate system `C`. The systems are the same for every kind of grid.
#[derive(Clone)]
struct ExplorerPlugin<C: CoordinateSystem> {
    name: &'static str,
    /// Creates the grid from its number of columns and rows.
    new_grid: fn(u32, u32) -> RegularGrid<C>,
    /// The side of the window where the grid is.
    side: Vec2,
}

impl<C: CoordinateSystem> Plugin for ExplorerPlugin<C> {
    fn build(&self, app: &mut App) {
        let explorer = self.clone();
        let spawn = move |commands: Commands,
                          meshes: ResMut<Assets<Mesh>>,
                          materials: ResMut<Assets<ColorMaterial>>| {
            spawn_grid(&explorer, commands, meshes, materials)
        };
        app.add_plugins(GridDebugPlugin::<C>::new())
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                (
                    point_at_cell::<C>,
                    edit_map::<C>,
                    show_map::<C>,
                    show_path::<C>,
                )
                    .chain(),
            );
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn spawn_legend(mut commands: Commands) {
    let steps = format!(": up to {MAX_STEPS} steps away.  ");
    let sections = [
        ("White: actor.  ", ACTOR),
        ("Blue", REACHABLE.lighter(0.2)),
        (&steps, Color::WHITE),
        ("Light grey", WALL),
        (": wall.  Darker: out of sight.  ", Color::WHITE),
        ("Orange", PATH),
        (": path to the mouse.\n", Color::WHITE),
        ("Left click: move the actor.  ", Color::WHITE),
        ("Right click: add or remove a wall.", Color::WHITE),
    ];
    let font = TextFont::from_font_size(FONT_SIZE);
    let node = Node {
        position_type: PositionType::Absolute,
        bottom: px(16),
        left: px(MARGIN),
        ..default()
    };
    let mut legend = commands.spawn((Text::default(), font.clone(), node));
    legend.with_children(|legend| {
        for (text, color) in sections {
            legend.spawn((TextSpan::new(text), font.clone(), TextColor(color)));
        }
    });
}

/// Spawns a grid with its walls, its view, its tiles and its actor.
fn spawn_grid<C: CoordinateSystem>(
    explorer: &ExplorerPlugin<C>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) -> Result {
    let columns = MAP.iter().map(|row| row.len()).max().unwrap_or(0);
    let grid = (explorer.new_grid)(columns as u32, MAP.len() as u32);
    let mut walls: Walls<C> = grid.default_grid_data();
    // The row 0 of the grid is at the bottom.
    for (y, row) in (0..).zip(MAP.iter().rev()) {
        let row_walls = (0..).zip(row.chars()).filter(|&(_, cell)| cell == '#');
        for (x, _) in row_walls {
            if let Some(is_wall) = walls.get_mut((x, y)) {
                *is_wall = true;
            }
        }
    }

    let layout = GridLayout::regular::<C>(CELL_WIDTH, 0.0, HexTop::Pointy);
    let size = Vec3::from(layout.grid_size(&grid)).truncate();
    let centre = explorer.side * (size.x + MARGIN) / 2.0 + Vec2::new(0.0, 16.0);
    let corners = layout.cell_corners::<C>().into_iter();
    let corners = corners.map(|corner| Vec3::from(corner).truncate());
    let tile = meshes.add(ConvexPolygon::new(corners)?);
    let disc = meshes.add(Circle::new(CELL_WIDTH / 4.0));

    let mut entity = commands.spawn((
        DebugGridView2dBundle {
            view: DebugGridView::new(LINES, layout.cell_size.into()),
            ..default()
        },
        ActorCell(START.into()),
        PointedCell(None),
        Transform::from_translation((centre - size / 2.0).extend(0.0)),
        Visibility::default(),
    ));
    entity.with_children(|parent| {
        for cell in grid.positions() {
            parent.spawn((
                Tile(cell),
                Mesh2d(tile.clone()),
                // Each tile has its own material, so that it can change its color.
                MeshMaterial2d(materials.add(HIDDEN)),
                Transform::from_translation(layout.cell_centre(&grid, cell).into()),
            ));
        }
        parent.spawn((
            ActorDisc,
            Mesh2d(disc),
            MeshMaterial2d(materials.add(ACTOR)),
            Transform::default(),
        ));
        parent.spawn((
            Title(explorer.name),
            Text2d::default(),
            TextFont::from_font_size(FONT_SIZE),
            Transform::from_xyz(size.x / 2.0, size.y + 20.0, 0.0),
        ));
    });
    entity.insert((grid, walls));
    Ok(())
}

/// Finds the cell under the mouse.
fn point_at_cell<C: CoordinateSystem>(
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    grid: Single<(
        &RegularGrid<C>,
        &DebugGridView,
        &GlobalTransform,
        &mut PointedCell,
    )>,
) {
    let (camera, camera_transform) = *camera;
    let (grid, view, transform, mut pointed_cell) = grid.into_inner();
    let point = window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world_2d(camera_transform, cursor).ok());
    let cell = point.and_then(|point| {
        // The layout uses points that are relative to the grid.
        let point = transform
            .affine()
            .inverse()
            .transform_point3(point.extend(0.0));
        view.layout().cell_at(grid, point.into())
    });
    pointed_cell.set_if_neq(PointedCell(cell));
}

/// Moves the actor or changes a wall when the user clicks on a cell.
fn edit_map<C: CoordinateSystem>(
    buttons: Res<ButtonInput<MouseButton>>,
    grid: Single<(&PointedCell, &mut ActorCell, &mut Walls<C>)>,
) {
    let (&PointedCell(Some(cell)), mut actor, mut walls) = grid.into_inner() else {
        return;
    };
    let is_wall = walls.get(cell) == Some(&true);
    if buttons.just_pressed(MouseButton::Left) && !is_wall {
        actor.set_if_neq(ActorCell(cell));
    }
    if buttons.just_pressed(MouseButton::Right) && actor.0 != cell {
        if let Some(is_wall) = walls.get_mut(cell) {
            *is_wall = !*is_wall;
        }
    }
}

/// An actor that walks from cell to cell, around the walls. Each step costs 1.
struct Walker<'map, C: CoordinateSystem> {
    walls: &'map Walls<C>,
}

impl<C: CoordinateSystem> Movement for Walker<'_, C> {
    type State = CellIndex;

    fn cell(&self, state: CellIndex) -> CellIndex {
        state
    }

    fn moves(&self, from: CellIndex) -> impl Iterator<Item = (CellIndex, u32)> {
        let neighbours = self.walls.grid().neighbours(from);
        let free = neighbours.filter(|&cell| self.walls.get(cell) == Some(&false));
        free.map(|cell| (cell, 1))
    }

    fn min_cost_heuristic(&self, from: CellIndex, to: CellIndex) -> u32 {
        let grid = self.walls.grid();
        match (grid.pos_from_index(from), grid.pos_from_index(to)) {
            (Some(from), Some(to)) => grid.distance(from, to),
            _ => 0,
        }
    }
}

/// The parts of a grid that both of the next systems use.
type MapData<C> = (&'static Walls<C>, &'static ActorCell, &'static Children);
/// The actor moved, or a wall changed.
type MapChanged<C> = Or<(Changed<Walls<C>>, Changed<ActorCell>)>;
/// The map changed, or the mouse is over another cell.
type MapOrMouseChanged<C> = Or<(MapChanged<C>, Changed<PointedCell>)>;

/// Moves the disc of the actor, and colors the cells that it can reach or see.
fn show_map<C: CoordinateSystem>(
    grid: Single<(MapData<C>, &DebugGridView), MapChanged<C>>,
    tiles: Query<(&Tile, &MeshMaterial2d<ColorMaterial>)>,
    mut discs: Query<&mut Transform, With<ActorDisc>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let ((walls, &ActorCell(actor), children), view) = *grid;
    let grid = walls.grid();
    let Some(from) = grid.index_from_pos(actor) else {
        return;
    };
    let reachable = pathfinding::reachable(&Walker { walls }, from, MAX_STEPS);
    for &child in children {
        if let Ok((&Tile(cell), material)) = tiles.get(child) {
            let index = grid.index_from_pos(cell);
            let is_reachable = index.is_some_and(|index| reachable.cost(index).is_some());
            let is_in_sight = sight::has_line_of_sight(walls, actor, cell);
            let color = match (is_reachable, is_in_sight) {
                _ if walls.get(cell) == Some(&true) => WALL,
                (true, true) => REACHABLE,
                (true, false) => REACHABLE_HIDDEN,
                (false, true) => IN_SIGHT,
                (false, false) => HIDDEN,
            };
            if let Some(mut material) = materials.get_mut(&material.0) {
                material.color = color;
            }
        }
        if let Ok(mut disc) = discs.get_mut(child) {
            let centre = Vec3::from(view.layout().cell_centre(grid, actor));
            // The disc is drawn above the tiles.
            disc.translation = centre.with_z(1.0);
        }
    }
}

/// Marks the cells of the path to the mouse, and writes its length above the grid.
fn show_path<C: CoordinateSystem>(
    grid: Single<(Entity, MapData<C>, &PointedCell), MapOrMouseChanged<C>>,
    old_markers: Query<&GridMarker>,
    mut titles: Query<(&Title, &mut Text2d)>,
    mut commands: Commands,
) {
    let (entity, (walls, &ActorCell(actor), children), &PointedCell(pointed)) = *grid;
    let grid = walls.grid();
    let from = grid.index_from_pos(actor);
    let to = pointed.and_then(|cell| grid.index_from_pos(cell));
    let path = from
        .zip(to)
        .and_then(|(from, to)| pathfinding::astar(&Walker { walls }, from, to, |_| true));

    for &child in children {
        if old_markers.contains(child) {
            commands.entity(child).despawn();
        }
        if let Ok((&Title(name), mut text)) = titles.get_mut(child) {
            text.0 = match (&path, pointed) {
                (Some(path), _) if path.cost == 1 => format!("{name}: 1 step"),
                (Some(path), _) => format!("{name}: {} steps", path.cost),
                (None, Some(_)) => format!("{name}: no path"),
                (None, None) => name.into(),
            };
        }
    }
    let Some(path) = path else {
        return;
    };
    for &index in &path.states {
        if let Some(cell) = grid.pos_from_index(index) {
            markers::spawn_marker(&mut commands, entity, PATH, cell);
        }
    }
}
