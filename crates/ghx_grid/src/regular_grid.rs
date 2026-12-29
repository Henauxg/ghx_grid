//! Grids that are a box of cells.

use std::error::Error;
use std::ops::Range;
use std::{fmt, iter};

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::cartesian::coordinates::{Cartesian2D, Cartesian3D, CartesianCoordinates};
use crate::cartesian::direction::CartesianDirection;
use crate::cell_shape::CellShape;
use crate::coordinate_system::CoordinateSystem;
use crate::direction::GridDirection;
use crate::grid::{CellIndex, CellRef, Grid};
use crate::grid_data::GridData;
use crate::hex::coordinates::{Hex2D, Hex3D};
use crate::position::{CellPosition, GridDelta};

/// The size of a box of cells, its coordinate system, and which of its axes loop.
///
/// The first and the last cell of an axis that loops are neighbours. If such an axis has one cell,
/// this cell is its own neighbour. If it has two, each one is the neighbour of the other in both
/// directions.
///
/// The number of cells must fit in a `usize`, and the number of cells on each axis in an `i32`, as
/// the differences between positions do. Nothing checks this, so limit the sizes that a program
/// reads from a file.
///
/// On a hex grid, the rows can only loop if their number is even. Reading a grid with `serde`
/// checks this, but changing it through Bevy's reflection does not.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(Component, Default))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "UncheckedRegularGrid<C>",
        bound(deserialize = "C: Deserialize<'de>")
    )
)]
pub struct RegularGrid<C: CoordinateSystem> {
    size_x: u32,
    size_y: u32,
    size_z: u32,
    looping_x: bool,
    looping_y: bool,
    looping_z: bool,
    coord_system: C,
}

/// The serialized fields of a [`RegularGrid`], before the axes that loop are checked.
#[cfg(feature = "serde")]
#[derive(Deserialize)]
// Some formats, such as RON, can write the name of a struct and check it when they read it.
#[serde(rename = "RegularGrid")]
struct UncheckedRegularGrid<C> {
    size_x: u32,
    size_y: u32,
    size_z: u32,
    looping_x: bool,
    looping_y: bool,
    looping_z: bool,
    coord_system: C,
}

#[cfg(feature = "serde")]
impl<C: CoordinateSystem> TryFrom<UncheckedRegularGrid<C>> for RegularGrid<C> {
    type Error = OddRowCountError;

    fn try_from(unchecked: UncheckedRegularGrid<C>) -> Result<Self, OddRowCountError> {
        let grid = Self {
            size_x: unchecked.size_x,
            size_y: unchecked.size_y,
            size_z: unchecked.size_z,
            looping_x: unchecked.looping_x,
            looping_y: unchecked.looping_y,
            looping_z: unchecked.looping_z,
            coord_system: unchecked.coord_system,
        };
        grid.coord_system.check_looping(&grid)?;
        Ok(grid)
    }
}

impl RegularGrid<Cartesian2D> {
    /// Creates a 2D square grid. No axis loops.
    #[must_use]
    pub fn new_cartesian_2d(size_x: u32, size_y: u32) -> Self {
        Self::new(size_x, size_y, 1, Cartesian2D)
    }
}

impl RegularGrid<Cartesian3D> {
    /// Creates a 3D square grid. No axis loops.
    #[must_use]
    pub fn new_cartesian_3d(size_x: u32, size_y: u32, size_z: u32) -> Self {
        Self::new(size_x, size_y, size_z, Cartesian3D)
    }

    /// Makes the Z axis loop.
    #[must_use]
    pub fn looping_z(mut self) -> Self {
        self.looping_z = true;
        self
    }
}

impl RegularGrid<Hex2D> {
    /// Creates a 2D hex grid. No axis loops.
    #[must_use]
    pub fn new_hex_2d(columns: u32, rows: u32) -> Self {
        Self::new(columns, rows, 1, Hex2D)
    }

    /// Makes the Y axis loop, so that the first and the last row are next to each other.
    ///
    /// # Errors
    ///
    /// Returns an error if the number of rows is odd. The first and the last row would then have
    /// the same shift, and would not fit together.
    pub fn looping_y(mut self) -> Result<Self, OddRowCountError> {
        self.looping_y = true;
        self.coord_system.check_looping(&self)?;
        Ok(self)
    }
}

