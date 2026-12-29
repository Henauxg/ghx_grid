//! Areas described by their geometry, such as an explosion, an aura or a breath.
//!
//! A [`CellShape`](crate::cell_shape::CellShape) is a fixed set of cells. An [`Area`] can aim at
//! any cell, and stop at obstacles.

use std::cell::OnceCell;
use std::slice;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize};

use crate::cell_geometry::{ExactOffset, Tiling};
use crate::cell_set::CellSet;
use crate::coordinate_system::CoordinateSystem;
use crate::field_of_view::FieldOfView;
use crate::metric::Metric;
use crate::obstacles::Obstacles;
use crate::position::GridPosition;
use crate::regular_grid::RegularGrid;
use crate::sight::LinesOfSight;
use crate::viewpoint::Viewpoint;

/// The point or the body from which an [`Area`] starts.
///
/// A [`GridPosition`] or its coordinates convert into the centre of this cell. A list of positions
/// converts into a body.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct AreaOrigin {
    kind: OriginKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum OriginKind {
    Body(Vec<GridPosition>),
    Corner(Corner),
}

/// A corner of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
struct Corner {
    cell: GridPosition,
    /// The corner, from the centre of the cell.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "read_corner_offset"))]
    offset: ExactOffset,
}

/// Reads the offset of a [`Corner`]. Fails if it does not lead to a corner of a cell.
#[cfg(feature = "serde")]
fn read_corner_offset<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ExactOffset, D::Error> {
    use serde::de::Error;

    let offset = ExactOffset::deserialize(deserializer)?;
    if offset.is_corner() {
        Ok(offset)
    } else {
        let ExactOffset { x, y, up } = offset;
        Err(D::Error::custom(format_args!(
            "the origin of the area is not a corner of its cell: its offset is ({x}, {y}, {up})"
        )))
    }
}

impl AreaOrigin {
    /// Starts at the centre of a cell.
    #[must_use]
    pub fn cell(cell: impl Into<GridPosition>) -> Self {
        Self::body([cell.into()])
    }

    /// Starts from the cells of a body. Distances start from its closest cell.
    #[must_use]
    pub fn body(cells: impl IntoIterator<Item = GridPosition>) -> Self {
        Self {
            kind: OriginKind::Body(cells.into_iter().collect()),
        }
    }

    /// Starts at the corner of `cell` between two of its sides, at half the height of its layer.
    ///
    /// The cells around the corner are at a distance of 1. Only use the result on grids whose cells
    /// have the same shape.
    ///
    /// Returns `None` if these sides do not touch each other, if one of them is the top or the
    /// bottom, or if the cell is outside the grid.
    ///
    /// ```
    /// use ghx_grid::area::{Area, AreaOrigin};
    /// use ghx_grid::cartesian::direction::CartesianDirection;
    /// use ghx_grid::metric::{Diagonals, Metric};
    /// use ghx_grid::regular_grid::RegularGrid;
    ///
    /// let grid = RegularGrid::new_cartesian_2d(8, 8);
    /// let (right, top) = (CartesianDirection::XForward, CartesianDirection::YForward);
    /// let middle = AreaOrigin::corner(&grid, (3, 3), right, top).ok_or("no corner")?;
    /// let explosion = Area::ball(middle, 1, Metric::new(Diagonals::One));
    /// let cells = [(3, 3), (4, 3), (3, 4), (4, 4)].map(Into::into);
    /// assert!(explosion.cells(&grid).eq(cells));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn corner<C: CoordinateSystem>(
        grid: &RegularGrid<C>,
        cell: impl Into<GridPosition>,
        side_a: C::Direction,
        side_b: C::Direction,
    ) -> Option<Self> {
        let cell = cell.into();
        let system = grid.coord_system();
        let step = |side| system.exact_offset(cell, system.delta(cell, side, 1));
        let offset = system.tiling().corner_between(step(side_a), step(side_b))?;
        grid.contains(cell).then_some(Self {
            kind: OriginKind::Corner(Corner { cell, offset }),
        })
    }

    fn viewpoints<C: CoordinateSystem>(&self, grid: &RegularGrid<C>) -> Vec<Viewpoint> {
        let is_inside = |viewpoint: &Viewpoint| grid.contains(viewpoint.cell);
        match &self.kind {
            OriginKind::Body(cells) => {
                let centres = cells.iter().copied().map(Viewpoint::centre);
                centres.filter(is_inside).collect()
            }
            OriginKind::Corner(Corner { cell, offset }) => {
                let corner = Viewpoint {
                    cell: *cell,
                    offset: *offset,
                };
                Some(corner).filter(is_inside).into_iter().collect()
            }
        }
    }
}

