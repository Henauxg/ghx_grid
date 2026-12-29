//! A value for each cell of a grid.

use std::collections::VecDeque;
use std::error::Error;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};
use std::slice::{Iter, IterMut};
use std::{fmt, iter};

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::cartesian::coordinates::Cartesian2D;
use crate::cartesian::direction::CartesianDirection;
use crate::coordinate_system::CoordinateSystem;
use crate::grid::{CellIndex, CellRef, Grid};
use crate::position::CellPosition;
use crate::regular_grid::RegularGrid;

/// A grid with a value for each cell, in a linear buffer.
///
/// [`get`](Self::get) accepts any [`CellRef`], and returns `None` outside the grid. `data[index]`
/// panics there, as a `Vec` does. Use it for the indices that come from the grid, such as those of
/// [`RegularGrid::neighbours`].
///
/// There is one value for each cell. Reading data with `serde` checks this, but changing it through
/// Bevy's reflection does not.
///
/// ```
/// use ghx_grid::grid::CellIndex;
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(3, 3);
/// let mut data = grid.new_grid_data(1);
/// assert!(data.set((1, 1), 5));
/// assert_eq!(data.get((1, 1)), Some(&5));
/// assert_eq!(data.get((3, 1)), None);
///
/// let corner = CellIndex::new(0);
/// let around: i32 = grid.neighbours(corner).map(|index| data[index]).sum();
/// assert_eq!(around, 2);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(Component, Default))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "UncheckedGridData<G, D>",
        bound(deserialize = "G: Deserialize<'de>, D: Deserialize<'de>")
    )
)]
pub struct GridData<C, D, G>
where
    C: CoordinateSystem,
    G: Grid<C>,
{
    grid: G,
    data: Vec<D>,
    #[cfg_attr(feature = "reflect", reflect(ignore))]
    #[cfg_attr(feature = "serde", serde(skip))]
    _phantom: PhantomData<C>,
}

/// The serialized fields of a [`GridData`], before the number of values is checked.
#[cfg(feature = "serde")]
#[derive(Deserialize)]
// Some formats, such as RON, can write the name of a struct and check it when they read it.
#[serde(rename = "GridData")]
struct UncheckedGridData<G, D> {
    grid: G,
    data: Vec<D>,
}

#[cfg(feature = "serde")]
impl<C: CoordinateSystem, D, G: Grid<C>> TryFrom<UncheckedGridData<G, D>> for GridData<C, D, G> {
    type Error = DataLengthError;

    fn try_from(unchecked: UncheckedGridData<G, D>) -> Result<Self, DataLengthError> {
        Self::try_new(unchecked.grid, unchecked.data)
    }
}

/// The number of values is not the number of cells of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DataLengthError {
    /// The number of cells of the grid.
    pub cell_count: usize,
    /// The number of values.
    pub data_len: usize,
}

impl fmt::Display for DataLengthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the grid has {} cells, but there are {} values",
            self.cell_count, self.data_len
        )
    }
}

impl Error for DataLengthError {}

