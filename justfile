# If this file is missing, run `git submodule update --init dev-standards`.
import 'dev-standards/standards/just/rust.just'

# Lists the recipes.
default:
    @just --list

# Runs every check.
check: check-rust check-libraries

# Checks a finished branch again once it holds the newer default branch.
check-merge: fmt-check clippy check-libraries

# The other checks also build the example, which turns on more features of Bevy. They would not
# notice a feature that a library uses without declaring it.

# Checks that the libraries build without the features of Bevy that only the example needs.
check-libraries: says-without-sccache
    cargo check -q {{ cargo_scope }} --locked