impl From<GridPosition> for AreaOrigin {
    fn from(cell: GridPosition) -> Self {
        Self::cell(cell)
    }
}

impl From<(u32, u32)> for AreaOrigin {
    fn from(cell: (u32, u32)) -> Self {
        Self::cell(cell)
    }
}

impl From<(u32, u32, u32)> for AreaOrigin {
    fn from(cell: (u32, u32, u32)) -> Self {
        Self::cell(cell)
    }
}

impl From<Vec<GridPosition>> for AreaOrigin {
    fn from(cells: Vec<GridPosition>) -> Self {
        Self::body(cells)
    }
}

/// Which cells an [`Area`] keeps behind the obstacles of a map.
///
/// A cell that blocks can be in the area itself. It only stops the area from reaching the cells
/// behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Spread {
    /// All of them.
    #[default]
    ThroughObstacles,
    /// Those that have a [line of sight](crate::sight::has_line_of_sight) to the origin.
    ///
    /// If an axis loops, a cone or a line looks in its own direction, even if the way around the
    /// other side of the grid is shorter.
    InSight,
    /// Those in sight, and those that can be reached from them by going from neighbour to neighbour
    /// within the area.
    ///
    /// A ring also spreads through its inside. In a combination, each area spreads on its own, so
    /// it can go through cells that the combination leaves out.
    AroundCorners,
}

