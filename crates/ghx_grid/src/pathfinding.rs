//! Searches for paths and for the cells that an actor can reach.
//!
//! The game describes how an actor moves with the trait [`Movement`], and the functions of this
//! module run the search.
//!
//! This module needs the feature `pathfinding`, which is off by default.
//!
//! ```
//! use ghx_grid::cartesian::coordinates::Cartesian2D;
//! use ghx_grid::grid::CellIndex;
//! use ghx_grid::grid_data::GridData;
//! use ghx_grid::pathfinding::{self, Movement};
//! use ghx_grid::regular_grid::RegularGrid;
//!
//! struct Walker<'map> {
//!     is_wall: &'map GridData<Cartesian2D, bool, RegularGrid<Cartesian2D>>,
//! }
//!
//! impl Movement for Walker<'_> {
//!     type State = CellIndex;
//!
//!     fn cell(&self, state: CellIndex) -> CellIndex {
//!         state
//!     }
//!
//!     fn moves(&self, from: CellIndex) -> impl Iterator<Item = (CellIndex, u32)> {
//!         let neighbours = self.is_wall.grid().neighbours(from);
//!         neighbours.filter(|&cell| !self.is_wall[cell]).map(|cell| (cell, 1))
//!     }
//!
//!     fn min_cost_heuristic(&self, from: CellIndex, to: CellIndex) -> u32 {
//!         let grid = self.is_wall.grid();
//!         match (grid.pos_from_index(from), grid.pos_from_index(to)) {
//!             (Some(from), Some(to)) => grid.distance(from, to),
//!             _ => 0,
//!         }
//!     }
//! }
//!
//! let mut is_wall = RegularGrid::new_cartesian_2d(3, 3).new_grid_data(false);
//! assert!(is_wall.set((1, 0), true));
//! assert!(is_wall.set((1, 1), true));
//! let walker = Walker { is_wall: &is_wall };
//!
//! // From the bottom left to the bottom right, around the wall.
//! let (from, to) = (CellIndex::new(0), CellIndex::new(2));
//! let path = pathfinding::astar(&walker, from, to, |_| true).ok_or("no path")?;
//! assert_eq!(path.states, [0, 3, 6, 7, 8, 5, 2].map(CellIndex::new));
//! assert_eq!(path.cost, 6);
//!
//! let reachable = pathfinding::reachable(&walker, from, 3);
//! assert_eq!(reachable.iter().count(), 4);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::collections::HashMap;
use std::hash::Hash;

#[cfg(feature = "bevy")]
use bevy::ecs::component::Component;
#[cfg(feature = "reflect")]
use bevy::ecs::reflect::ReflectComponent;
#[cfg(feature = "reflect")]
use bevy::reflect::Reflect;
use pathfinding::directed;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::grid::CellIndex;

/// How an actor moves on a map.
pub trait Movement {
    /// Everything that the search must remember about the actor at one point of a path.
    ///
    /// For most actors, it is their [`CellIndex`]. Add what changes the next moves, such as the
    /// rotation of a long body.
    type State: Copy + Eq + Hash;

    /// Returns the cell of the actor in this state. For a large body, it is the cell of its anchor.
    #[must_use]
    fn cell(&self, state: Self::State) -> CellIndex;

    /// Returns each legal move from `from` with its cost.
    ///
    /// The rules of the game are applied here: walls, jump height, terrain, turns, and whether the
    /// body fits. The actor cannot make a move that is not returned.
    fn moves(&self, from: Self::State) -> impl Iterator<Item = (Self::State, u32)>;

    /// Returns a quick estimate of the cost from `from` to the cell `to`, without obstacles.
    ///
    /// It must never be more than the real cost. Otherwise, [`astar`] can miss the cheapest path.
    /// Returning 0 is always correct, but slower.
    #[must_use]
    fn min_cost_heuristic(&self, from: Self::State, to: CellIndex) -> u32;
}

/// The states of an actor along a path, and the cost of this path.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(Component))]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Component))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Path<S> {
    /// Each state of the path, from the start to the end. Both are included.
    pub states: Vec<S>,
    /// The sum of the costs of the moves. It stops at `u32::MAX`.
    pub cost: u32,
}

impl<S> Path<S> {
    fn new((states, cost): (Vec<S>, u64)) -> Self {
        Self {
            states,
            cost: to_u32(cost),
        }
    }
}