impl RegularGrid<Hex3D> {
    /// Creates a 3D hex grid. No axis loops.
    #[must_use]
    pub fn new_hex_3d(columns: u32, layers: u32, rows: u32) -> Self {
        Self::new(columns, layers, rows, Hex3D)
    }

    /// Makes the Y axis loop, so that the first and the last layer are next to each other.
    #[must_use]
    pub fn looping_y(mut self) -> Self {
        self.looping_y = true;
        self
    }

    /// Makes the Z axis loop, so that the first and the last row are next to each other.
    ///
    /// # Errors
    ///
    /// Returns an error if the number of rows is odd. The first and the last row would then have
    /// the same shift, and would not fit together.
    pub fn looping_z(mut self) -> Result<Self, OddRowCountError> {
        self.looping_z = true;
        self.coord_system.check_looping(&self)?;
        Ok(self)
    }
}

/// The rows of a hex grid cannot loop, because their number is odd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OddRowCountError {
    /// The number of rows.
    pub row_count: u32,
}

impl fmt::Display for OddRowCountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the rows of a hex grid can only loop if their number is even, but there are {}",
            self.row_count
        )
    }
}

impl Error for OddRowCountError {}

impl<C: CartesianCoordinates> RegularGrid<C> {
    /// Makes the Y axis loop.
    #[must_use]
    pub fn looping_y(mut self) -> Self {
        self.looping_y = true;
        self
    }

    /// Returns the approximate direction in which `to` is, seen from `from`.
    ///
    /// If several coordinates differ, X comes before Y, and Y before Z. It does not take the axes
    /// that loop into account. Returns `None` for the same cell, or if one is outside the grid.
    #[must_use]
    pub fn direction(&self, from: CellIndex, to: CellIndex) -> Option<CartesianDirection> {
        let from = self.pos_from_index(from)?;
        let to = self.pos_from_index(to)?;
        if from.x < to.x {
            Some(CartesianDirection::XForward)
        } else if from.x > to.x {
            Some(CartesianDirection::XBackward)
        } else if from.y < to.y {
            Some(CartesianDirection::YForward)
        } else if from.y > to.y {
            Some(CartesianDirection::YBackward)
        } else if from.z < to.z {
            Some(CartesianDirection::ZForward)
        } else if from.z > to.z {
            Some(CartesianDirection::ZBackward)
        } else {
            None
        }
    }
}

impl<C: CoordinateSystem> RegularGrid<C> {
    /// Creates a grid with any coordinate system. No axis loops.
    ///
    /// In a 2D coordinate system, `size_z` should be 1, because no direction leads to another
    /// layer.
    #[must_use]
    pub fn new(size_x: u32, size_y: u32, size_z: u32, coord_system: C) -> Self {
        Self {
            size_x,
            size_y,
            size_z,
            looping_x: false,
            looping_y: false,
            looping_z: false,
            coord_system,
        }
    }

    /// Makes the X axis loop.
    #[must_use]
    pub fn looping_x(mut self) -> Self {
        self.looping_x = true;
        self
    }

    /// Returns the coordinate system of this grid.
    #[inline]
    #[must_use]
    pub fn coord_system(&self) -> &C {
        &self.coord_system
    }

    /// Returns the largest number of neighbours of a cell.
    #[inline]
    #[must_use]
    pub fn directions_count(&self) -> usize {
        self.coord_system.directions_count()
    }

    /// Returns the number of cells on the X axis.
    #[inline]
    #[must_use]
    pub fn size_x(&self) -> u32 {
        self.size_x
    }

    /// Returns the number of cells on the Y axis.
    #[inline]
    #[must_use]
    pub fn size_y(&self) -> u32 {
        self.size_y
    }

    /// Returns the number of cells on the Z axis.
    #[inline]
    #[must_use]
    pub fn size_z(&self) -> u32 {
        self.size_z
    }

    /// Returns whether the X axis loops.
    #[inline]
    #[must_use]
    pub fn is_looping_x(&self) -> bool {
        self.looping_x
    }

    /// Returns whether the Y axis loops.
    #[inline]
    #[must_use]
    pub fn is_looping_y(&self) -> bool {
        self.looping_y
    }

    /// Returns whether the Z axis loops.
    #[inline]
    #[must_use]
    pub fn is_looping_z(&self) -> bool {
        self.looping_z
    }

    /// Returns the number of cells.
    #[inline]
    #[must_use]
    pub fn cell_count(&self) -> usize {
        (self.size_x as usize)
            .saturating_mul(self.size_y as usize)
            .saturating_mul(self.size_z as usize)
    }