/// A set of cells described by its geometry.
///
/// An area is only a description: it does not contain a list of cells, and does not depend on a
/// grid. Its methods take the grid, or a map with [`Obstacles`]. They only use whole numbers, so
/// every computer finds the same cells.
///
/// ```
/// use ghx_grid::area::{Area, Spread};
/// use ghx_grid::metric::{Diagonals, Metric};
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(9, 9);
/// let caster = (4, 4);
/// let aura = Area::ball(caster, 2, Metric::new(Diagonals::Alternating));
/// assert_eq!(aura.cells(&grid).count(), 21);
///
/// let others = aura.clone().except(Area::cuboid(caster, caster));
/// assert!(!others.contains(&grid, caster.into()));
///
/// // A pillar on the right of the caster stops the aura, unless it can go around it.
/// let mut is_pillar = grid.new_grid_data(false);
/// assert!(is_pillar.set((5, 4), true));
/// let behind = (6, 4).into();
/// assert!(aura.contains(&is_pillar, behind));
/// assert!(!aura.clone().with_spread(Spread::InSight).contains(&is_pillar, behind));
/// assert!(aura.with_spread(Spread::AroundCorners).contains(&is_pillar, behind));
/// ```
///
/// Angles, and the widths of cones and lines, are measured between the centres of the cells. A
/// layer is as high as a cell is wide.
///
/// If the origin is outside the grid, the area is empty. A cone or a line is also empty if the cell
/// at which it aims is outside the grid, and it can contain wrong cells if an axis has more than
/// 2^28 cells.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(
    feature = "reflect",
    derive(Reflect),
    reflect(Component, no_field_bounds)
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Area {
    kind: AreaKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(no_field_bounds))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum AreaKind {
    Cuboid {
        min: GridPosition,
        max: GridPosition,
    },
    FromOrigin {
        origin: AreaOrigin,
        shape: Shape,
        spread: Spread,
    },
    /// The cells that are in at least one area.
    Any(Vec<Area>),
    /// The cells that are in every area of a list, and in no area of another one.
    All {
        included: Vec<Area>,
        excluded: Vec<Area>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
enum Shape {
    Ring {
        min: u32,
        max: u32,
        metric: Metric,
    },
    Cone {
        towards: GridPosition,
        length: u32,
    },
    Line {
        towards: GridPosition,
        length: u32,
        width: u32,
    },
}

impl Area {
    /// Creates an area with the cells up to `radius` away from `origin`. It contains the origin.
    #[must_use]
    pub fn ball(origin: impl Into<AreaOrigin>, radius: u32, metric: Metric) -> Self {
        Self::ring(origin, 0, radius, metric)
    }

    /// Creates an area with the cells that are at least `min` and at most `max` away from `origin`.
    #[must_use]
    pub fn ring(origin: impl Into<AreaOrigin>, min: u32, max: u32, metric: Metric) -> Self {
        Self::from_origin(origin, Shape::Ring { min, max, metric })
    }

    /// Creates a cone from `origin` in the direction of the cell `towards`. At each distance, it is
    /// as wide as this distance, up to `length` cells.
    ///
    /// The cone of a body starts at its cell that is the closest to `towards`. It does not contain
    /// this cell. If `towards` is the origin, or a cell of the body, the cone is empty.
    ///
    /// Cells that are neighbours on a diagonal are more than 1 cell apart, so a cone of length 1
    /// from the centre of a cell in the direction of a diagonal is empty.
    ///
    /// If an axis loops, the cone goes the shortest way to `towards`. If it is about as long as
    /// this axis or longer, it goes around it about once, and its last cells can depend on which
    /// cell is given for a corner.
    #[must_use]
    pub fn cone(
        origin: impl Into<AreaOrigin>,
        towards: impl Into<GridPosition>,
        length: u32,
    ) -> Self {
        let towards = towards.into();
        Self::from_origin(origin, Shape::Cone { towards, length })
    }

    /// Creates a line from `origin` in the direction of the cell `towards`, which can be longer or
    /// shorter than the distance to this cell. `length` and `width` are numbers of cells.
    ///
    /// From the centre of a cell, the line covers the same number of cells on both sides, so a
    /// width of 2 covers 3 cells. From a corner, it covers 2.
    ///
    /// Cells that are neighbours on a diagonal are more than 1 cell apart. From the centre of a
    /// cell, a line of length 1 in the direction of a diagonal does not reach the next cell on this
    /// diagonal, and is empty if its width is less than 2.
    ///
    /// The line of a body starts at its cell that is the closest to `towards`. It does not contain
    /// this cell. If `towards` is the origin, or a cell of the body, the line is empty.
    ///
    /// If an axis loops, the line goes the shortest way to `towards`. If it is about as long as
    /// this axis or longer, it goes around it about once, and its last cells can depend on which
    /// cell is given for a corner.
    #[must_use]
    pub fn line(
        origin: impl Into<AreaOrigin>,
        towards: impl Into<GridPosition>,
        length: u32,
        width: u32,
    ) -> Self {
        let towards = towards.into();
        Self::from_origin(
            origin,
            Shape::Line {
                towards,
                length,
                width,
            },
        )
    }

    /// Creates a box from the cells at two of its opposite ends. It contains both cells.
    ///
    /// It does not go around an axis that loops: the cells outside the grid are left out.
    ///
    /// It has no origin, so obstacles do not change it.
    #[must_use]
    pub fn cuboid(a: impl Into<GridPosition>, b: impl Into<GridPosition>) -> Self {
        let (a, b) = (a.into(), b.into());
        let min = GridPosition::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        let max = GridPosition::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
        Self {
            kind: AreaKind::Cuboid { min, max },
        }
    }

    fn from_origin(origin: impl Into<AreaOrigin>, shape: Shape) -> Self {
        Self {
            kind: AreaKind::FromOrigin {
                origin: origin.into(),
                shape,
                spread: Spread::default(),
            },
        }
    }

    /// Sets which cells the area keeps behind obstacles. By default, it keeps all of them.
    ///
    /// In a combination, it changes each area that is already part of it.
    #[must_use]
    pub fn with_spread(self, spread: Spread) -> Self {
        let change_all = |areas: Vec<Self>| -> Vec<Self> {
            let areas = areas.into_iter();
            areas.map(|area| area.with_spread(spread)).collect()
        };
        let kind = match self.kind {
            AreaKind::Cuboid { min, max } => AreaKind::Cuboid { min, max },
            AreaKind::FromOrigin { origin, shape, .. } => AreaKind::FromOrigin {
                origin,
                shape,
                spread,
            },
            AreaKind::Any(areas) => AreaKind::Any(change_all(areas)),
            AreaKind::All { included, excluded } => AreaKind::All {
                included: change_all(included),
                excluded: change_all(excluded),
            },
        };
        Self { kind }
    }

    /// Only keeps the cells that are also in `other`.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        let (mut included, mut excluded) = self.into_lists();
        let (others_included, others_excluded) = other.into_lists();
        included.extend(others_included);
        excluded.extend(others_excluded);
        Self {
            kind: AreaKind::All { included, excluded },
        }
    }

    /// Adds the cells of `other`.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        let mut areas = match self.kind {
            AreaKind::Any(areas) => areas,
            kind => vec![Self { kind }],
        };
        match other.kind {
            AreaKind::Any(others) => areas.extend(others),
            kind => areas.push(Self { kind }),
        }
        Self {
            kind: AreaKind::Any(areas),
        }
    }

    /// Removes the cells of `other`.
    #[must_use]
    pub fn except(self, other: Self) -> Self {
        let (included, mut excluded) = self.into_lists();
        excluded.push(other);
        Self {
            kind: AreaKind::All { included, excluded },
        }
    }

    /// Returns the lists of an [`AreaKind::All`] with the same cells. An area that is already an
    /// [`AreaKind::All`] is not nested in another one, because some saved formats limit the depth.
    fn into_lists(self) -> (Vec<Self>, Vec<Self>) {
        match self.kind {
            AreaKind::All { included, excluded } => (included, excluded),
            kind => (vec![Self { kind }], Vec::new()),
        }
    }

    /// Returns whether a cell is in the area. A cell outside the grid is not.
    ///
    /// It does not list the cells of the area, except to find a way
    /// [around corners](Spread::AroundCorners).
    #[must_use]
    pub fn contains<O: Obstacles>(&self, map: &O, cell: GridPosition) -> bool {
        self.touches(map, [cell])
    }

    /// Returns whether at least one cell of a body is in the area.
    #[must_use]
    pub fn touches<O: Obstacles>(
        &self,
        map: &O,
        body: impl IntoIterator<Item = GridPosition>,
    ) -> bool {
        let area = AreaOnMap::new(self, map.grid());
        // Only search a way around corners if no cell of the body gives the answer without it.
        let mut undecided = Vec::new();
        for cell in body {
            match area.find(map, cell, Search::InSight) {
                Some(true) => return true,
                Some(false) => (),
                None => undecided.push(cell),
            }
        }
        let mut undecided = undecided.into_iter();
        undecided.any(|cell| area.find(map, cell, Search::AroundCorners) == Some(true))
    }

    /// Returns the cells of the area, in the order of their index.
    pub fn cells<'map, O: Obstacles>(
        &self,
        map: &'map O,
    ) -> impl Iterator<Item = GridPosition> + use<'map, O> {
        self.list_cells(map).into_iter()
    }

    /// Lists the cells in the order of their index.
    fn list_cells<O: Obstacles>(&self, map: &O) -> Vec<GridPosition> {
        let grid = map.grid();
        match &self.kind {
            AreaKind::Cuboid { min, max } => {
                let end = |max: u32, size: u32| max.saturating_add(1).min(size);
                let mut cells = Vec::new();
                for z in min.z..end(max.z, grid.size_z()) {
                    for y in min.y..end(max.y, grid.size_y()) {
                        let xs = min.x..end(max.x, grid.size_x());
                        cells.extend(xs.map(|x| GridPosition::new(x, y, z)));
                    }
                }
                cells
            }
            AreaKind::FromOrigin {
                origin,
                shape,
                spread,
            } => shape_cells(map, origin, *shape, *spread),
            AreaKind::Any(areas) => {
                let mut cells: Vec<GridPosition> = Vec::new();
                for area in areas {
                    cells.extend(area.list_cells(map));
                }
                sort_cells(&mut cells);
                cells
            }
            AreaKind::All { included, excluded } => {
                let mut included = included.iter();
                let mut cells: Vec<GridPosition> = if let Some(area) = included.next() {
                    area.list_cells(map)
                } else {
                    let indexes = grid.indexes();
                    let cells = indexes.filter_map(|index| grid.pos_from_index(index));
                    cells.collect()
                };
                for area in included {
                    let other = CellSet::new(&area.list_cells(map));
                    cells.retain(|&cell| other.contains(cell));
                }
                for area in excluded {
                    let other = CellSet::new(&area.list_cells(map));
                    cells.retain(|&cell| !other.contains(cell));
                }
                cells
            }
        }
    }
}

