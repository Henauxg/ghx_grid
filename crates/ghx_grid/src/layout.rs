//! Where the cells of a grid are in the world.
//!
//! Points are arrays of `f32`, so that they work with every library of vectors.

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::cell_geometry::{ExactOffset, Tiling};
use crate::coordinate_system::CoordinateSystem;
use crate::position::{CellPosition, GridDelta};
use crate::regular_grid::RegularGrid;

/// What is at the top of a hex.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum HexTop {
    /// A corner. Each row of the grid is horizontal.
    #[default]
    Pointy,
    /// A side. The grid is turned by 90° clockwise, so each of its rows is a column of the view,
    /// and [`Side0`](crate::hex::direction::HexDirection::Side0) points down.
    Flat,
}

/// The size of the cells, to convert between the cells of a grid and points.
///
/// The corner of the grid is at the origin, and all its cells have positive coordinates. As in
/// Bevy, a 2D grid has Y up, and a 3D grid has its layers on top of each other along Y. To move or
/// turn the grid, apply a transform to the points.
///
/// ```
/// use ghx_grid::layout::GridLayout;
/// use ghx_grid::regular_grid::RegularGrid;
///
/// let grid = RegularGrid::new_cartesian_2d(4, 3);
/// let layout = GridLayout::new([2.0, 2.0, 1.0]);
/// assert_eq!(layout.cell_centre(&grid, (1, 0).into()), [3.0, 1.0, 0.5]);
/// assert_eq!(layout.cell_at(&grid, [3.9, 0.1, 0.5]), Some((1, 0).into()));
/// assert_eq!(layout.cell_at(&grid, [8.1, 0.1, 0.5]), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct GridLayout {
    /// The size of a cell on each axis of the world. For a hex, it is the size of the smallest box
    /// around it. [`regular`](Self::regular) calculates it for hexes with equal sides.
    pub cell_size: [f32; 3],
    /// What is at the top of a hex. It changes nothing on a square grid.
    pub hex_top: HexTop,
}

impl GridLayout {
    /// Creates the layout for cells of this size. Hexes have a pointy top.
    #[must_use]
    pub fn new(cell_size: [f32; 3]) -> Self {
        Self {
            cell_size,
            hex_top: HexTop::default(),
        }
    }

    /// Changes what is at the top of a hex, and keeps the size of the box around it.
    #[must_use]
    pub fn with_hex_top(self, hex_top: HexTop) -> Self {
        Self { hex_top, ..self }
    }

    /// Creates the layout for squares, or for hexes with equal sides.
    ///
    /// `width` is the distance between two opposite sides, which is also the distance between the
    /// centres of two neighbours. `height` is the distance between two layers.
    ///
    /// ```
    /// use ghx_grid::hex::coordinates::Hex3D;
    /// use ghx_grid::layout::{GridLayout, HexTop};
    ///
    /// let layout = GridLayout::regular::<Hex3D>(1.0, 0.5, HexTop::Pointy);
    /// let [width, height, depth] = layout.cell_size;
    /// assert_eq!([width, height], [1.0, 0.5]);
    /// // A hex is a bit larger between two opposite corners.
    /// assert!((depth - 1.1547).abs() < 0.001);
    /// ```
    #[must_use]
    pub fn regular<C: CoordinateSystem>(width: f32, height: f32, hex_top: HexTop) -> Self {
        let tiling = C::default().tiling();
        let depth = match tiling {
            Tiling::Square => width,
            Tiling::Hex => width * 2.0 / 3.0_f32.sqrt(),
        };
        let axes = Axes::new::<C>(hex_top);
        let local = LocalPoint {
            along_row: width,
            across_rows: depth,
            up: height,
        };
        Self {
            cell_size: axes.to_world(local),
            hex_top,
        }
    }

    /// Returns the size of the grid on each axis.
    #[must_use]
    pub fn grid_size<C: CoordinateSystem>(&self, grid: &RegularGrid<C>) -> [f32; 3] {
        let axes = Axes::new::<C>(self.hex_top);
        axes.to_world(self.local_grid_size(grid, axes))
    }

    /// Returns the centre of a cell. The cell does not have to be in the grid.
    #[must_use]
    pub fn cell_centre<C: CoordinateSystem>(
        &self,
        grid: &RegularGrid<C>,
        cell: CellPosition,
    ) -> [f32; 3] {
        let axes = Axes::new::<C>(self.hex_top);
        let size = axes.to_local(self.cell_size);
        let CellIndexes { column, row, layer } = axes.indexes(cell);
        let across_rows = match grid.coord_system().tiling() {
            Tiling::Square => row as f32 + 0.5,
            Tiling::Hex => row as f32 * HEX_ROW_SPACING + 0.5,
        };
        let centre = LocalPoint {
            along_row: (column as f32 + self.row_shift(grid, row) + 0.5) * size.along_row,
            across_rows: across_rows * size.across_rows,
            up: (layer as f32 + 0.5) * size.up,
        };
        axes.to_world(axes.flip(centre, self.local_grid_size(grid, axes)))
    }

