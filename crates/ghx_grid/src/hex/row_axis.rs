//! The maths that both coordinate systems of hex grids share.
//!
//! They only differ in the axis of their rows. Seen from above with X to the right, Y points to the
//! top of the view in 2D, and Z points to the bottom of the view in 3D. The next row is therefore
//! higher in 2D and lower in 3D.

use std::mem;

use super::direction::HexDirection;
use super::rotation::HexRotation;
use crate::cell_geometry::ExactOffset;
use crate::position::{CellPosition, GridDelta};

/// The axis along which the rows follow each other. The layers use the other one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RowAxis {
    /// For `Hex2D`.
    Y,
    /// For `Hex3D`.
    Z,
}

/// A difference between two positions in axial coordinates.
#[derive(Clone, Copy)]
struct AxialDelta {
    q: i64,
    r: i64,
    layer: i64,
}

impl RowAxis {
    #[inline]
    pub(super) fn delta(
        self,
        from: CellPosition,
        direction: HexDirection,
        units: i32,
    ) -> GridDelta {
        let (q, r, layer) = match direction {
            HexDirection::Side0 => (1, 0, 0),
            HexDirection::Side1 => (0, 1, 0),
            HexDirection::Side2 => (-1, 1, 0),
            HexDirection::Side3 => (-1, 0, 0),
            HexDirection::Side4 => (0, -1, 0),
            HexDirection::Side5 => (1, -1, 0),
            HexDirection::Up => (0, 0, 1),
            HexDirection::Down => (0, 0, -1),
        };
        // The values above are for rows that go up. Mirrored, they are for rows that go down.
        let (q, r) = match self {
            Self::Y => (q, r),
            Self::Z => (q + r, -r),
        };
        // `i32::MIN` has no opposite.
        let units = i64::from(units.max(-i32::MAX));
        let axial = AxialDelta {
            q: q * units,
            r: r * units,
            layer: layer * units,
        };
        self.grid_delta(self.is_odd_row(from), axial)
    }

    #[inline]
    pub(super) fn distance(self, from: CellPosition, delta: GridDelta) -> u32 {
        let AxialDelta { q, r, layer } = self.axial_delta(self.is_odd_row(from), delta);
        let on_layer = q.abs().max(r.abs()).max((q + r).abs());
        u32::try_from(on_layer + layer.abs()).unwrap_or(u32::MAX)
    }

    #[inline]
    pub(super) fn exact_offset(self, from: CellPosition, delta: GridDelta) -> ExactOffset {
        let AxialDelta { q, r, layer } = self.axial_delta(self.is_odd_row(from), delta);
        ExactOffset::new(4 * q + 2 * r, 6 * r, 4 * layer)
    }

    pub(super) fn rotate(
        self,
        offset: GridDelta,
        axis: HexDirection,
        rotation: HexRotation,
    ) -> GridDelta {
        use crate::rotation::Rotation;

        // Rows that go down turn the other way in axial coordinates.
        let is_towards_next_row = match axis {
            HexDirection::Up => self == Self::Y,
            HexDirection::Down => self == Self::Z,
            _ => return offset,
        };
        let mut axial = self.axial_delta(/* is_from_odd_row */ false, offset);
        for _ in 0..rotation.index().get() {
            let AxialDelta { q, r, .. } = axial;
            (axial.q, axial.r) = if is_towards_next_row {
                (-r, q + r)
            } else {
                (q + r, -q)
            };
        }
        self.grid_delta(/* is_from_odd_row */ false, axial)
    }

    #[inline]
    pub(super) fn offset_at(self, anchor: CellPosition, offset: GridDelta) -> GridDelta {
        self.grid_delta(
            self.is_odd_row(anchor),
            self.axial_delta(/* is_from_odd_row */ false, offset),
        )
    }

    /// Swaps Y and Z in 3D, so that the rows are on Y in both systems. A second call swaps them
    /// back.
    #[inline]
    pub(super) fn swap_rows(self, mut pos: CellPosition) -> CellPosition {
        if self == Self::Z {
            mem::swap(&mut pos.y, &mut pos.z);
        }
        pos
    }

    #[inline]
    fn is_odd_row(self, pos: CellPosition) -> bool {
        self.swap_rows(pos).y % 2 == 1
    }

    #[inline]
    fn axial_delta(self, is_from_odd_row: bool, delta: GridDelta) -> AxialDelta {
        let (rows, layers) = match self {
            Self::Y => (delta.dy, delta.dz),
            Self::Z => (delta.dz, delta.dy),
        };
        let r = i64::from(rows);
        AxialDelta {
            q: i64::from(delta.dx) - column_shift(is_from_odd_row, r),
            r,
            layer: i64::from(layers),
        }
    }

    #[inline]
    fn grid_delta(self, is_from_odd_row: bool, axial: AxialDelta) -> GridDelta {
        let columns = to_i32(axial.q + column_shift(is_from_odd_row, axial.r));
        let (rows, layers) = (to_i32(axial.r), to_i32(axial.layer));
        match self {
            Self::Y => GridDelta::new(columns, rows, layers),
            Self::Z => GridDelta::new(columns, layers, rows),
        }
    }
}

/// Returns the number of columns to add to `q` after a move by `rows`. Every second row adds one,
/// because each row is shifted by half a cell in axial coordinates, and only the odd ones are
/// shifted in a grid.
#[inline]
fn column_shift(is_from_odd_row: bool, rows: i64) -> i64 {
    (i64::from(is_from_odd_row) + rows) >> 1
}

/// Converts a value that only a move or a position outside the largest grid puts outside the limits
/// of `i32`.
#[inline]
pub(super) fn to_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}