/// Sorts cells in the order of their index, and removes those that are there twice.
fn sort_cells(cells: &mut Vec<GridPosition>) {
    cells.sort_unstable_by_key(|cell| (cell.z, cell.y, cell.x));
    cells.dedup();
}

fn is_in_box(cell: GridPosition, min: GridPosition, max: GridPosition) -> bool {
    let is_between = |value, min, max| min <= value && value <= max;
    is_between(cell.x, min.x, max.x)
        && is_between(cell.y, min.y, max.y)
        && is_between(cell.z, min.z, max.z)
}

/// How far to search for the answer to whether a cell is in an area.
#[derive(Clone, Copy)]
enum Search {
    /// Does not search around corners, which is much slower.
    InSight,
    AroundCorners,
}

/// An area on the grid of a map. It keeps what it calculates for the next cells.
enum AreaOnMap<'area, C: CoordinateSystem> {
    Cuboid {
        min: GridPosition,
        max: GridPosition,
    },
    Shape {
        grid: &'area RegularGrid<C>,
        origin: &'area AreaOrigin,
        shape: Shape,
        spread: Spread,
        geometry: OnceCell<Geometry<'area, C>>,
        /// The cells that the shape reaches around corners.
        reached: OnceCell<CellSet>,
    },
    Any(Vec<Self>),
    All {
        included: Vec<Self>,
        excluded: Vec<Self>,
    },
}

