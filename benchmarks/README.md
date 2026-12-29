# Benchmarks

These benchmarks measure the areas, the lines of sight, the paths and the flood fill of `ghx_grid`, with [criterion](https://crates.io/crates/criterion). They run on square and hex grids, in 2D and in 3D. This crate is not published.

## Run the benchmarks

From the root of the repository, run all of them, which takes about a minute:

```sh
cargo bench -p benchmarks
```

Add a part of a name to run only some of them, such as the areas in sight:

```sh
cargo bench -p benchmarks -- area_in_sight
```

Criterion compares each result with the one of the last run. To measure a change, run the benchmarks before and after it. Close other programs first, because they change the results.

Some processors have fast and slow cores. If a result is up to twice as slow as before, run the benchmark again, because it may have run on a slow core.

## Maps

| Grid | Cells | Obstacles |
| --- | --- | --- |
| 2D | 100 x 100 | A pillar on 1 cell in 16, and a wall on 1 edge in 32 |
| 3D | 64 x 32 x 64, with 32 layers | Hills, with a pillar of 4 layers on 1 column in 16, and a wall on 1 edge in 32, up to 4 layers above the hills |

## Results

| Benchmark | What it calculates | Square 2D | Hex 2D | Square 3D | Hex 3D |
| --- | --- | --- | --- | --- | --- |
| `area_through_obstacles` | A ball of radius 10, through obstacles | 5.2 µs | 9.1 µs | 97 µs | 219 µs |
| `area_in_sight` | The same ball, in sight | 45 µs | 53 µs | 1.2 ms | 1.3 ms |
| `area_around_corners` | The same ball, around corners | 20 µs | 27 µs | 557 µs | 757 µs |
| `cone_in_sight` | A cone of length 10, in sight | 12 µs | 20 µs | 166 µs | 355 µs |
| `touches_in_sight` | Whether the ball in sight touches a body of 3 cells | 0.7 µs | 0.3 µs | 0.8 µs | 0.3 µs |
| `line_of_sight` | A line of sight to a cell 20 columns and 10 rows away, on a grid without obstacles | 0.4 µs | 0.4 µs | 0.4 µs | 0.4 µs |
| `astar` | A path to the same cell, around the obstacles | 6.1 µs | 7.3 µs | 9.7 µs | 12 µs |
| `reachable` | The cells that are up to 10 steps away | 18 µs | 34 µs | 138 µs | 265 µs |
| `flood_fill` | Every free cell that is connected to the actor, without the walls on the edges | 24 µs | 55 µs | 265 µs | 388 µs |

The ball contains 441 cells on the square 2D grid, 331 on the hex 2D grid, 9261 on the square 3D grid and 6951 on the hex 3D grid. The ball in sight does not touch the body, so `touches_in_sight` checks every cell of the body that is in the ball: 3 cells on the square grids and 1 on the hex grids.

These are the medians on the fast cores of an i7-14700KF, measured on 2026-12-29 with ghx_grid 0.11.0, or 0.12.0 for `flood_fill`. Criterion does not print the medians. It writes them to `target/criterion/<benchmark>/<grid>/new/estimates.json`.