/// Returns the cheapest path from `from` to the cell `to`, or `None` if there is none.
///
/// The path only ends in a state that `accept` returns `true` for, such as a state with the right
/// rotation. Use `|_| true` to accept any state on the cell.
///
/// If the number of states has no limit and no path exists, the search does not end.
#[must_use]
pub fn astar<M: Movement>(
    movement: &M,
    from: M::State,
    to: CellIndex,
    mut accept: impl FnMut(M::State) -> bool,
) -> Option<Path<M::State>> {
    let path = directed::astar::astar(
        &from,
        |&state| moves(movement, state),
        |&state| u64::from(movement.min_cost_heuristic(state, to)),
        |&state| movement.cell(state) == to && accept(state),
    );
    path.map(Path::new)
}

/// Returns the cheapest path from `from` to a state that `accept` returns `true` for, or `None` if
/// there is none.
///
/// It answers questions such as "where is the closest cell next to an enemy?". If `from` is
/// accepted, the path only contains `from`.
///
/// If the number of states has no limit and no path exists, the search does not end.
#[must_use]
pub fn nearest<M: Movement>(
    movement: &M,
    from: M::State,
    mut accept: impl FnMut(M::State) -> bool,
) -> Option<Path<M::State>> {
    let path = directed::dijkstra::dijkstra(
        &from,
        |&state| moves(movement, state),
        |&state| accept(state),
    );
    path.map(Path::new)
}

/// Returns every state that the actor can reach from `from` with moves that cost up to `budget` in
/// total.
#[must_use]
pub fn reachable<M: Movement>(movement: &M, from: M::State, budget: u32) -> Reachable<M::State> {
    let mut reachable = Reachable {
        states: Vec::new(),
        indexes: HashMap::new(),
    };
    let found = directed::dijkstra::dijkstra_reach(&from, |&state| moves(movement, state));
    for item in found.take_while(|item| item.total_cost <= u64::from(budget)) {
        // The search finds the previous state of the path first.
        let previous = item
            .parent
            .and_then(|state| reachable.indexes.get(&state).copied());
        reachable.indexes.insert(item.node, reachable.states.len());
        reachable.states.push(ReachedState {
            state: item.node,
            cost: to_u32(item.total_cost),
            previous,
        });
    }
    reachable
}

/// The states that an actor can reach, with the cheapest path to each of them.
///
/// [`reachable`] returns it.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "bevy", derive(Component))]
pub struct Reachable<S> {
    /// The cheapest ones come first.
    states: Vec<ReachedState<S>>,
    indexes: HashMap<S, usize>,
}

// `indexes` follows from `states`, so there is no need to compare it.
impl<S: PartialEq> PartialEq for Reachable<S> {
    fn eq(&self, other: &Self) -> bool {
        self.states == other.states
    }
}

impl<S: Eq> Eq for Reachable<S> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReachedState<S> {
    state: S,
    cost: u32,
    /// The index of the state before this one on the cheapest path, or `None` for the start.
    previous: Option<usize>,
}

impl<S: Copy + Eq + Hash> Reachable<S> {
    /// Returns each state and its cost, the cheapest ones first. The first one is the start.
    ///
    /// Several states can be on the same cell, such as two rotations of the same body.
    pub fn iter(&self) -> impl Iterator<Item = (S, u32)> + '_ {
        self.states
            .iter()
            .map(|reached| (reached.state, reached.cost))
    }

    /// Returns the cost of the cheapest path to this state, or `None` if the actor cannot reach it.
    #[must_use]
    pub fn cost(&self, state: S) -> Option<u32> {
        Some(self.find(state)?.cost)
    }

    /// Returns the cheapest path to this state, or `None` if the actor cannot reach it.
    #[must_use]
    pub fn path_to(&self, state: S) -> Option<Path<S>> {
        let end = self.find(state)?;
        let mut states = vec![end.state];
        let mut previous = end.previous;
        while let Some(reached) = previous.and_then(|index| self.states.get(index)) {
            states.push(reached.state);
            previous = reached.previous;
        }
        states.reverse();
        Some(Path {
            states,
            cost: end.cost,
        })
    }

    fn find(&self, state: S) -> Option<&ReachedState<S>> {
        self.states.get(*self.indexes.get(&state)?)
    }
}

/// Returns the moves with their cost as a `u64`, so that the sum of a path cannot overflow.
fn moves<M: Movement>(movement: &M, from: M::State) -> impl Iterator<Item = (M::State, u64)> + '_ {
    let moves = movement.moves(from);
    moves.map(|(state, cost)| (state, u64::from(cost)))
}

fn to_u32(cost: u64) -> u32 {
    u32::try_from(cost).unwrap_or(u32::MAX)
}
