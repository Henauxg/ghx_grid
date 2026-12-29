//! A set of cells that are close to each other.

use std::collections::HashSet;

use crate::position::GridPosition;

/// A set that is quick to read if its cells are close to each other.
pub(crate) enum CellSet {
    Box(CellBox),
    /// Cells that are too far from each other for a box, such as those of an area that starts from
    /// actors on both sides of a large grid.
    Scattered(HashSet<GridPosition>),
}

/// A box around cells, which says whether each cell inside it is in the set.
pub(crate) struct CellBox {
    min: GridPosition,
    /// The number of cells on each axis.
    size: GridPosition,
    is_in: Vec<bool>,
}

impl CellSet {
    /// Creates a set with these cells.
    pub(crate) fn new(cells: &[GridPosition]) -> Self {
        let mut set = Self::empty_around(cells);
        for &cell in cells {
            set.insert(cell);
        }
        set
    }

    /// Creates an empty set. Only add these cells to it.
    pub(crate) fn empty_around(cells: &[GridPosition]) -> Self {
        /// The largest number of cells in a box for each cell of the set. A box takes one byte for
        /// each of them. The [`HashSet`] can take less memory, but it is much slower.
        const MAX_BOX_CELLS_PER_CELL: usize = 64;

        let max_cell_count = cells.len().saturating_mul(MAX_BOX_CELLS_PER_CELL);
        CellBox::around(cells, max_cell_count)
            .map_or_else(|| Self::Scattered(HashSet::new()), Self::Box)
    }

    #[inline]
    pub(crate) fn contains(&self, cell: GridPosition) -> bool {
        match self {
            Self::Box(cells) => {
                let index = cells.index(cell);
                index.and_then(|index| cells.is_in.get(index)) == Some(&true)
            }
            Self::Scattered(cells) => cells.contains(&cell),
        }
    }

    #[inline]
    pub(crate) fn insert(&mut self, cell: GridPosition) {
        match self {
            Self::Box(cells) => cells.set(cell, true),
            Self::Scattered(cells) => {
                cells.insert(cell);
            }
        }
    }

    #[inline]
    pub(crate) fn remove(&mut self, cell: GridPosition) {
        match self {
            Self::Box(cells) => cells.set(cell, false),
            Self::Scattered(cells) => {
                cells.remove(&cell);
            }
        }
    }
}

impl CellBox {
    /// Returns an empty box around these cells, or `None` if it would have more than
    /// `max_cell_count` cells.
    fn around(cells: &[GridPosition], max_cell_count: usize) -> Option<Self> {
        let first = cells.first().copied().unwrap_or_default();
        let (mut min, mut max) = (first, first);
        for cell in cells {
            min = GridPosition::new(min.x.min(cell.x), min.y.min(cell.y), min.z.min(cell.z));
            max = GridPosition::new(max.x.max(cell.x), max.y.max(cell.y), max.z.max(cell.z));
        }
        // The size of a grid is a `u32`, so none of its cells is at `u32::MAX`.
        let size = GridPosition::new(max.x - min.x + 1, max.y - min.y + 1, max.z - min.z + 1);
        let on_layer = (size.x as usize).checked_mul(size.y as usize)?;
        let cell_count = on_layer.checked_mul(size.z as usize)?;
        (cell_count <= max_cell_count).then(|| Self {
            min,
            size,
            is_in: vec![false; cell_count],
        })
    }

    #[inline]
    fn set(&mut self, cell: GridPosition, value: bool) {
        let index = self.index(cell);
        debug_assert!(index.is_some(), "{cell:?} is outside the box of the set");
        if let Some(is_in) = index.and_then(|index| self.is_in.get_mut(index)) {
            *is_in = value;
        }
    }

    /// Returns the index of a cell in the box, or `None` if the cell is outside the box.
    #[inline]
    fn index(&self, cell: GridPosition) -> Option<usize> {
        let x = cell.x.checked_sub(self.min.x)?;
        let y = cell.y.checked_sub(self.min.y)?;
        let z = cell.z.checked_sub(self.min.z)?;
        let is_inside = x < self.size.x && y < self.size.y && z < self.size.z;
        is_inside.then(|| {
            (z as usize * self.size.y as usize + y as usize) * self.size.x as usize + x as usize
        })
    }
}