impl<'area, C: CoordinateSystem> AreaOnMap<'area, C> {
    fn new(area: &'area Area, grid: &'area RegularGrid<C>) -> Self {
        let all_on_map = |areas: &'area [Area]| -> Vec<Self> {
            areas.iter().map(|area| Self::new(area, grid)).collect()
        };
        match &area.kind {
            AreaKind::Cuboid { min, max } => Self::Cuboid {
                min: *min,
                max: *max,
            },
            AreaKind::FromOrigin {
                origin,
                shape,
                spread,
            } => Self::Shape {
                grid,
                origin,
                shape: *shape,
                spread: *spread,
                geometry: OnceCell::new(),
                reached: OnceCell::new(),
            },
            AreaKind::Any(areas) => Self::Any(all_on_map(areas)),
            AreaKind::All { included, excluded } => Self::All {
                included: all_on_map(included),
                excluded: all_on_map(excluded),
            },
        }
    }

    /// Returns whether a cell is in the area, or `None` if this search is not enough to know.
    fn find<O: Obstacles<System = C>>(
        &self,
        map: &O,
        cell: GridPosition,
        search: Search,
    ) -> Option<bool> {
        if !map.grid().contains(cell) {
            return Some(false);
        }
        let find = |area: &Self| area.find(map, cell, search);
        match self {
            Self::Cuboid { min, max } => Some(is_in_box(cell, *min, *max)),
            Self::Shape {
                grid,
                origin,
                shape,
                spread,
                geometry,
                reached,
            } => {
                let geometry = geometry.get_or_init(|| Geometry::new(grid, origin, *shape));
                if !geometry.contains(cell) {
                    return Some(false);
                }
                match (spread, search) {
                    (Spread::ThroughObstacles, _) => Some(true),
                    (Spread::InSight, _) => Some(geometry.sees(map, cell)),
                    (Spread::AroundCorners, Search::InSight) => {
                        geometry.sees(map, cell).then_some(true)
                    }
                    (Spread::AroundCorners, Search::AroundCorners) => {
                        // Another part of a combination can be the one that needs this search.
                        let is_in = geometry.sees(map, cell) || {
                            let reached = reached.get_or_init(|| geometry.around_corners(map));
                            reached.contains(cell)
                        };
                        Some(is_in)
                    }
                }
            }
            Self::Any(areas) => decide(areas.iter().map(find), true),
            Self::All { included, excluded } => {
                let is_not_in = |area: &Self| find(area).map(|is_in| !is_in);
                let is_not_excluded = excluded.iter().map(is_not_in);
                decide(included.iter().map(find).chain(is_not_excluded), false)
            }
        }
    }
}

/// Returns `deciding` if one of the answers is `deciding`, and the opposite if none of them is.
/// Returns `None` if this depends on a missing answer.
fn decide(answers: impl Iterator<Item = Option<bool>>, deciding: bool) -> Option<bool> {
    let mut is_missing = false;
    for answer in answers {
        match answer {
            Some(answer) if answer == deciding => return Some(deciding),
            Some(_) => (),
            None => is_missing = true,
        }
    }
    (!is_missing).then_some(!deciding)
}

fn shape_cells<O: Obstacles>(
    map: &O,
    origin: &AreaOrigin,
    shape: Shape,
    spread: Spread,
) -> Vec<GridPosition> {
    let geometry = Geometry::new(map.grid(), origin, shape);
    let mut cells = geometry.cells();
    match spread {
        Spread::ThroughObstacles => (),
        Spread::InSight => cells = geometry.keep_in_sight(map, cells),
        Spread::AroundCorners => {
            let reached = geometry.around_corners(map);
            cells.retain(|&cell| reached.contains(cell));
        }
    }
    cells
}

