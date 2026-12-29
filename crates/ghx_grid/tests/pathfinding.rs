//! Searches for actors of several sizes, on square and hex grids.

#![cfg(test)]
#![cfg(feature = "pathfinding")]

use std::cell::Cell;
use std::collections::HashMap;

use ghx_grid::cartesian::coordinates::{Cartesian2D, Cartesian3D};
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::cartesian::rotation::CartesianRotation;
use ghx_grid::cell_shape::CellShape;
use ghx_grid::coordinate_system::CoordinateSystem;
use ghx_grid::grid::CellIndex;
use ghx_grid::grid_data::GridData;
use ghx_grid::pathfinding::{self, Movement, Path};
use ghx_grid::position::CellPosition;
use ghx_grid::regular_grid::RegularGrid;

/// Returns the next number of a sequence that looks random (SplitMix64).
fn next_random(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *seed;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// An actor that takes one cell. The map contains the cost to enter each cell, or `None` for a
/// wall.
struct Walker<C: CoordinateSystem> {
    costs: GridData<C, Option<u32>>,
}

impl<C: CoordinateSystem> Walker<C> {
    /// One cell in four is a wall, and the others cost from 1 to 5.
    fn random(grid: &RegularGrid<C>, seed: &mut u64) -> Self {
        Self {
            costs: GridData::from_fn(grid.clone(), |_| match next_random(seed) % 20 {
                value @ 0..15 => Some(value as u32 % 5 + 1),
                _ => None,
            }),
        }
    }

    /// Finds the cost from `from` to each cell with the Bellman-Ford algorithm: it tries the moves
    /// from every cell until no cost changes.
    fn all_costs(&self, from: CellIndex) -> GridData<C, Option<u32>> {
        let mut found = self.costs.grid().new_grid_data(None);
        found[from] = Some(0);
        let mut has_changed = true;
        while has_changed {
            has_changed = false;
            for cell in self.costs.grid().indexes() {
                let Some(cost) = found[cell] else { continue };
                for (next, move_cost) in self.moves(cell) {
                    if found[next].is_none_or(|known| cost + move_cost < known) {
                        found[next] = Some(cost + move_cost);
                        has_changed = true;
                    }
                }
            }
        }
        found
    }
}

impl<C: CoordinateSystem> Movement for Walker<C> {
    type State = CellIndex;

    fn cell(&self, state: CellIndex) -> CellIndex {
        state
    }

    fn moves(&self, from: CellIndex) -> impl Iterator<Item = (CellIndex, u32)> {
        let neighbours = self.costs.grid().neighbours(from);
        neighbours.filter_map(|cell| Some((cell, self.costs[cell]?)))
    }

    fn min_cost_heuristic(&self, from: CellIndex, to: CellIndex) -> u32 {
        distance(self.costs.grid(), from, to)
    }
}

fn distance<C: CoordinateSystem>(grid: &RegularGrid<C>, from: CellIndex, to: CellIndex) -> u32 {
    let from = grid.pos_from_index(from).unwrap();
    grid.distance(from, grid.pos_from_index(to).unwrap())
}

/// Checks that each step of the path is a legal move, and that its cost is the sum of the moves.
#[track_caller]
fn check_path<M: Movement>(movement: &M, path: &Path<M::State>, from: M::State) {
    assert!(path.states[0] == from);
    let mut cost = 0;
    for step in path.states.windows(2) {
        let mut moves = movement.moves(step[0]);
        cost += moves.find(|&(next, _)| next == step[1]).unwrap().1;
    }
    assert_eq!(path.cost, cost);
}

#[test]
fn every_search_finds_the_cheapest_paths_on_random_maps() {
    fn check<C: CoordinateSystem>(grid: &RegularGrid<C>, seed: &mut u64) {
        let walker = Walker::random(grid, seed);
        let from = CellIndex::new(next_random(seed) as usize % grid.cell_count());
        let costs = walker.all_costs(from);

        for to in grid.indexes() {
            let path = pathfinding::astar(&walker, from, to, |_| true);
            assert_eq!(path.as_ref().map(|path| path.cost), costs[to], "{grid}");
            if let Some(path) = path {
                assert_eq!(path.states.last(), Some(&to));
                check_path(&walker, &path, from);
            }
        }

        let budget = 12;
        let reachable = pathfinding::reachable(&walker, from, budget);
        for cell in grid.indexes() {
            let expected = costs[cell].filter(|&cost| cost <= budget);
            assert_eq!(reachable.cost(cell), expected);
            let path = reachable.path_to(cell);
            assert_eq!(path.as_ref().map(|path| path.cost), expected);
            if let Some(path) = path {
                assert_eq!(path.states.last(), Some(&cell));
                check_path(&walker, &path, from);
            }
        }
        let found: Vec<_> = reachable.iter().collect();
        assert_eq!(found[0], (from, 0));
        assert!(found.is_sorted_by_key(|&(_, cost)| cost));
        assert_eq!(
            found.len(),
            costs
                .iter()
                .filter(|cost| cost.is_some_and(|cost| cost <= budget))
                .count()
        );

        let is_goal = |cell: CellIndex| cell.get() % 7 == 3;
        let nearest = pathfinding::nearest(&walker, from, is_goal);
        let expected = grid
            .indexes()
            .filter(|&cell| is_goal(cell))
            .filter_map(|cell| costs[cell])
            .min();
        assert_eq!(nearest.as_ref().map(|path| path.cost), expected);
        if let Some(path) = nearest {
            assert!(path.states.last().is_some_and(|&cell| is_goal(cell)));
            check_path(&walker, &path, from);
        }
    }
    let mut seed = 0;
    for _ in 0..20 {
        check(&RegularGrid::new_cartesian_2d(9, 8), &mut seed);
        check(&RegularGrid::new_cartesian_2d(9, 8).looping_x(), &mut seed);
        check(&RegularGrid::new_cartesian_3d(4, 3, 5), &mut seed);
        check(&RegularGrid::new_hex_2d(9, 8), &mut seed);
        check(
            &RegularGrid::new_hex_2d(9, 8).looping_y().unwrap(),
            &mut seed,
        );
        check(&RegularGrid::new_hex_3d(4, 3, 5), &mut seed);
    }
}

/// Reads a map where `#` is a wall. The first line is the row with the highest `y`.
fn walls<const N: usize>(rows: [&str; N]) -> GridData<Cartesian2D, bool> {
    let grid = RegularGrid::new_cartesian_2d(rows[0].len() as u32, N as u32);
    let cells = rows.iter().rev().flat_map(|row| row.chars());
    GridData::try_new(grid, cells.map(|cell| cell == '#').collect()).unwrap()
}

/// An actor of 2x2 cells.
struct Ogre {
    is_wall: GridData<Cartesian2D, bool>,
    body: CellShape<Cartesian2D>,
}

impl Ogre {
    fn new(is_wall: GridData<Cartesian2D, bool>) -> Self {
        Self {
            is_wall,
            body: CellShape::rect(2, 2),
        }
    }
}

impl Movement for Ogre {
    type State = CellIndex;

    fn cell(&self, state: CellIndex) -> CellIndex {
        state
    }

    fn moves(&self, from: CellIndex) -> impl Iterator<Item = (CellIndex, u32)> {
        let grid = self.is_wall.grid();
        let fits = |&anchor: &CellIndex| {
            let anchor = grid.pos_from_index(anchor).unwrap();
            grid.place(anchor, &self.body, CartesianRotation::Rot0)
                .is_some_and(|mut cells| cells.all(|cell| self.is_wall.get(cell) == Some(&false)))
        };
        grid.neighbours(from).filter(fits).map(|cell| (cell, 1))
    }

    fn min_cost_heuristic(&self, from: CellIndex, to: CellIndex) -> u32 {
        distance(self.is_wall.grid(), from, to)
    }
}

#[test]
fn a_large_actor_needs_a_wide_corridor() {
    // The ogre goes from the left room to the right one.
    let (from, to) = (CellIndex::new(0), CellIndex::new(7));
    let narrow = Ogre::new(walls([
        "...###...", //
        ".........",
        "...###...",
    ]));
    assert_eq!(pathfinding::astar(&narrow, from, to, |_| true), None);
    let wide = Ogre::new(walls([
        ".........", //
        ".........",
        "...###...",
    ]));
    let path = pathfinding::astar(&wide, from, to, |_| true).unwrap();
    // 7 cells to the right, and one up and down.
    assert_eq!(path.cost, 9);
}

/// An actor of 2 cells: the anchor is its rear, and the other cell is its head.
struct Horse {
    is_wall: GridData<Cartesian2D, bool>,
    body: CellShape<Cartesian2D>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct HorseState {
    cell: CellIndex,
    rotation: CartesianRotation,
}

impl Horse {
    fn fits(&self, state: HorseState) -> bool {
        let anchor = self.is_wall.grid().pos_from_index(state.cell).unwrap();
        let cells = self
            .is_wall
            .grid()
            .place(anchor, &self.body, state.rotation);
        cells.is_some_and(|mut cells| cells.all(|cell| self.is_wall.get(cell) == Some(&false)))
    }
}

impl Movement for Horse {
    type State = HorseState;

    fn cell(&self, state: HorseState) -> CellIndex {
        state.cell
    }

    /// The horse walks forwards for 1, walks backwards for 2, and turns by 90° for 1.
    fn moves(&self, from: HorseState) -> impl Iterator<Item = (HorseState, u32)> {
        use ghx_grid::rotation::Rotation;

        let grid = self.is_wall.grid();
        let forwards = Cartesian2D.directions()[from.rotation.index().get()];
        let walk = move |units| {
            let cell = grid.step_by(grid.pos_from_index(from.cell)?, forwards, units)?;
            let cell = grid.index_from_pos(cell)?;
            Some(HorseState { cell, ..from })
        };
        let turn = |by| HorseState {
            rotation: from.rotation.rotated(by),
            ..from
        };
        let moves = [
            (walk(1), 1),
            (walk(-1), 2),
            (Some(turn(CartesianRotation::Rot90)), 1),
            (Some(turn(CartesianRotation::Rot270)), 1),
        ];
        let moves = moves.into_iter();
        moves
            .filter_map(|(state, cost)| Some((state?, cost)))
            .filter(|&(state, _)| self.fits(state))
    }

    fn min_cost_heuristic(&self, from: HorseState, to: CellIndex) -> u32 {
        distance(self.is_wall.grid(), from.cell, to)
    }
}

#[test]
fn a_horse_turns_before_it_enters_a_corridor() {
    use ghx_grid::rotation::Rotation;

    let horse = Horse {
        is_wall: walls([
            "...#####", //
            "........", //
            "...#####",
        ]),
        body: CellShape::rect(2, 1).pivot_on_anchor(),
    };
    let grid = horse.is_wall.grid();
    let from = HorseState {
        cell: grid.index_from_coords(0, 1, 0).unwrap(),
        rotation: CartesianRotation::Rot0,
    };
    let to = grid.index_from_coords(6, 1, 0).unwrap();

    let any = pathfinding::astar(&horse, from, to, |_| true).unwrap();
    check_path(&horse, &any, from);
    assert_eq!(any.cost, 6);
    assert!(any
        .states
        .iter()
        .all(|state| state.rotation == from.rotation));

    let backwards = from.rotation.opposite();
    let path = pathfinding::astar(&horse, from, to, |state| state.rotation == backwards).unwrap();
    check_path(&horse, &path, from);
    assert_eq!(path.states.last().unwrap().rotation, backwards);
    // The corridor starts at x = 3. In it, the horse no longer turns.
    let entrance = |state: &&HorseState| grid.pos_from_index(state.cell).unwrap().x >= 3;
    let in_corridor: Vec<_> = path.states.iter().filter(entrance).collect();
    assert_eq!(in_corridor.len(), 4);
    assert!(in_corridor.iter().all(|state| state.rotation == backwards));

    // Without a room to turn in, it cannot arrive backwards.
    let horse = Horse {
        is_wall: walls(["........"]),
        ..horse
    };
    let (cell, to) = (CellIndex::new(0), CellIndex::new(6));
    let from = HorseState { cell, ..from };
    let path = pathfinding::astar(&horse, from, to, |state| state.rotation == backwards);
    assert_eq!(path, None);
}

/// An actor that stands in the empty cell above a solid block. It is 2 cells high, climbs one block
/// and jumps down any height.
struct Pawn {
    is_solid: GridData<Cartesian3D, bool>,
    body: CellShape<Cartesian3D>,
}

impl Pawn {
    fn new(is_solid: GridData<Cartesian3D, bool>) -> Self {
        Self {
            is_solid,
            body: CellShape::cuboid(1, 2, 1),
        }
    }

    fn is_free(&self, anchor: CellPosition) -> bool {
        let grid = self.is_solid.grid();
        let cells = grid.place(anchor, &self.body, CartesianRotation::Rot0);
        cells.is_some_and(|mut cells| cells.all(|cell| self.is_solid.get(cell) == Some(&false)))
    }

    /// Returns the cell where the pawn stands after it left the column of `from`.
    fn step(&self, from: CellPosition, direction: CartesianDirection) -> Option<CellPosition> {
        let grid = self.is_solid.grid();
        let side = grid.step(from, direction)?;
        if self.is_solid.get(side) == Some(&true) {
            // It climbs, and needs room above its head.
            let above = grid.step(from, CartesianDirection::YForward)?;
            let top = grid.step(side, CartesianDirection::YForward)?;
            return (self.is_free(above) && self.is_free(top)).then_some(top);
        }
        if !self.is_free(side) {
            return None;
        }
        let mut landing = side;
        for below in grid.walk(side, CartesianDirection::YBackward) {
            if self.is_solid.get(below) == Some(&true) {
                return Some(landing);
            }
            landing = below;
        }
        None
    }
}

impl Movement for Pawn {
    type State = CellIndex;

    fn cell(&self, state: CellIndex) -> CellIndex {
        state
    }

    fn moves(&self, from: CellIndex) -> impl Iterator<Item = (CellIndex, u32)> {
        let from = self.is_solid.grid().pos_from_index(from).unwrap();
        let directions = [
            CartesianDirection::XForward,
            CartesianDirection::XBackward,
            CartesianDirection::ZForward,
            CartesianDirection::ZBackward,
        ];
        directions.into_iter().filter_map(move |direction| {
            let cell = self.step(from, direction)?;
            Some((self.is_solid.grid().index_from_pos(cell)?, 1))
        })
    }

    fn min_cost_heuristic(&self, from: CellIndex, to: CellIndex) -> u32 {
        // A climb and a fall are free, so only the columns count.
        let grid = self.is_solid.grid();
        let from = grid.pos_from_index(from).unwrap();
        let to = grid.pos_from_index(to).unwrap();
        from.x.abs_diff(to.x) + from.z.abs_diff(to.z)
    }
}

/// Creates a map with one row of columns, from the number of solid blocks in each.
fn terrain<const N: usize>(heights: [u32; N]) -> GridData<Cartesian3D, bool> {
    let grid = RegularGrid::new_cartesian_3d(N as u32, 6, 1);
    GridData::from_fn(grid.clone(), |index| {
        let pos = grid.pos_from_index(index).unwrap();
        pos.y < heights[pos.x as usize]
    })
}

#[test]
fn a_pawn_climbs_one_block_in_a_single_move() {
    let pawn = Pawn::new(terrain([1, 1, 2, 3, 1]));
    let grid = pawn.is_solid.grid();
    let cell = |x, y| grid.index_from_coords(x, y, 0).unwrap();
    let path = pathfinding::astar(&pawn, cell(0, 1), cell(4, 1), |_| true).unwrap();
    assert_eq!(
        path.states,
        [cell(0, 1), cell(1, 1), cell(2, 2), cell(3, 3), cell(4, 1)]
    );
    assert_eq!(path.cost, 4);

    // Two blocks are too high.
    let back = pathfinding::astar(&pawn, cell(4, 1), cell(0, 1), |_| true);
    assert_eq!(back, None);

    // A ceiling above its head keeps it from climbing, but not from walking.
    let mut is_solid = terrain([1, 1, 2]);
    assert!(is_solid.set((0, 3, 0), true));
    assert!(is_solid.set((1, 3, 0), true));
    let pawn = Pawn::new(is_solid);
    let grid = pawn.is_solid.grid();
    let start = grid.index_from_coords(0, 1, 0).unwrap();
    let reachable = pathfinding::reachable(&pawn, start, 10);
    let cells: Vec<_> = reachable.iter().collect();
    let next = grid.index_from_coords(1, 1, 0).unwrap();
    assert_eq!(cells, [(start, 0), (next, 1)]);
}

/// States without a grid, where the moves are a list.
struct Graph(HashMap<usize, Vec<(usize, u32)>>);

impl Movement for Graph {
    type State = usize;

    fn cell(&self, state: usize) -> CellIndex {
        CellIndex::new(state)
    }

    fn moves(&self, from: usize) -> impl Iterator<Item = (usize, u32)> {
        self.0.get(&from).into_iter().flatten().copied()
    }

    fn min_cost_heuristic(&self, _from: usize, _to: CellIndex) -> u32 {
        0
    }
}

/// Counts the calls to [`Movement::moves`].
struct Counter<M> {
    movement: M,
    calls: Cell<usize>,
}

impl<M: Movement> Movement for Counter<M> {
    type State = M::State;

    fn cell(&self, state: M::State) -> CellIndex {
        self.movement.cell(state)
    }

    fn moves(&self, from: M::State) -> impl Iterator<Item = (M::State, u32)> {
        self.calls.set(self.calls.get() + 1);
        self.movement.moves(from)
    }

    fn min_cost_heuristic(&self, from: M::State, to: CellIndex) -> u32 {
        self.movement.min_cost_heuristic(from, to)
    }
}

#[test]
fn the_estimate_shortens_the_search() {
    let walker = Counter {
        movement: Walker {
            costs: RegularGrid::new_cartesian_2d(20, 20).new_grid_data(Some(1)),
        },
        calls: Cell::new(0),
    };
    // From the middle of the map to the end of the same row.
    let (from, to) = (CellIndex::new(210), CellIndex::new(219));
    let nearest = pathfinding::nearest(&walker, from, |cell| cell == to);
    let calls_without_estimate = walker.calls.take();
    let path = pathfinding::astar(&walker, from, to, |_| true);
    assert_eq!(path.unwrap().cost, nearest.unwrap().cost);
    assert!(walker.calls.get() * 5 < calls_without_estimate);
}

#[test]
fn huge_costs_do_not_overflow() {
    let graph = Graph(HashMap::from([
        (0, vec![(1, u32::MAX), (2, u32::MAX)]),
        (1, vec![(3, u32::MAX)]),
        (2, vec![(3, 5)]),
    ]));
    let path = pathfinding::astar(&graph, 0, CellIndex::new(3), |_| true).unwrap();
    // The path through 1 costs more, although neither sum fits in a `u32`.
    assert_eq!(path.states, [0, 2, 3]);
    assert_eq!(path.cost, u32::MAX);
    let path = pathfinding::nearest(&graph, 0, |state| state == 3).unwrap();
    assert_eq!(path.states, [0, 2, 3]);
    let reachable = pathfinding::reachable(&graph, 0, u32::MAX);
    assert_eq!(reachable.cost(2), Some(u32::MAX));
    assert_eq!(reachable.cost(3), None);
}

#[test]
fn two_searches_with_the_same_result_are_equal() {
    let graph = Graph(HashMap::from([(0, vec![(1, 2), (2, 5)])]));
    let near = pathfinding::reachable(&graph, 0, 2);
    assert_eq!(near, pathfinding::reachable(&graph, 0, 4));
    assert_ne!(near, pathfinding::reachable(&graph, 0, 5));
}

#[cfg(feature = "serde")]
#[test]
fn the_saved_format_does_not_change() {
    let walker = Walker {
        costs: RegularGrid::new_cartesian_2d(2, 1).new_grid_data(Some(3)),
    };
    let (from, to) = (CellIndex::new(0), CellIndex::new(1));
    let path = pathfinding::astar(&walker, from, to, |_| true).unwrap();
    let json = r#"{"states":[0,1],"cost":3}"#;
    assert_eq!(serde_json::to_string(&path).unwrap(), json);
    let read: Path<CellIndex> = serde_json::from_str(json).unwrap();
    assert_eq!(read, path);
}

#[test]
fn the_start_is_reached_for_free() {
    let graph = Graph(HashMap::from([
        (0, vec![(1, 0), (2, 1)]),
        (1, vec![(0, 0)]),
    ]));
    let stay = pathfinding::nearest(&graph, 0, |state| state == 0).unwrap();
    assert_eq!((stay.states.as_slice(), stay.cost), ([0].as_slice(), 0));
    assert_eq!(
        pathfinding::astar(&graph, 0, CellIndex::new(0), |_| true),
        Some(stay.clone())
    );
    assert_eq!(
        pathfinding::nearest(&graph, 0, |_| true),
        Some(stay.clone())
    );
    let reachable = pathfinding::reachable(&graph, 0, 0);
    assert_eq!(reachable.path_to(0), Some(stay));
    assert!(reachable.iter().eq([(0, 0), (1, 0)]));
    assert_eq!(reachable.path_to(2), None);
}