    /// Returns the index of every cell.
    #[inline]
    pub fn indexes(
        &self,
    ) -> impl DoubleEndedIterator<Item = CellIndex> + ExactSizeIterator + Clone {
        (0..self.cell_count()).map(CellIndex::new)
    }

    /// Returns the position of every cell, in the order of the indices.
    pub fn positions(&self) -> impl DoubleEndedIterator<Item = CellPosition> + Clone + '_ {
        self.indexes()
            .filter_map(|index| self.pos_from_index(index))
    }

    /// Returns whether this position is in the grid.
    #[inline]
    #[must_use]
    pub fn contains(&self, pos: CellPosition) -> bool {
        pos.x < self.size_x && pos.y < self.size_y && pos.z < self.size_z
    }

    /// Returns the index of the cell at this position, or `None` outside the grid.
    #[inline]
    #[must_use]
    pub fn index_from_pos(&self, pos: CellPosition) -> Option<CellIndex> {
        self.contains(pos)
            .then(|| self.index_from_pos_unchecked(pos))
    }

    /// Returns the index of the cell at these coordinates, or `None` outside the grid.
    #[inline]
    #[must_use]
    pub fn index_from_coords(&self, x: u32, y: u32, z: u32) -> Option<CellIndex> {
        self.index_from_pos(CellPosition::new(x, y, z))
    }

    /// Returns the index of the cell at this position, without checking that it is in the grid.
    ///
    /// For a position outside the grid, the result is the index of another cell, or an index that
    /// no cell has.
    #[inline]
    #[must_use]
    pub fn index_from_pos_unchecked(&self, pos: CellPosition) -> CellIndex {
        // Only a position outside the grid can overflow.
        CellIndex::new(
            (pos.z as usize)
                .wrapping_mul(self.size_y as usize)
                .wrapping_add(pos.y as usize)
                .wrapping_mul(self.size_x as usize)
                .wrapping_add(pos.x as usize),
        )
    }

    /// Returns the position of the cell at this index, or `None` outside the grid.
    #[inline]
    #[must_use]
    pub fn pos_from_index(&self, index: CellIndex) -> Option<CellPosition> {
        let index = index.get();
        if index >= self.cell_count() {
            return None;
        }
        // A grid that has a cell has no size of 0.
        let (size_x, size_y) = (self.size_x as usize, self.size_y as usize);
        let row = index / size_x;
        // Each remainder is less than a size, which is a `u32`.
        Some(CellPosition {
            x: (index % size_x) as u32,
            y: (row % size_y) as u32,
            z: (row / size_y) as u32,
        })
    }

    /// Returns the position reached by moving one cell in `direction`, or `None` if `from` or the
    /// result is outside the grid.
    #[inline]
    #[must_use]
    pub fn step(&self, from: CellPosition, direction: C::Direction) -> Option<CellPosition> {
        self.step_by(from, direction, 1)
    }

    /// Returns the position reached by moving `units` cells in `direction`, or `None` if `from` or
    /// the result is outside the grid. A negative number of units moves the other way.
    #[inline]
    #[must_use]
    pub fn step_by(
        &self,
        from: CellPosition,
        direction: C::Direction,
        units: i32,
    ) -> Option<CellPosition> {
        self.offset(from, self.coord_system.delta(from, direction, units))
    }

    /// Returns the position reached by moving by `delta`, or `None` if `from` or the result is
    /// outside the grid.
    ///
    /// On a hex grid, a `delta` that changes the row by an odd number leads in different directions
    /// from odd and even rows. To apply an offset that starts from an even row, first convert it
    /// with [`CoordinateSystem::offset_at`].
    #[inline]
    #[must_use]
    pub fn offset(&self, from: CellPosition, delta: GridDelta) -> Option<CellPosition> {
        Some(CellPosition {
            x: move_on_axis(from.x, delta.dx, self.size_x, self.looping_x)?,
            y: move_on_axis(from.y, delta.dy, self.size_y, self.looping_y)?,
            z: move_on_axis(from.z, delta.dz, self.size_z, self.looping_z)?,
        })
    }

    /// Returns the neighbours of a cell, without the directions that leave the grid. A cell outside
    /// the grid has none.
    pub fn neighbours(&self, index: CellIndex) -> impl Iterator<Item = CellIndex> + '_ {
        self.pos_from_index(index).into_iter().flat_map(move |pos| {
            let directions = self.coord_system.directions().iter();
            directions.filter_map(move |&direction| {
                let neighbour = self.step(pos, direction)?;
                Some(self.index_from_pos_unchecked(neighbour))
            })
        })
    }

    /// Writes the neighbour of a cell in each direction into `neighbours`, at the
    /// [index](GridDirection::index) of the direction, or `None` if there is no cell.
    ///
    /// `neighbours` should have [`directions_count`](Self::directions_count) elements. The
    /// directions that do not fit are left out.
    pub fn neighbours_by_direction(&self, index: CellIndex, neighbours: &mut [Option<CellIndex>]) {
        let pos = self.pos_from_index(index);
        for &direction in self.coord_system.directions() {
            if let Some(neighbour) = neighbours.get_mut(direction.index().get()) {
                *neighbour = pos
                    .and_then(|pos| self.step(pos, direction))
                    .map(|next| self.index_from_pos_unchecked(next));
            }
        }
    }

    /// Returns the cells after `from` in a straight line, up to the edge of the grid.
    ///
    /// On an axis that loops, the line stops before it comes back to `from`. A line that starts
    /// outside the grid has no cells.
    pub fn walk(
        &self,
        from: CellPosition,
        direction: C::Direction,
    ) -> impl Iterator<Item = CellPosition> + '_ {
        iter::successors(self.step(from, direction), move |&pos| {
            self.step(pos, direction)
        })
        .take_while(move |&pos| pos != from)
    }

    /// Returns the cells that `shape` covers when its anchor is on `anchor`, or `None` if one of
    /// them or the anchor is outside the grid.
    ///
    /// If the shape is larger than an axis that loops, it covers some cells more than once.
    #[must_use]
    pub fn place<'a>(
        &'a self,
        anchor: CellPosition,
        shape: &'a CellShape<C>,
        rotation: C::Rotation,
    ) -> Option<impl Iterator<Item = CellPosition> + Clone + 'a> {
        let cells = self.shape_cells(anchor, shape, rotation);
        let fits = self.contains(anchor) && cells.clone().all(|cell| cell.is_some());
        fits.then(|| cells.flatten())
    }

    /// Returns the cells that `shape` covers when its anchor is on `anchor`, without those that are
    /// outside the grid. If the anchor is outside the grid, there are none.
    ///
    /// If the shape is larger than an axis that loops, it covers some cells more than once.
    pub fn place_clipped<'a>(
        &'a self,
        anchor: CellPosition,
        shape: &'a CellShape<C>,
        rotation: C::Rotation,
    ) -> impl Iterator<Item = CellPosition> + Clone + 'a {
        self.shape_cells(anchor, shape, rotation).flatten()
    }

    #[inline]
    fn shape_cells<'a>(
        &'a self,
        anchor: CellPosition,
        shape: &'a CellShape<C>,
        rotation: C::Rotation,
    ) -> impl Iterator<Item = Option<CellPosition>> + Clone + 'a {
        let offsets = shape.offsets(rotation).iter();
        offsets.map(move |&offset| self.offset(anchor, self.coord_system.offset_at(anchor, offset)))
    }

    /// Returns the number of steps between two cells, without obstacles. The shortest way can go
    /// around an axis that loops.
    ///
    /// Both cells must be in the grid. Otherwise, the result means nothing.
    #[must_use]
    pub fn distance(&self, from: CellPosition, to: CellPosition) -> u32 {
        let distances = self
            .deltas(from, to)
            .map(|delta| self.coord_system.distance(from, delta));
        distances.min().unwrap_or(u32::MAX)
    }

    /// Returns the changes in position that lead from one cell to another. There are several if an
    /// axis loops.
    pub(crate) fn deltas(
        &self,
        from: CellPosition,
        to: CellPosition,
    ) -> impl Iterator<Item = GridDelta> {
        let ways_x = ways_on_axis(from.x, to.x, self.size_x, self.looping_x);
        let ways_y = ways_on_axis(from.y, to.y, self.size_y, self.looping_y);
        let ways_z = ways_on_axis(from.z, to.z, self.size_z, self.looping_z);
        ways_x.flat_map(move |dx| {
            let ways_z = ways_z.clone();
            ways_y.clone().flat_map(move |dy| {
                let deltas = ways_z.clone();
                deltas.map(move |dz| GridDelta::new(dx, dy, dz))
            })
        })
    }

    /// Returns the change in position from one cell to another if no axis loops, or `None` if one
    /// does.
    #[inline]
    pub(crate) fn only_delta(&self, from: CellPosition, to: CellPosition) -> Option<GridDelta> {
        let is_looping = self.looping_x || self.looping_y || self.looping_z;
        let way = |from, to| to_way(i64::from(to) - i64::from(from));
        (!is_looping).then(|| GridDelta {
            dx: way(from.x, to.x),
            dy: way(from.y, to.y),
            dz: way(from.z, to.z),
        })
    }

    /// Returns where some columns of the row of `cell` are in the buffer.
    #[inline]
    pub(crate) fn columns(&self, cell: CellPosition, columns: Range<u32>) -> Range<usize> {
        let first = self
            .index_from_pos_unchecked(CellPosition { x: 0, ..cell })
            .get();
        first + columns.start as usize..first + columns.end as usize
    }

    /// Returns the neighbours in `direction` of some columns of the row of `cell`: a cell of
    /// their row, and their columns. It leaves out those that are around the edge of a row that
    /// loops.
    ///
    /// Returns `None` if they are outside the grid, or if `direction` follows the row.
    #[inline]
    pub(crate) fn cells_beside(
        &self,
        cell: CellPosition,
        columns: Range<u32>,
        direction: C::Direction,
    ) -> Option<(CellPosition, Range<u32>)> {
        let GridDelta { dx, dy, dz } = self.coord_system.delta(cell, direction, 1);
        if dy == 0 && dz == 0 {
            return None;
        }
        let y = move_on_axis(cell.y, dy, self.size_y, self.looping_y)?;
        let z = move_on_axis(cell.z, dz, self.size_z, self.looping_z)?;
        let start = columns.start.saturating_add_signed(dx);
        let end = columns.end.saturating_add_signed(dx).min(self.size_x);
        Some((CellPosition { x: cell.x, y, z }, start..end))
    }

    /// Adds the cells of a box around `centre` that `is_kept` accepts to `cells`, in the order of
    /// their index. The box goes up to `half_size` cells away on each axis. If `is_full_height` is
    /// true, it takes every layer.
    pub(crate) fn add_cells_around(
        &self,
        centre: CellPosition,
        half_size: u32,
        is_full_height: bool,
        cells: &mut Vec<CellPosition>,
        is_kept: impl Fn(CellPosition) -> bool,
    ) {
        let is_vertical = |delta| self.coord_system.exact_offset(centre, delta).up != 0;
        let half_size_on = |delta| {
            if is_full_height && is_vertical(delta) {
                u32::MAX
            } else {
                half_size
            }
        };
        let half_x = half_size_on(GridDelta::new(1, 0, 0));
        let half_y = half_size_on(GridDelta::new(0, 1, 0));
        let half_z = half_size_on(GridDelta::new(0, 0, 1));
        let cells_x = cells_on_axis(centre.x, half_x, self.size_x, self.looping_x);
        let cells_y = cells_on_axis(centre.y, half_y, self.size_y, self.looping_y);
        let cells_z = cells_on_axis(centre.z, half_z, self.size_z, self.looping_z);
        for &z in &cells_z {
            for &y in &cells_y {
                let row = cells_x.iter().map(|&x| CellPosition::new(x, y, z));
                cells.extend(row.filter(|&cell| is_kept(cell)));
            }
        }
    }

    /// Creates data where each cell has the default value.
    ///
    /// # Panics
    ///
    /// Panics if the values take more than `isize::MAX` bytes, as a `Vec` does.
    #[must_use]
    pub fn default_grid_data<D: Default + Clone>(&self) -> GridData<C, D, Self> {
        self.new_grid_data(D::default())
    }

    /// Creates data where each cell has this value.
    ///
    /// # Panics
    ///
    /// Panics if the values take more than `isize::MAX` bytes, as a `Vec` does.
    #[must_use]
    pub fn new_grid_data<D: Clone>(&self, value: D) -> GridData<C, D, Self> {
        GridData::from_fn(self.clone(), |_| value.clone())
    }
}