/// An area from an origin, on a grid.
struct Geometry<'grid, C: CoordinateSystem> {
    grid: &'grid RegularGrid<C>,
    reach: Reach,
}

/// The cells that a [`Geometry`] can contain.
enum Reach {
    Ring {
        viewpoints: Vec<Viewpoint>,
        min: u32,
        max: u32,
        metric: Metric,
    },
    /// A cone or a line, or `None` if its origin or the cell at which it aims is outside the grid.
    Beam(Option<Beam>),
}

/// A cone or a line from one point.
#[derive(Clone, Copy)]
struct Beam {
    start: Viewpoint,
    /// The way from the start to the cell at which it aims.
    direction: ExactOffset,
    length: u32,
    width: BeamWidth,
    limits: BeamLimits,
}

/// What [`Beam::covers`] compares for each cell. The distances are multiplied by the length of the
/// direction, which makes them whole numbers.
#[derive(Clone, Copy)]
struct BeamLimits {
    squared_direction: i128,
    /// The largest distance along the direction.
    max_forward: i128,
    /// The largest value of 4 times the squared distance to the middle of a line. For a cone,
    /// it is 0 and nothing reads it.
    max_sideways: i128,
}

impl BeamLimits {
    fn new(tiling: Tiling, direction: ExactOffset, length: u32, width: BeamWidth) -> Self {
        let squared_direction = tiling.dot(direction, direction);
        let squared_cell = tiling.squared_cell().saturating_mul(squared_direction);
        let squared_cells = |count: u32| {
            let count = i128::from(count);
            squared_cell.saturating_mul(count * count)
        };
        Self {
            squared_direction,
            max_forward: squared_cells(length).isqrt(),
            max_sideways: match width {
                BeamWidth::Growing => 0,
                BeamWidth::Cells(width) => squared_cells(width),
            },
        }
    }
}

#[derive(Clone, Copy)]
enum BeamWidth {
    /// The width of a cone, which grows with the distance.
    Growing,
    /// The width of a line, in cells.
    Cells(u32),
}

impl Beam {
    /// Creates a beam from the viewpoint that is the closest to `towards`.
    fn new<C: CoordinateSystem>(
        grid: &RegularGrid<C>,
        viewpoints: &[Viewpoint],
        towards: GridPosition,
        length: u32,
        width: BeamWidth,
    ) -> Option<Self> {
        let tiling = grid.coord_system().tiling();
        let mut beams = Vec::new();
        for &start in viewpoints {
            start.for_each_way(grid, towards, |direction| {
                beams.push(Self {
                    start,
                    direction,
                    length,
                    width,
                    limits: BeamLimits::new(tiling, direction, length, width),
                });
            });
        }
        let beams = beams.into_iter();
        beams.min_by_key(|beam| tiling.dot(beam.direction, beam.direction))
    }

    /// Returns whether the beam covers the point at the end of this way from its start.
    fn covers(&self, tiling: Tiling, way: ExactOffset) -> bool {
        let forward = tiling.dot(way, self.direction);
        if forward <= 0 || forward > self.limits.max_forward {
            return false;
        }
        let squared_forward = forward.saturating_mul(forward);
        let squared_distance = tiling.dot(way, way);
        let squared_distance = squared_distance.saturating_mul(self.limits.squared_direction);
        match self.width {
            // The angle on each side has a tangent of 1/2, and a squared cosine of 4/5.
            BeamWidth::Growing => {
                squared_distance.saturating_mul(4) <= squared_forward.saturating_mul(5)
            }
            BeamWidth::Cells(_) => {
                let squared_sideways = squared_distance.saturating_sub(squared_forward);
                squared_sideways.saturating_mul(4) <= self.limits.max_sideways
            }
        }
    }

    /// Returns a distance from the start that no cell of the beam exceeds.
    fn max_distance(&self) -> u32 {
        let sideways = match self.width {
            // The sides of a cone are longer than its middle.
            BeamWidth::Growing => self.length / 8,
            BeamWidth::Cells(width) => width / 2,
        };
        self.length.saturating_add(sideways).saturating_add(1)
    }
}

impl<'grid, C: CoordinateSystem> Geometry<'grid, C> {
    fn new(grid: &'grid RegularGrid<C>, origin: &AreaOrigin, shape: Shape) -> Self {
        let viewpoints = origin.viewpoints(grid);
        let reach = match shape {
            Shape::Ring { min, max, metric } => Reach::Ring {
                viewpoints,
                min,
                max,
                metric,
            },
            Shape::Cone { towards, length } => {
                let width = BeamWidth::Growing;
                Reach::Beam(Beam::new(grid, &viewpoints, towards, length, width))
            }
            Shape::Line {
                towards,
                length,
                width,
            } => {
                let width = BeamWidth::Cells(width);
                Reach::Beam(Beam::new(grid, &viewpoints, towards, length, width))
            }
        };
        Self { grid, reach }
    }

