# Quality gates. `just check all` before a commit.

# fmt, clippy and tests
all: fmt clippy
    cargo test --workspace

# Formatting
fmt:
    cargo fmt --all --check

# Lints, warnings are errors
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# The core builds for a target with no audio, windows or threads
core-portable:
    cargo check -p mpc-core --target wasm32-unknown-unknown
