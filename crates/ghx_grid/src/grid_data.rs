//! A value for each cell of a grid.

use std::error::Error;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut, Range};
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
/// The type of the grid is [`RegularGrid`] if you leave it out, so `GridData<Hex2D, bool>` has a
/// `bool` for each cell of a 2D hex grid. To use a grid type of your own, which must implement
/// [`Grid`], name it as the third parameter.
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
pub struct GridData<C, D, G = RegularGrid<C>>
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

impl<C: CoordinateSystem, D> GridData<C, D> {
    /// Returns the value of the next cell in `direction`, or `None` outside the grid.
    #[must_use]
    pub fn get_next_in_direction(&self, from: CellPosition, direction: C::Direction) -> Option<&D> {
        self.get(self.grid.step(from, direction)?)
    }
}

/// These methods set nothing outside the grid.
impl<C: CoordinateSystem, D: Clone> GridData<C, D> {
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

impl<C: CoordinateSystem, D> GridData<C, D> {
    /// Applies `action` to `from` and to every cell connected to it for which `condition` is true.
    /// It does nothing if `condition` is false for `from`, or if `from` is outside the grid.
    ///
    /// Cells are connected through the [directions](CoordinateSystem::directions) of the grid, also
    /// across the edge of an axis that loops.
    ///
    /// After `action`, `condition` must be false for the cell. Otherwise, the fill never ends. The
    /// fill calls `action` once for a cell, but it can call `condition` several times.
    pub fn flood_fill<R: CellRef<C, RegularGrid<C>>>(
        &mut self,
        from: R,
        mut condition: impl FnMut(&D) -> bool,
        mut action: impl FnMut(&mut D),
    ) {
        // The cells of a row follow each other in the buffer, so it is faster to fill a part of a
        // row at a time. Each seed is a cell of such a part.
        let mut seeds = Vec::from_iter(from.to_pos(&self.grid));
        while let Some(seed) = seeds.pop() {
            let filled = self.fill_row(seed, &mut condition, &mut action);
            if filled.is_empty() {
                continue;
            }
            let is_at_edge = filled.start == 0 || filled.end == self.grid.size_x();
            for &direction in self.grid.coord_system().directions() {
                if is_at_edge && self.grid.is_looping_x() {
                    // From the ends of the part, a step can go around the edge.
                    for x in [filled.start, filled.end - 1] {
                        seeds.extend(self.grid.step(CellPosition { x, ..seed }, direction));
                    }
                }
                let beside = self.grid.cells_beside(seed, filled.clone(), direction);
                if let Some((cell, columns)) = beside {
                    self.add_seeds(cell, columns, &mut condition, &mut seeds);
                }
            }
        }
    }

    /// Fills `seed` and the cells on each side of it in its row, up to the first ones that do not
    /// match. Returns the columns of the filled cells.
    fn fill_row(
        &mut self,
        seed: CellPosition,
        condition: &mut impl FnMut(&D) -> bool,
        action: &mut impl FnMut(&mut D),
    ) -> Range<u32> {
        let row = self.grid.columns(seed, 0..self.grid.size_x());
        let row = self.data.get_mut(row).unwrap_or_default();
        let Some((before, after)) = row.split_at_mut_checked(seed.x as usize) else {
            return 0..0;
        };
        let count_after = fill_matching(after.iter_mut(), condition, action);
        if count_after == 0 {
            return 0..0;
        }
        let count_before = fill_matching(before.iter_mut().rev(), condition, action);
        seed.x - count_before..seed.x + count_after
    }

    /// Adds a seed for each group of matching cells that follow each other, among some columns of
    /// the row of `cell`.
    fn add_seeds(
        &self,
        cell: CellPosition,
        columns: Range<u32>,
        condition: &mut impl FnMut(&D) -> bool,
        seeds: &mut Vec<CellPosition>,
    ) {
        let values = self.data.get(self.grid.columns(cell, columns.clone()));
        let mut was_matching = false;
        for (x, value) in columns.zip(values.unwrap_or_default()) {
            let is_matching = condition(value);
            if is_matching && !was_matching {
                seeds.push(CellPosition { x, ..cell });
            }
            was_matching = is_matching;
        }
    }
}

/// Applies `action` to the first cells, up to the first one for which `condition` is false. Returns
/// their number.
fn fill_matching<'a, D: 'a>(
    cells: impl Iterator<Item = &'a mut D>,
    condition: &mut impl FnMut(&D) -> bool,
    action: &mut impl FnMut(&mut D),
) -> u32 {
    let mut count = 0;
    for cell in cells {
        if !condition(cell) {
            break;
        }
        action(cell);
        count += 1;
    }
    count
}