    fn contains(&self, cell: GridPosition) -> bool {
        self.contains_beyond(cell, self.min_distance())
    }

    fn min_distance(&self) -> u32 {
        match self.reach {
            Reach::Ring { min, .. } => min,
            Reach::Beam(_) => 0,
        }
    }

    /// Returns whether a cell would be in the area if a ring started at `min_distance`.
    fn contains_beyond(&self, cell: GridPosition, min_distance: u32) -> bool {
        match &self.reach {
            Reach::Ring {
                viewpoints,
                max,
                metric,
                ..
            } => {
                let tiling = self.grid.coord_system().tiling();
                let mut distance = None;
                for viewpoint in viewpoints {
                    viewpoint.for_each_way(self.grid, cell, |way| {
                        let other = metric.measure(tiling, way);
                        distance =
                            Some(distance.map_or(other, |distance: u32| distance.min(other)));
                    });
                }
                distance.is_some_and(|distance| min_distance <= distance && distance <= *max)
            }
            Reach::Beam(beam) => {
                let mut is_covered = false;
                if let Some(beam) = beam {
                    self.for_each_covered_way(beam, cell, |_| is_covered = true);
                }
                is_covered
            }
        }
    }

    /// Calls `visit` with each way to a cell that a cone or a line covers. If an axis loops, these
    /// are not always the shortest ones.
    #[inline]
    fn for_each_covered_way(
        &self,
        beam: &Beam,
        cell: GridPosition,
        mut visit: impl FnMut(ExactOffset),
    ) {
        let tiling = self.grid.coord_system().tiling();
        // All the way around a looping axis, the beam would come back to its start.
        if beam.start.is_centre() && beam.start.cell == cell {
            return;
        }
        beam.start.for_each_way(self.grid, cell, |way| {
            if beam.covers(tiling, way) {
                visit(way);
            }
        });
    }

    /// Calls `visit` with each way along which something on `viewpoint` can see a cell of the area.
    fn for_each_way_to_see(
        &self,
        viewpoint: Viewpoint,
        cell: GridPosition,
        visit: impl FnMut(ExactOffset),
    ) {
        match &self.reach {
            Reach::Ring { .. } => viewpoint.for_each_shortest_way(self.grid, cell, visit),
            Reach::Beam(Some(beam)) => self.for_each_covered_way(beam, cell, visit),
            Reach::Beam(None) => (),
        }
    }

    fn sees<O: Obstacles<System = C>>(&self, map: &O, cell: GridPosition) -> bool {
        let mut viewpoints = self.viewpoints().iter();
        viewpoints.any(|&viewpoint| {
            let mut lines = LinesOfSight::new(map, viewpoint);
            self.is_on_line(&mut lines, cell)
        })
    }

    /// Returns whether one of these lines of sight reaches a cell of the area.
    fn is_on_line<O: Obstacles<System = C>>(
        &self,
        lines: &mut LinesOfSight<'_, O>,
        cell: GridPosition,
    ) -> bool {
        let mut is_in_sight = false;
        self.for_each_way_to_see(lines.from(), cell, |way| {
            is_in_sight = is_in_sight || lines.sees_along(way);
        });
        is_in_sight
    }

    fn viewpoints(&self) -> &[Viewpoint] {
        match &self.reach {
            Reach::Ring { viewpoints, .. } => viewpoints,
            Reach::Beam(Some(beam)) => slice::from_ref(&beam.start),
            Reach::Beam(None) => &[],
        }
    }

