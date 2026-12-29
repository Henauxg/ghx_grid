//! A value for each edge between two cells, such as a wall or a door.

#[cfg(feature = "serde")]
use std::{error, fmt};

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::coordinate_system::CoordinateSystem;
use crate::direction::{DirectionIndex, GridDirection};
use crate::grid::CellRef;
use crate::position::GridPosition;
use crate::regular_grid::RegularGrid;

/// A grid with a value for each edge, which is the side that two cells share.
///
/// Both cells read the same value, because it is stored once. The outer sides of the grid are not
/// edges, unless their axis loops.
///
/// ```
/// use ghx_grid::cartesian::direction::CartesianDirection;
/// use ghx_grid::edge_data::EdgeData;
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let mut is_wall = EdgeData::new(RegularGrid::new_cartesian_2d(3, 3), false);
/// assert!(is_wall.set((0, 0), CartesianDirection::XForward, true));
/// assert_eq!(is_wall.get((1, 0), CartesianDirection::XBackward), Some(&true));
/// assert_eq!(is_wall.get((0, 0), CartesianDirection::XBackward), None);
/// ```
///
/// Reading data with `serde` checks the number of values, but changing it through Bevy's reflection
/// does not.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "UncheckedEdgeData<C, T>",
        bound(
            serialize = "C: Serialize, T: Serialize",
            deserialize = "C: Deserialize<'de>, T: Deserialize<'de>"
        )
    )
)]
pub struct EdgeData<C: CoordinateSystem, T> {
    grid: RegularGrid<C>,
    /// For each cell, the edges in the directions that come before their opposite. An edge that
    /// does not exist has a value too, which nothing reads.
    data: Vec<T>,
}

/// The serialized fields of an [`EdgeData`], before the number of values is checked.
#[cfg(feature = "serde")]
#[derive(Deserialize)]
#[serde(
    rename = "EdgeData",
    bound(deserialize = "C: Deserialize<'de>, T: Deserialize<'de>")
)]
struct UncheckedEdgeData<C: CoordinateSystem, T> {
    grid: RegularGrid<C>,
    data: Vec<T>,
}

#[cfg(feature = "serde")]
impl<C: CoordinateSystem, T> TryFrom<UncheckedEdgeData<C, T>> for EdgeData<C, T> {
    type Error = EdgeCountError;

    fn try_from(unchecked: UncheckedEdgeData<C, T>) -> Result<Self, EdgeCountError> {
        let UncheckedEdgeData { grid, data } = unchecked;
        let (expected, found) = (value_count(&grid), data.len());
        if expected != found {
            return Err(EdgeCountError { expected, found });
        }
        Ok(Self { grid, data })
    }
}

/// Saved edges do not have the number of values that their grid needs.
#[cfg(feature = "serde")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EdgeCountError {
    expected: usize,
    found: usize,
}

#[cfg(feature = "serde")]
impl fmt::Display for EdgeCountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the edges of the grid need {} values, but there are {}",
            self.expected, self.found
        )
    }
}

#[cfg(feature = "serde")]
impl error::Error for EdgeCountError {}

impl<C: CoordinateSystem, T> EdgeData<C, T> {
    /// Creates data where each edge has this value.
    ///
    /// # Panics
    ///
    /// Panics if the values take more than `isize::MAX` bytes, as a `Vec` does.
    #[must_use]
    pub fn new(grid: RegularGrid<C>, value: T) -> Self
    where
        T: Clone,
    {
        let data = vec![value; value_count(&grid)];
        Self { grid, data }
    }

    /// Returns the grid.
    #[inline]
    #[must_use]
    pub fn grid(&self) -> &RegularGrid<C> {
        &self.grid
    }

    /// Returns the value of the edge that leaves `cell` in `direction`, or `None` if there is no
    /// cell on one of its sides.
    #[must_use]
    pub fn get(
        &self,
        cell: impl CellRef<C, RegularGrid<C>>,
        direction: C::Direction,
    ) -> Option<&T> {
        self.data.get(self.value_index(&cell, direction)?)
    }

    /// Returns the value of the edge that leaves `cell` in `direction`, or `None` if there is no
    /// cell on one of its sides.
    #[must_use]
    pub fn get_mut(
        &mut self,
        cell: impl CellRef<C, RegularGrid<C>>,
        direction: C::Direction,
    ) -> Option<&mut T> {
        let index = self.value_index(&cell, direction)?;
        self.data.get_mut(index)
    }

    /// Sets the value of the edge that leaves `cell` in `direction`. Returns `false` if there is no
    /// such edge.
    #[must_use = "nothing is set if there is no such edge"]
    pub fn set(
        &mut self,
        cell: impl CellRef<C, RegularGrid<C>>,
        direction: C::Direction,
        value: T,
    ) -> bool {
        let target = self.get_mut(cell, direction);
        let exists = target.is_some();
        if let Some(target) = target {
            *target = value;
        }
        exists
    }

    /// Returns each edge once: one of its cells, the direction to the other one, and the value.
    pub fn iter(&self) -> impl Iterator<Item = (GridPosition, C::Direction, &T)> {
        self.grid.indexes().flat_map(move |index| {
            let directions = self.grid.coord_system().directions().iter();
            directions
                .filter(|direction| is_stored(**direction))
                .filter_map(move |&direction| {
                    let value = self.get(index, direction)?;
                    Some((self.grid.pos_from_index(index)?, direction, value))
                })
        })
    }

    fn value_index(
        &self,
        cell: &impl CellRef<C, RegularGrid<C>>,
        direction: C::Direction,
    ) -> Option<usize> {
        let index = cell.to_index(&self.grid)?;
        let neighbour = self
            .grid
            .step(self.grid.pos_from_index(index)?, direction)?;
        let (index, direction) = if is_stored(direction) {
            (index, direction)
        } else {
            (self.grid.index_from_pos(neighbour)?, direction.opposite())
        };
        let directions = self.grid.coord_system().directions();
        let target: DirectionIndex = direction.into();
        let mut stored = directions.iter().filter(|other| is_stored(**other));
        let rank = stored.position(|&other| other.into() == target)?;
        Some(index * (directions.len() / 2) + rank)
    }
}

/// Returns whether the edge in this direction is stored with the cell that it leaves, instead of
/// with the cell that it enters.
fn is_stored<D: GridDirection>(direction: D) -> bool {
    let index: DirectionIndex = direction.into();
    index < direction.opposite().into()
}

fn value_count<C: CoordinateSystem>(grid: &RegularGrid<C>) -> usize {
    grid.cell_count()
        .saturating_mul(grid.directions_count() / 2)
}