impl<C, D, G> GridData<C, D, G>
where
    C: CoordinateSystem,
    G: Grid<C>,
{
    /// Creates data from the value of each cell, in the order of their indices.
    ///
    /// To start with the same value everywhere, use [`RegularGrid::new_grid_data`]. To compute each
    /// value, use [`from_fn`](Self::from_fn), which always creates one value for each cell.
    ///
    /// # Errors
    ///
    /// Returns an error if `data` does not have one value for each cell of the grid.
    pub fn try_new(grid: G, data: Vec<D>) -> Result<Self, DataLengthError> {
        let (cell_count, data_len) = (grid.cell_count(), data.len());
        if data_len != cell_count {
            return Err(DataLengthError {
                cell_count,
                data_len,
            });
        }
        Ok(Self {
            grid,
            data,
            _phantom: PhantomData,
        })
    }

    /// Creates data with the result of `f` for the index of each cell.
    ///
    /// # Panics
    ///
    /// Panics if the values take more than `isize::MAX` bytes, as a `Vec` does.
    #[must_use]
    pub fn from_fn(grid: G, f: impl FnMut(CellIndex) -> D) -> Self {
        let data = (0..grid.cell_count()).map(CellIndex::new).map(f).collect();
        Self {
            grid,
            data,
            _phantom: PhantomData,
        }
    }

    /// Returns the grid.
    #[inline]
    #[must_use]
    pub fn grid(&self) -> &G {
        &self.grid
    }

    /// Returns the value of a cell, or `None` outside the grid.
    #[inline]
    #[must_use]
    pub fn get<R: CellRef<C, G>>(&self, cell: R) -> Option<&D> {
        self.data.get(cell.to_index(&self.grid)?.get())
    }

    /// Returns the value of a cell, or `None` outside the grid.
    #[inline]
    #[must_use]
    pub fn get_mut<R: CellRef<C, G>>(&mut self, cell: R) -> Option<&mut D> {
        self.data.get_mut(cell.to_index(&self.grid)?.get())
    }

    /// Sets the value of a cell. Returns `false` outside the grid, where there is nothing to set.
    #[inline]
    #[must_use = "nothing is set outside the grid"]
    pub fn set<R: CellRef<C, G>>(&mut self, cell: R, value: D) -> bool {
        match self.get_mut(cell) {
            Some(current) => {
                *current = value;
                true
            }
            None => false,
        }
    }

    /// Returns the values, in the order of the indices.
    #[inline]
    pub fn iter(&self) -> Iter<'_, D> {
        self.data.iter()
    }

    /// Returns the index of each cell with its value.
    #[inline]
    pub fn iter_with_index(
        &self,
    ) -> impl DoubleEndedIterator<Item = (CellIndex, &D)> + ExactSizeIterator + Clone {
        let values = self.data.iter().enumerate();
        values.map(|(index, value)| (CellIndex::new(index), value))
    }

    /// Returns the values, in the order of the indices.
    #[inline]
    pub fn iter_mut(&mut self) -> IterMut<'_, D> {
        self.data.iter_mut()
    }

    /// Returns the values, in the order of the indices.
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[D] {
        &self.data
    }

    /// Returns the values, in the order of the indices.
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [D] {
        &mut self.data
    }

    /// Returns the index of every cell.
    #[inline]
    pub fn indexes(
        &self,
    ) -> impl DoubleEndedIterator<Item = CellIndex> + ExactSizeIterator + Clone {
        (0..self.grid.cell_count()).map(CellIndex::new)
    }

    /// Creates data on the same grid, with the result of `f` for each value.
    #[must_use]
    pub fn map<T>(&self, f: impl FnMut(&D) -> T) -> GridData<C, T, G> {
        GridData {
            grid: self.grid.clone(),
            data: self.data.iter().map(f).collect(),
            _phantom: PhantomData,
        }
    }

    /// Sets the value of every cell.
    pub fn fill(&mut self, value: D)
    where
        D: Clone,
    {
        self.data.fill(value);
    }
}

impl<'a, C: CoordinateSystem, D, G: Grid<C>> IntoIterator for &'a GridData<C, D, G> {
    type Item = &'a D;
    type IntoIter = Iter<'a, D>;

    #[inline]
    fn into_iter(self) -> Iter<'a, D> {
        self.iter()
    }
}

impl<'a, C: CoordinateSystem, D, G: Grid<C>> IntoIterator for &'a mut GridData<C, D, G> {
    type Item = &'a mut D;
    type IntoIter = IterMut<'a, D>;

    #[inline]
    fn into_iter(self) -> IterMut<'a, D> {
        self.iter_mut()
    }
}

/// Panics outside the grid, as a `Vec` does.
impl<C: CoordinateSystem, D, G: Grid<C>> Index<CellIndex> for GridData<C, D, G> {
    type Output = D;

    #[inline]
    #[expect(
        clippy::indexing_slicing,
        reason = "this is the operator that panics, and `get` is the one that does not"
    )]
    fn index(&self, index: CellIndex) -> &D {
        &self.data[index.get()]
    }
}

/// Panics outside the grid, as a `Vec` does.
impl<C: CoordinateSystem, D, G: Grid<C>> IndexMut<CellIndex> for GridData<C, D, G> {
    #[inline]
    #[expect(
        clippy::indexing_slicing,
        reason = "this is the operator that panics, and `get_mut` is the one that does not"
    )]
    fn index_mut(&mut self, index: CellIndex) -> &mut D {
        &mut self.data[index.get()]
    }
}

impl<C: CoordinateSystem, D> GridData<C, D, RegularGrid<C>> {
    /// Returns the value of the next cell in `direction`, or `None` outside the grid.
    #[must_use]
    pub fn get_next_in_direction(&self, from: CellPosition, direction: C::Direction) -> Option<&D> {
        self.get(self.grid.step(from, direction)?)
    }
}

