//! Finds the path of a pawn over 3D tiles, and prints it to the terminal.
//!
//! The pawn stands in the empty cell above a solid block. It can climb one block, and jump down up
//! to two blocks.

use std::error::Error;

use ghx_grid::cartesian::coordinates::Cartesian3D;
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::grid::CellIndex;
use ghx_grid::grid_data::GridData;
use ghx_grid::pathfinding::{self, Movement};
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;

/// The number of solid blocks in each column, seen from above. The first line is row 0 of Z.
const HEIGHTS: [&str; 5] = [
    "111144111", //
    "111144111",
    "111144211",
    "112344111",
    "111144111",
];
const LAYERS: u32 = 8;
const MAX_FALL: usize = 2;

type Grid = RegularGrid<Cartesian3D>;

struct Pawn {
    is_solid: GridData<Cartesian3D, bool, Grid>,
}

impl Pawn {
    fn is_empty(&self, pos: CellPosition) -> bool {
        self.is_solid.get(pos) == Some(&false)
    }

    /// Returns the cell where the pawn stands after one step, or `None` if it cannot make this
    /// step.
    fn step(&self, from: CellPosition, direction: CartesianDirection) -> Option<CellPosition> {
        let grid = self.is_solid.grid();
        let side = grid.step(from, direction)?;
        if !self.is_empty(side) {
            let above = grid.step(from, CartesianDirection::YForward)?;
            let top = grid.step(side, CartesianDirection::YForward)?;
            return (self.is_empty(above) && self.is_empty(top)).then_some(top);
        }
        // The empty cells below `side`, down to the ground.
        let below = grid.walk(side, CartesianDirection::YBackward);
        let fall: Vec<_> = below.take_while(|&cell| self.is_empty(cell)).collect();
        let landing = fall.last().copied().unwrap_or(side);
        // Without a block under it, the pawn would leave the map.
        let has_ground = grid.step(landing, CartesianDirection::YBackward).is_some();
        (has_ground && fall.len() <= MAX_FALL).then_some(landing)
    }
}

impl Movement for Pawn {
    type State = CellIndex;

    fn cell(&self, state: CellIndex) -> CellIndex {
        state
    }

    fn moves(&self, from: CellIndex) -> impl Iterator<Item = (CellIndex, u32)> {
        let grid = self.is_solid.grid();
        let directions = [
            CartesianDirection::XForward,
            CartesianDirection::XBackward,
            CartesianDirection::ZForward,
            CartesianDirection::ZBackward,
        ];
        directions.into_iter().filter_map(move |direction| {
            let cell = self.step(grid.pos_from_index(from)?, direction)?;
            Some((grid.index_from_pos(cell)?, 1))
        })
    }

    fn min_cost_heuristic(&self, from: CellIndex, to: CellIndex) -> u32 {
        let grid = self.is_solid.grid();
        match (grid.pos_from_index(from), grid.pos_from_index(to)) {
            // A climb or a fall is part of a step, so it adds no cost.
            (Some(from), Some(to)) => from.x.abs_diff(to.x) + from.z.abs_diff(to.z),
            _ => 0,
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let rows: Vec<Vec<u32>> = HEIGHTS
        .iter()
        .map(|row| {
            row.chars()
                .filter_map(|height| height.to_digit(10))
                .collect()
        })
        .collect();
    let height = |x: u32, z: u32| Some(*rows.get(z as usize)?.get(x as usize)?);

    let columns = rows.first().map_or(0, Vec::len) as u32;
    let grid = RegularGrid::new_cartesian_3d(columns, LAYERS, rows.len() as u32);
    let is_solid = GridData::from_fn(grid.clone(), |index| {
        grid.pos_from_index(index)
            .and_then(|pos| Some(pos.y < height(pos.x, pos.z)?))
            .unwrap_or_default()
    });
    let pawn = Pawn { is_solid };

    let from = grid
        .index_from_coords(0, 1, 2)
        .ok_or("the start is outside")?;
    let to = grid
        .index_from_coords(8, 1, 2)
        .ok_or("the end is outside")?;
    let path = pathfinding::astar(&pawn, from, to, |_| true).ok_or("there is no path")?;

    let positions = path
        .states
        .iter()
        .filter_map(|&cell| grid.pos_from_index(cell));
    let positions: Vec<_> = positions.collect();
    println!(
        "The path costs {}. Its cells have [ ] around their height:\n",
        path.cost
    );
    for (z, row) in (0..).zip(&rows) {
        for (x, height) in (0..).zip(row) {
            if positions.iter().any(|pos| (pos.x, pos.z) == (x, z)) {
                print!("[{height}]");
            } else {
                print!(" {height} ");
            }
        }
        println!();
    }
    Ok(())
}
