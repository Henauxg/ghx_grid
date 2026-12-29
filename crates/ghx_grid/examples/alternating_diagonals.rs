//! Prints the cells that an actor can reach if every second diagonal costs 2 instead of 1, as in
//! some tabletop games.

use std::error::Error;

use ghx_grid::cartesian::coordinates::Cartesian2D;
use ghx_grid::grid::CellIndex;
use ghx_grid::pathfinding::{self, Movement};
use ghx_grid::position::GridDelta;
use ghx_grid::regular_grid::RegularGrid;

const SIZE: u32 = 15;
const BUDGET: u32 = 6;

struct Hero {
    grid: RegularGrid<Cartesian2D>,
}

/// The cost of the next diagonal depends on the previous ones, so the state includes it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    cell: CellIndex,
    is_next_diagonal_long: bool,
}

impl Movement for Hero {
    type State = State;

    fn cell(&self, state: State) -> CellIndex {
        state.cell
    }

    fn moves(&self, from: State) -> impl Iterator<Item = (State, u32)> {
        let steps = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
        steps
            .filter(|&step| step != (0, 0))
            .filter_map(move |(dx, dy)| {
                let from_pos = self.grid.pos_from_index(from.cell)?;
                let pos = self.grid.offset(from_pos, GridDelta::new(dx, dy, 0))?;
                let is_diagonal = dx != 0 && dy != 0;
                let state = State {
                    cell: self.grid.index_from_pos(pos)?,
                    is_next_diagonal_long: from.is_next_diagonal_long != is_diagonal,
                };
                let is_long = is_diagonal && from.is_next_diagonal_long;
                Some((state, if is_long { 2 } else { 1 }))
            })
    }

    fn min_cost_heuristic(&self, _from: State, _to: CellIndex) -> u32 {
        // `reachable` does not use it.
        0
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let grid = RegularGrid::new_cartesian_2d(SIZE, SIZE);
    let hero = Hero { grid: grid.clone() };
    let centre = grid
        .index_from_coords(SIZE / 2, SIZE / 2, 0)
        .ok_or("the grid is empty")?;
    let start = State {
        cell: centre,
        is_next_diagonal_long: false,
    };

    let mut costs = grid.default_grid_data::<Option<u32>>();
    for (state, cost) in pathfinding::reachable(&hero, start, BUDGET).iter() {
        // The cheapest state of a cell comes first.
        if let Some(known) = costs.get_mut(hero.cell(state)) {
            known.get_or_insert(cost);
        }
    }

    println!("The cost to reach each cell, up to {BUDGET}:\n");
    for y in (0..SIZE).rev() {
        for x in 0..SIZE {
            match costs.get((x, y)) {
                Some(Some(cost)) => print!("{cost} "),
                _ => print!(". "),
            }
        }
        println!();
    }
    Ok(())
}
