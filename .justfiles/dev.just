# Everyday recipes, imported at the top level.

# Build every crate (release)
build:
    cargo build --workspace --release

# Run all tests (no audio device, no window)
test:
    cargo test --workspace

# Open the pad window (mpc-rs flags: just run --help)
[positional-arguments]
run *args:
    cargo run --release -p mpc-app -- "$@"

# Open the pad window with the touch probe readout
[positional-arguments]
probe *args:
    cargo run --release -p mpc-app -- --probe "$@"