    /// Returns the vector from the centre of `cell` to the centre of the cell that is `delta` away
    /// from it. Both cells can be outside the grid.
    ///
    /// ```
    /// use ghx_grid::cartesian::coordinates::Cartesian2D;
    /// use ghx_grid::layout::GridLayout;
    /// use ghx_grid::position::GridDelta;
    ///
    /// let layout = GridLayout::new([2.0, 2.0, 1.0]);
    /// let left = layout.offset::<Cartesian2D>((0, 0).into(), GridDelta::new(-1, 0, 0));
    /// assert_eq!(left, [-2.0, 0.0, 0.0]);
    /// ```
    #[must_use]
    pub fn offset<C: CoordinateSystem>(&self, cell: CellPosition, delta: GridDelta) -> [f32; 3] {
        let system = C::default();
        let ExactOffset { x, y, up } = system.exact_offset(cell, delta);
        let tiling = system.tiling();
        let units = tiling.units_per_cell() as f32;
        let rows = y as f32 / tiling.units_per_row() as f32;
        let row_spacing = match tiling {
            Tiling::Square => 1.0,
            Tiling::Hex => HEX_ROW_SPACING,
        };
        let axes = Axes::new::<C>(self.hex_top);
        let size = axes.to_local(self.cell_size);
        let way = LocalPoint {
            along_row: x as f32 / units * size.along_row,
            across_rows: rows * row_spacing * size.across_rows,
            up: up as f32 / units * size.up,
        };
        // The opposite of a point is its mirror in a grid without size.
        axes.to_world(axes.flip(way, LocalPoint::default()))
    }

    /// Returns the cell that contains this point, or `None` if it is outside the grid.
    ///
    /// A point exactly on a side or a corner is in one of the cells around it. If the grid ends
    /// there, the result can be `None`. A point on the surface of a block, such as one that the
    /// mouse hits, is on a side: to find the block, first move the point a little into it.
    ///
    /// If the cells have no height, the height of the point does not matter, and the cell is on the
    /// first layer.
    #[must_use]
    pub fn cell_at<C: CoordinateSystem>(
        &self,
        grid: &RegularGrid<C>,
        point: [f32; 3],
    ) -> Option<CellPosition> {
        let axes = Axes::new::<C>(self.hex_top);
        let size = axes.to_local(self.cell_size);
        let point = axes.flip(axes.to_local(point), self.local_grid_size(grid, axes));
        let along_row = point.along_row / size.along_row;
        let across_rows = point.across_rows / size.across_rows;
        let layer = if size.up == 0.0 {
            0
        } else {
            to_index(point.up / size.up)?
        };
        let (column, row) = match grid.coord_system().tiling() {
            Tiling::Square => (to_index(along_row)?, to_index(across_rows)?),
            Tiling::Hex => hex_at(along_row, across_rows)?,
        };
        let cell = axes.position(CellIndexes { column, row, layer });
        grid.contains(cell).then_some(cell)
    }

    /// Returns the corners of a cell at half its height, from its centre. They are in the order of
    /// a counter-clockwise turn, seen from above.
    ///
    /// On a hex, the corner at index `n` is between `Side n` and the next side.
    #[must_use]
    pub fn cell_corners<C: CoordinateSystem>(&self) -> Vec<[f32; 3]> {
        const SQUARE_CORNERS: [(f32, f32); 4] =
            [(0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5), (0.5, -0.5)];
        const HEX_CORNERS: [(f32, f32); 6] = [
            (0.5, 0.25),
            (0.0, 0.5),
            (-0.5, 0.25),
            (-0.5, -0.25),
            (0.0, -0.5),
            (0.5, -0.25),
        ];

        let corners: &[(f32, f32)] = match C::default().tiling() {
            Tiling::Square => &SQUARE_CORNERS,
            Tiling::Hex => &HEX_CORNERS,
        };
        let axes = Axes::new::<C>(self.hex_top);
        let size = axes.to_local(self.cell_size);
        let to_world = |&(along_row, across_rows): &(f32, f32)| {
            // In 3D, the rows follow each other towards the viewer.
            let across_rows = if axes.up == UpAxis::Y {
                -across_rows
            } else {
                across_rows
            };
            let corner = LocalPoint {
                along_row: along_row * size.along_row,
                across_rows: across_rows * size.across_rows,
                up: 0.0,
            };
            // The opposite of a point is its mirror in a grid without size.
            axes.to_world(axes.flip(corner, LocalPoint::default()))
        };
        corners.iter().map(to_world).collect()
    }

    /// Returns by how many cells a row is shifted.
    fn row_shift<C: CoordinateSystem>(&self, grid: &RegularGrid<C>, row: u32) -> f32 {
        if grid.coord_system().tiling() == Tiling::Hex && row % 2 == 1 {
            0.5
        } else {
            0.0
        }
    }

