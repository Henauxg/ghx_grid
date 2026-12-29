# ghx_grid

Before anything else, read @docs/standards/develop.md and follow it.
If `docs/standards/` is missing, first run `git submodule update --init dev-standards`, then `just install-dev-standards`.

The Rust standard is in `docs/standards/rust/README.md`.

This repository is a Cargo workspace with two published crates:

- `crates/ghx_grid`: grid structures and algorithms. It only depends on Bevy if the feature `bevy` or `reflect` is on.
- `crates/bevy_ghx_grid`: the Bevy plugins. It exports `ghx_grid`. Its example `explorer` opens a window.

The crate `benchmarks` measures the speed of `ghx_grid` and is not published. Run it before and after a change that can affect the speed. Its [README](benchmarks/README.md) says how.

While you work on `ghx_grid`, run `just test-crate ghx_grid`. It only tests this crate. `just check` also builds and tests `bevy_ghx_grid`. Run it before you ask for a merge.
