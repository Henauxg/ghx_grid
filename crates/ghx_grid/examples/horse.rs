//! Finds the path of a horse that takes two cells, and prints each step to the terminal.
//!
//! The horse must arrive with its head towards the start. It has no room to turn in the corridor,
//! so it turns before it enters, and walks backwards.

use std::error::Error;

use ghx_grid::cartesian::coordinates::{Cartesian2D, CARTESIAN_2D_DIRECTIONS};
use ghx_grid::cartesian::rotation::CartesianRotation;
use ghx_grid::cell_shape::CellShape;
use ghx_grid::grid::GridIndex;
use ghx_grid::grid_data::GridData;
use ghx_grid::pathfinding::{self, Movement};
use ghx_grid::regular_grid::RegularGrid;
use ghx_grid::rotation::Rotation;

/// The first line is the row with the highest `y`.
const MAP: [&str; 3] = [
    "...######", //
    ".........",
    "...######",
];

const WALL: char = '#';
const FLOOR: char = '.';
const HEAD: char = 'O';
const REAR: char = 'o';

struct Horse {
    is_wall: GridData<Cartesian2D, bool, RegularGrid<Cartesian2D>>,
    /// The anchor is the rear of the horse.
    body: CellShape<Cartesian2D>,
}

/// The rotation is part of the state, because it decides where the horse can go next.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    cell: GridIndex,
    rotation: CartesianRotation,
}

impl Horse {
    fn fits(&self, state: State) -> bool {
        let grid = self.is_wall.grid();
        grid.pos_from_index(state.cell)
            .and_then(|anchor| grid.place(anchor, &self.body, state.rotation))
            .is_some_and(|mut cells| cells.all(|cell| self.is_wall.get(cell) == Some(&false)))
    }

    fn walk(&self, from: State, steps: i32) -> Option<State> {
        let grid = self.is_wall.grid();
        // The directions follow each other counter-clockwise, as the rotations do.
        let &forwards = CARTESIAN_2D_DIRECTIONS.get(from.rotation.index())?;
        let pos = grid.step_by(grid.pos_from_index(from.cell)?, forwards, steps)?;
        let cell = grid.index_from_pos(pos)?;
        Some(State { cell, ..from })
    }
}

impl Movement for Horse {
    type State = State;

    fn cell(&self, state: State) -> GridIndex {
        state.cell
    }

    fn moves(&self, from: State) -> impl Iterator<Item = (State, u32)> {
        let turn = |by| {
            let rotation = from.rotation.rotated(by);
            Some(State { rotation, ..from })
        };
        let moves = [
            (self.walk(from, 1), 1),
            // It is slower backwards.
            (self.walk(from, -1), 2),
            (turn(CartesianRotation::Rot90), 1),
            (turn(CartesianRotation::Rot270), 1),
        ];
        let moves = moves.into_iter();
        moves
            .filter_map(|(state, cost)| Some((state?, cost)))
            .filter(|&(state, _)| self.fits(state))
    }

    fn min_cost_heuristic(&self, from: State, to: GridIndex) -> u32 {
        let grid = self.is_wall.grid();
        match (grid.pos_from_index(from.cell), grid.pos_from_index(to)) {
            (Some(from), Some(to)) => grid.distance(from, to),
            _ => 0,
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let columns = MAP.first().map_or(0, |row| row.len()) as u32;
    let grid = RegularGrid::new_cartesian_2d(columns, MAP.len() as u32);
    let cells = MAP.iter().rev().flat_map(|row| row.chars());
    let horse = Horse {
        is_wall: GridData::try_new(grid.clone(), cells.map(|cell| cell == WALL).collect())?,
        body: CellShape::rect(2, 1).pivot_on_anchor(),
    };

    let from = State {
        cell: grid
            .index_from_coords(0, 1, 0)
            .ok_or("the start is outside")?,
        rotation: CartesianRotation::Rot0,
    };
    let to = grid
        .index_from_coords(7, 1, 0)
        .ok_or("the end is outside")?;
    let is_backwards = |state: State| state.rotation == CartesianRotation::Rot180;
    let path = pathfinding::astar(&horse, from, to, is_backwards).ok_or("there is no path")?;

    println!(
        "The path costs {}. The head is `{HEAD}`, and the rear is `{REAR}`.\n",
        path.cost
    );
    for &state in &path.states {
        let mut icons = horse
            .is_wall
            .map(|&is_wall| if is_wall { WALL } else { FLOOR });
        let anchor = grid
            .pos_from_index(state.cell)
            .ok_or("the path left the grid")?;
        let body = grid.place_clipped(anchor, &horse.body, state.rotation);
        for (cell, icon) in body.zip([REAR, HEAD]) {
            if let Some(target) = icons.get_mut(cell) {
                *target = icon;
            }
        }
        for y in (0..grid.size_y()).rev() {
            let row: String = (0..grid.size_x())
                .filter_map(|x| icons.get((x, y)))
                .collect();
            println!("{row}");
        }
        println!();
    }
    Ok(())
}