/// These methods set nothing outside the grid.
impl<C: CoordinateSystem, D: Clone> GridData<C, D, RegularGrid<C>> {
    /// Sets the value of every cell at this `x`.
    pub fn set_all_x(&mut self, x: u32, value: D) {
        let (size_y, size_z) = (self.grid.size_y(), self.grid.size_z());
        self.set_box(iter::once(x), 0..size_y, 0..size_z, value);
    }

    /// Sets the value of every cell at this `y`.
    pub fn set_all_y(&mut self, y: u32, value: D) {
        let (size_x, size_z) = (self.grid.size_x(), self.grid.size_z());
        self.set_box(0..size_x, iter::once(y), 0..size_z, value);
    }

    /// Sets the value of every cell at this `z`.
    pub fn set_all_z(&mut self, z: u32, value: D) {
        let (size_x, size_y) = (self.grid.size_x(), self.grid.size_y());
        self.set_box(0..size_x, 0..size_y, iter::once(z), value);
    }

    /// Sets the value of every cell at this `x` and this `y`.
    pub fn set_all_xy(&mut self, x: u32, y: u32, value: D) {
        self.set_box(iter::once(x), iter::once(y), 0..self.grid.size_z(), value);
    }

    /// Sets the value of every cell at this `x` and this `z`.
    pub fn set_all_xz(&mut self, x: u32, z: u32, value: D) {
        self.set_box(iter::once(x), 0..self.grid.size_y(), iter::once(z), value);
    }

    /// Sets the value of every cell at this `y` and this `z`.
    pub fn set_all_yz(&mut self, y: u32, z: u32, value: D) {
        self.set_box(0..self.grid.size_x(), iter::once(y), iter::once(z), value);
    }

    fn set_box(
        &mut self,
        x: impl Iterator<Item = u32> + Clone,
        y: impl Iterator<Item = u32> + Clone,
        z: impl Iterator<Item = u32>,
        value: D,
    ) {
        for z in z {
            for y in y.clone() {
                for x in x.clone() {
                    if let Some(cell) = self.get_mut((x, y, z)) {
                        *cell = value.clone();
                    }
                }
            }
        }
    }
}

impl<D> GridData<Cartesian2D, D, RegularGrid<Cartesian2D>> {
    /// Applies `action` to `from` and to every cell connected to it for which `condition` is true.
    /// It does nothing if `condition` is false for `from`, or if `from` is outside the grid.
    ///
    /// Cells are connected through their 4 directions, also across the edge of an axis that loops.
    ///
    /// After `action`, `condition` must be false for the cell. Otherwise, the fill never ends.
    ///
    /// The fill clears `pre_allocated_queue` and uses it instead of allocating its own.
    pub fn flood_fill(
        &mut self,
        from: impl Into<CellPosition>,
        mut condition: impl FnMut(&D) -> bool,
        mut action: impl FnMut(&mut D),
        pre_allocated_queue: Option<&mut VecDeque<CellPosition>>,
    ) {
        let mut own_queue = VecDeque::new();
        let queue = pre_allocated_queue.unwrap_or(&mut own_queue);
        queue.clear();

        let mut try_fill = |cell: &mut D| {
            let is_matching = condition(cell);
            if is_matching {
                action(cell);
            }
            is_matching
        };

        // Each cell is filled before it is queued, so that no cell is queued twice. The cells of a
        // row are not queued:
        // https://en.wikipedia.org/wiki/Flood_fill#Further_potential_optimizations
        let from: CellPosition = from.into();
        if self.get_mut(from).is_some_and(&mut try_fill) {
            queue.push_back(from);
        }
        while let Some(start) = queue.pop_front() {
            self.fill_above_and_below(start, queue, &mut try_fill);
            for direction in [CartesianDirection::XBackward, CartesianDirection::XForward] {
                let mut pos = start;
                while let Some(next) = self.grid.step(pos, direction) {
                    if !self.get_mut(next).is_some_and(&mut try_fill) {
                        break;
                    }
                    self.fill_above_and_below(next, queue, &mut try_fill);
                    pos = next;
                }
            }
        }
    }

    fn fill_above_and_below(
        &mut self,
        pos: CellPosition,
        queue: &mut VecDeque<CellPosition>,
        try_fill: &mut impl FnMut(&mut D) -> bool,
    ) {
        for direction in [CartesianDirection::YForward, CartesianDirection::YBackward] {
            let Some(next) = self.grid.step(pos, direction) else {
                continue;
            };
            if self.get_mut(next).is_some_and(&mut *try_fill) {
                queue.push_back(next);
            }
        }
    }
}