/// Returns the coordinate reached on one axis, or `None` if `from` or the result is outside the
/// grid.
#[inline]
fn move_on_axis(from: u32, delta: i32, size: u32, is_looping: bool) -> Option<u32> {
    if from >= size {
        return None;
    }
    let size = i64::from(size);
    let mut to = i64::from(from) + i64::from(delta);
    if !(0..size).contains(&to) {
        if !is_looping {
            return None;
        }
        to = to.rem_euclid(size);
    }
    u32::try_from(to).ok()
}

/// Returns the differences that lead from one coordinate to another. If the axis loops, there is
/// one each way, and a coordinate also leads to itself all the way around.
fn ways_on_axis(
    from: u32,
    to: u32,
    size: u32,
    is_looping: bool,
) -> impl Iterator<Item = i32> + Clone {
    let size = i64::from(size);
    let delta = i64::from(to) - i64::from(from);
    let forward = if is_looping {
        delta.checked_rem_euclid(size)
    } else {
        None
    };
    let (first, backward, around) = match forward {
        Some(0) => (0, Some(-size), Some(size)),
        Some(forward) => (forward, Some(forward - size), None),
        None => (delta, None, None),
    };
    let ways = iter::once(first).chain(backward).chain(around);
    ways.map(to_way)
}

/// Converts the difference between two coordinates, and stops at the limits of an `i32`.
#[inline]
fn to_way(difference: i64) -> i32 {
    // Only a grid with too many cells on an axis can have a larger difference.
    difference.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Returns the coordinates up to `half_size` cells away from `centre`, each one once, in order.
fn cells_on_axis(centre: u32, half_size: u32, size: u32, is_looping: bool) -> Vec<u32> {
    let (centre, half_size, size) = (i64::from(centre), i64::from(half_size), i64::from(size));
    let range = if is_looping && 2 * half_size < size {
        centre - half_size..centre + half_size + 1
    } else if is_looping {
        0..size
    } else {
        (centre - half_size).max(0)..(centre + half_size + 1).min(size)
    };
    let cells = range.filter_map(|cell| u32::try_from(cell.checked_rem_euclid(size)?).ok());
    let mut cells: Vec<u32> = cells.collect();
    // The range can go around the axis.
    cells.sort_unstable();
    cells
}

impl<C: CoordinateSystem> Grid<C> for RegularGrid<C> {
    type Position = CellPosition;

    #[inline]
    fn coord_system(&self) -> &C {
        self.coord_system()
    }

    #[inline]
    fn directions_count(&self) -> usize {
        self.directions_count()
    }

    #[inline]
    fn cell_count(&self) -> usize {
        self.cell_count()
    }

    fn neighbours_by_direction(&self, index: CellIndex, neighbours: &mut [Option<CellIndex>]) {
        self.neighbours_by_direction(index, neighbours);
    }

    #[inline]
    fn index_from_pos(&self, pos: CellPosition) -> Option<CellIndex> {
        self.index_from_pos(pos)
    }

    #[inline]
    fn pos_from_index(&self, index: CellIndex) -> Option<CellPosition> {
        self.pos_from_index(index)
    }
}

impl<C: CoordinateSystem> fmt::Display for RegularGrid<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "( size: {} {} {}, looping: {} {} {} )",
            self.size_x, self.size_y, self.size_z, self.looping_x, self.looping_y, self.looping_z
        )
    }
}