    /// Returns the lines of sight from each viewpoint.
    fn lines_of_sight<'map, O: Obstacles<System = C>>(
        &self,
        map: &'map O,
    ) -> Vec<LinesOfSight<'map, O>> {
        let viewpoints = self.viewpoints().iter();
        viewpoints
            .map(|&viewpoint| LinesOfSight::new(map, viewpoint))
            .collect()
    }

    /// Returns the cells in sight among some cells of the area.
    fn keep_in_sight<O: Obstacles<System = C>>(
        &self,
        map: &O,
        cells: Vec<GridPosition>,
    ) -> Vec<GridPosition> {
        let cells = cells.into_iter().map(|cell| (cell, false));
        let mut cells: Vec<(GridPosition, bool)> = cells.collect();
        for &viewpoint in self.viewpoints() {
            let mut ways = Vec::with_capacity(cells.len());
            for (index, (cell, is_in_sight)) in cells.iter().enumerate() {
                if !is_in_sight {
                    self.for_each_way_to_see(viewpoint, *cell, |way| ways.push((index, way)));
                }
            }
            let only_ways = ways.iter().map(|&(_, way)| way);
            let mut field_of_view = FieldOfView::new(map, viewpoint, only_ways);
            for (index, way) in ways {
                if let Some((_, is_in_sight)) = cells.get_mut(index) {
                    *is_in_sight = *is_in_sight || field_of_view.sees_along(way);
                }
            }
        }
        let in_sight = cells.into_iter().filter(|(_, is_in_sight)| *is_in_sight);
        in_sight.map(|(cell, _)| cell).collect()
    }

    /// Returns whether a cell of the area is in sight. `lines` are the
    /// [`lines_of_sight`](Self::lines_of_sight) of this area.
    fn is_in_sight<O: Obstacles<System = C>>(
        &self,
        lines: &mut [LinesOfSight<'_, O>],
        cell: GridPosition,
    ) -> bool {
        let mut lines = lines.iter_mut();
        lines.any(|lines| self.is_on_line(lines, cell))
    }

    fn cells(&self) -> Vec<GridPosition> {
        self.cells_beyond(self.min_distance())
    }

    /// Lists the cells in the order of their index, as if a ring started at `min_distance`.
    fn cells_beyond(&self, min_distance: u32) -> Vec<GridPosition> {
        let (length, is_full_height) = match &self.reach {
            Reach::Ring { max, metric, .. } => (*max, metric.vertical.is_none()),
            Reach::Beam(Some(beam)) => (beam.max_distance(), false),
            Reach::Beam(None) => return Vec::new(),
        };
        let half_size = match self.grid.coord_system().tiling() {
            Tiling::Square => length,
            // The rows are closer to each other than the columns.
            Tiling::Hex => length.saturating_add(length / 4 + 1),
        };
        let mut cells = Vec::new();
        let is_in = |cell| self.contains_beyond(cell, min_distance);
        if let [viewpoint] = self.viewpoints() {
            let centre = viewpoint.cell;
            self.grid
                .add_cells_around(centre, half_size, is_full_height, &mut cells, is_in);
            return cells;
        }
        // The boxes of a body overlap. Removing the copies from time to time limits the memory, and
        // doing it after each box would take long.
        let mut unique_count = 0;
        for viewpoint in self.viewpoints() {
            let centre = viewpoint.cell;
            self.grid
                .add_cells_around(centre, half_size, is_full_height, &mut cells, |_| true);
            if cells.len() / 4 > unique_count {
                sort_cells(&mut cells);
                unique_count = cells.len();
            }
        }
        // It takes longer to measure a cell than to sort it, so this measures each cell only once.
        sort_cells(&mut cells);
        cells.retain(|&cell| is_in(cell));
        cells
    }

    /// Returns the cells in sight, and those that can be reached from them without leaving the
    /// area. It includes the inside of a ring.
    fn around_corners<O: Obstacles<System = C>>(&self, map: &O) -> CellSet {
        let cells = self.cells_beyond(0);
        let mut not_reached = CellSet::new(&cells);
        let mut reached = CellSet::empty_around(&cells);
        let mut lines = self.lines_of_sight(map);
        let mut to_leave = Vec::new();
        // Spreading is faster than looking, so this only looks at the cells that nothing reached
        // yet. The first ones are those where it can spread the furthest.
        let starts = self.viewpoints().iter().map(|viewpoint| viewpoint.cell);
        for cell in starts.chain(cells) {
            if !not_reached.contains(cell) || !self.is_in_sight(&mut lines, cell) {
                continue;
            }
            not_reached.remove(cell);
            reached.insert(cell);
            to_leave.push(cell);
            while let Some(cell) = to_leave.pop() {
                if map.blocks_cell(cell) {
                    continue;
                }
                for &direction in self.grid.coord_system().directions() {
                    let Some(next) = self.grid.step(cell, direction) else {
                        continue;
                    };
                    if not_reached.contains(next) && !map.blocks_edge(cell, direction) {
                        not_reached.remove(next);
                        reached.insert(next);
                        to_leave.push(next);
                    }
                }
            }
        }
        reached
    }
}
