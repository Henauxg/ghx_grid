//! What stops an actor, a view or the effect of a spell.

use crate::coordinate_system::CoordinateSystem;
use crate::edge_data::EdgeData;
use crate::grid_data::GridData;
use crate::position::GridPosition;
use crate::regular_grid::RegularGrid;

/// A grid where some cells and some edges block something.
///
/// Implement it for a type that contains the map of the game. Use one type for what blocks movement
/// and another one for what blocks sight, because a window only blocks movement.
///
/// The library implements it for:
///
/// - a [`RegularGrid`], where nothing blocks
/// - a [`GridData`] of `bool`, where `true` is a cell that blocks
/// - an [`EdgeData`] of `bool`, where `true` is an edge that blocks
///
/// ```
/// use ghx_grid::cartesian::coordinates::Cartesian2D;
/// use ghx_grid::cartesian::direction::CartesianDirection;
/// use ghx_grid::edge_data::EdgeData;
/// use ghx_grid::grid_data::GridData;
/// use ghx_grid::obstacles::Obstacles;
/// use ghx_grid::position::GridPosition;
/// use ghx_grid::regular_grid::RegularGrid;
/// use ghx_grid::sight;
///
/// #[derive(Clone, Copy, PartialEq)]
/// enum Wall {
///     None,
///     Window,
///     Bricks,
/// }
///
/// struct SightMap {
///     is_pillar: GridData<Cartesian2D, bool, RegularGrid<Cartesian2D>>,
///     walls: EdgeData<Cartesian2D, Wall>,
/// }
///
/// impl Obstacles for SightMap {
///     type System = Cartesian2D;
///
///     fn grid(&self) -> &RegularGrid<Cartesian2D> {
///         self.is_pillar.grid()
///     }
///
///     fn blocks_cell(&self, cell: GridPosition) -> bool {
///         self.is_pillar.get(cell) == Some(&true)
///     }
///
///     fn blocks_edge(&self, cell: GridPosition, direction: CartesianDirection) -> bool {
///         self.walls.get(cell, direction) == Some(&Wall::Bricks)
///     }
/// }
///
/// let grid = RegularGrid::new_cartesian_2d(4, 1);
/// let mut map = SightMap {
///     is_pillar: grid.new_grid_data(false),
///     walls: EdgeData::new(grid, Wall::None),
/// };
/// let (left, right) = (GridPosition::new_xy(0, 0), GridPosition::new_xy(3, 0));
/// assert!(map.walls.set(left, CartesianDirection::XForward, Wall::Window));
/// assert!(sight::has_line_of_sight(&map, left, right));
/// assert!(map.walls.set(left, CartesianDirection::XForward, Wall::Bricks));
/// assert!(!sight::has_line_of_sight(&map, left, right));
/// ```
pub trait Obstacles {
    /// The coordinate system of the grid.
    type System: CoordinateSystem;

    /// Returns the grid.
    #[must_use]
    fn grid(&self) -> &RegularGrid<Self::System>;

    /// Returns whether this cell blocks.
    #[must_use]
    fn blocks_cell(&self, cell: GridPosition) -> bool;

    /// Returns whether the edge that leaves `cell` in `direction` blocks.
    ///
    /// `direction` is the one in which something crosses the edge. If the answer depends on it, as
    /// for an arrow slit, two cells do not always see each other.
    #[must_use]
    fn blocks_edge(
        &self,
        cell: GridPosition,
        direction: <Self::System as CoordinateSystem>::Direction,
    ) -> bool;
}

impl<C: CoordinateSystem> Obstacles for RegularGrid<C> {
    type System = C;

    fn grid(&self) -> &RegularGrid<C> {
        self
    }

    fn blocks_cell(&self, _cell: GridPosition) -> bool {
        false
    }

    fn blocks_edge(&self, _cell: GridPosition, _direction: C::Direction) -> bool {
        false
    }
}

impl<C: CoordinateSystem> Obstacles for GridData<C, bool, RegularGrid<C>> {
    type System = C;

    fn grid(&self) -> &RegularGrid<C> {
        self.grid()
    }

    fn blocks_cell(&self, cell: GridPosition) -> bool {
        self.get(cell) == Some(&true)
    }

    fn blocks_edge(&self, _cell: GridPosition, _direction: C::Direction) -> bool {
        false
    }
}

impl<C: CoordinateSystem> Obstacles for EdgeData<C, bool> {
    type System = C;

    fn grid(&self) -> &RegularGrid<C> {
        self.grid()
    }

    fn blocks_cell(&self, _cell: GridPosition) -> bool {
        false
    }

    fn blocks_edge(&self, cell: GridPosition, direction: C::Direction) -> bool {
        self.get(cell, direction) == Some(&true)
    }
}

/// Returns whether an actor can stand on these cells: they are all in the grid, none of them
/// blocks, and no edge between two of them does.
///
/// [`RegularGrid::place`] returns the cells of a body.
///
/// ```
/// use ghx_grid::cartesian::direction::CartesianDirection;
/// use ghx_grid::cartesian::rotation::CartesianRotation;
/// use ghx_grid::cell_shape::CellShape;
/// use ghx_grid::edge_data::EdgeData;
/// use ghx_grid::obstacles;
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(4, 4);
/// let mut is_wall = EdgeData::new(grid.clone(), false);
/// assert!(is_wall.set((1, 0), CartesianDirection::XForward, true));
///
/// let ogre = CellShape::rect(2, 2);
/// let fits = |x| {
///     let cells = grid.place((x, 0).into(), &ogre, CartesianRotation::Rot0);
///     cells.is_some_and(|cells| obstacles::body_fits(&is_wall, cells))
/// };
/// assert!(fits(0));
/// // The wall would go through the ogre.
/// assert!(!fits(1));
/// assert!(fits(2));
/// ```
#[must_use]
pub fn body_fits<O: Obstacles>(map: &O, cells: impl IntoIterator<Item = GridPosition>) -> bool {
    let cells: Vec<GridPosition> = cells.into_iter().collect();
    let grid = map.grid();
    cells.iter().all(|&cell| {
        let mut directions = grid.coord_system().directions().iter();
        let has_wall_inside = directions.any(|&direction| {
            let next = grid.step(cell, direction);
            next.is_some_and(|next| cells.contains(&next)) && map.blocks_edge(cell, direction)
        });
        grid.contains(cell) && !map.blocks_cell(cell) && !has_wall_inside
    })
}