    fn local_grid_size<C: CoordinateSystem>(
        &self,
        grid: &RegularGrid<C>,
        axes: Axes,
    ) -> LocalPoint {
        let size = axes.to_local(self.cell_size);
        let CellIndexes { column, row, layer } = axes.indexes(CellPosition::new(
            grid.size_x(),
            grid.size_y(),
            grid.size_z(),
        ));
        let (columns, rows) = match grid.coord_system().tiling() {
            Tiling::Hex if row > 0 => {
                let shift = if row > 1 && column > 0 { 0.5 } else { 0.0 };
                let rows = (row - 1) as f32 * HEX_ROW_SPACING + 1.0;
                (column as f32 + shift, rows)
            }
            Tiling::Square | Tiling::Hex => (column as f32, row as f32),
        };
        LocalPoint {
            along_row: columns * size.along_row,
            across_rows: rows * size.across_rows,
            up: layer as f32 * size.up,
        }
    }
}

/// The distance between two rows of hexes, compared to the size of a hex between two corners.
const HEX_ROW_SPACING: f32 = 0.75;

/// The axis of the world that the layers follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpAxis {
    /// In 3D.
    Y,
    /// In 2D.
    Z,
}

/// A point or a size, seen from the rows of the grid.
#[derive(Clone, Copy, Debug, Default)]
struct LocalPoint {
    along_row: f32,
    across_rows: f32,
    up: f32,
}

#[derive(Clone, Copy, Debug)]
struct CellIndexes {
    column: u32,
    row: u32,
    layer: u32,
}

/// Which axes of the world the rows and the layers follow.
#[derive(Clone, Copy, Debug)]
struct Axes {
    up: UpAxis,
    is_turned: bool,
}

impl Axes {
    fn new<C: CoordinateSystem>(hex_top: HexTop) -> Self {
        let system = C::default();
        let step_on_y = system.exact_offset(CellPosition::default(), GridDelta::new(0, 1, 0));
        Self {
            up: if step_on_y.up == 0 {
                UpAxis::Z
            } else {
                UpAxis::Y
            },
            is_turned: system.tiling() == Tiling::Hex && hex_top == HexTop::Flat,
        }
    }

    fn to_world(self, point: LocalPoint) -> [f32; 3] {
        let LocalPoint {
            along_row,
            across_rows,
            up,
        } = point;
        let (x, other) = if self.is_turned {
            (across_rows, along_row)
        } else {
            (along_row, across_rows)
        };
        if self.up == UpAxis::Y {
            [x, up, other]
        } else {
            [x, other, up]
        }
    }

    fn to_local(self, [x, y, z]: [f32; 3]) -> LocalPoint {
        let (other, up) = if self.up == UpAxis::Y { (z, y) } else { (y, z) };
        let (along_row, across_rows) = if self.is_turned {
            (other, x)
        } else {
            (x, other)
        };
        LocalPoint {
            along_row,
            across_rows,
            up,
        }
    }

    /// After a turn, one of the axes goes the other way: the rows go down in 2D, and they follow
    /// each other to the left in 3D.
    fn flip(self, point: LocalPoint, grid_size: LocalPoint) -> LocalPoint {
        if !self.is_turned {
            point
        } else if self.up == UpAxis::Y {
            LocalPoint {
                across_rows: grid_size.across_rows - point.across_rows,
                ..point
            }
        } else {
            LocalPoint {
                along_row: grid_size.along_row - point.along_row,
                ..point
            }
        }
    }

    fn indexes(self, CellPosition { x, y, z }: CellPosition) -> CellIndexes {
        let (row, layer) = if self.up == UpAxis::Y { (z, y) } else { (y, z) };
        CellIndexes {
            column: x,
            row,
            layer,
        }
    }

    fn position(self, CellIndexes { column, row, layer }: CellIndexes) -> CellPosition {
        if self.up == UpAxis::Y {
            CellPosition::new(column, layer, row)
        } else {
            CellPosition::new(column, row, layer)
        }
    }
}

/// Returns the column and the row of the hex that contains a point. The unit is the size of a hex,
/// and the corner of the grid is at 0.
fn hex_at(along_row: f32, across_rows: f32) -> Option<(u32, u32)> {
    // The point is in one of the two rows whose centres are around it.
    let lower_row = ((across_rows - 0.5) / HEX_ROW_SPACING).floor();
    let candidates = [lower_row, lower_row + 1.0].map(|row| {
        let shift = if row.rem_euclid(2.0) == 1.0 { 0.5 } else { 0.0 };
        let column = (along_row - shift).floor();
        let from_centre_x = (along_row - shift - column - 0.5).abs();
        let from_centre_y = (across_rows - row * HEX_ROW_SPACING - 0.5).abs();
        // It is at most 0.5 in the hex: the first part is for the sides that are parallel to the
        // columns, and the second one for the others.
        let distance = from_centre_x.max(from_centre_x / 2.0 + from_centre_y);
        (distance, column, row)
    });
    let closest = candidates.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
    let (_, column, row) = closest?;
    Some((to_index(column)?, to_index(row)?))
}

/// Returns the index of the cell that contains this value, or `None` if it is not a valid index.
fn to_index(value: f32) -> Option<u32> {
    let index = value.floor();
    (index >= 0.0 && index < u32::MAX as f32).then_some(index as u32)
}