impl<C: CoordinateSystem> CellRef<C, RegularGrid<C>> for CellPosition {
    #[inline]
    fn to_index(&self, grid: &RegularGrid<C>) -> Option<CellIndex> {
        grid.index_from_pos(*self)
    }

    #[inline]
    fn to_pos(&self, grid: &RegularGrid<C>) -> Option<CellPosition> {
        Some(*self).filter(|&pos| grid.contains(pos))
    }
}

impl<C: CoordinateSystem> CellRef<C, RegularGrid<C>> for (u32, u32) {
    #[inline]
    fn to_index(&self, grid: &RegularGrid<C>) -> Option<CellIndex> {
        grid.index_from_pos((*self).into())
    }

    #[inline]
    fn to_pos(&self, grid: &RegularGrid<C>) -> Option<CellPosition> {
        CellPosition::from(*self).to_pos(grid)
    }
}

impl<C: CoordinateSystem> CellRef<C, RegularGrid<C>> for (u32, u32, u32) {
    #[inline]
    fn to_index(&self, grid: &RegularGrid<C>) -> Option<CellIndex> {
        grid.index_from_pos((*self).into())
    }

    #[inline]
    fn to_pos(&self, grid: &RegularGrid<C>) -> Option<CellPosition> {
        CellPosition::from(*self).to_pos(grid)
    }
}
