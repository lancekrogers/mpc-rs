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

# Regenerate fixtures/golden from a term-mpc checkout (headless: no sink, no device)
golden termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    s=/tmp/mpc-rs-golden
    mkdir -p "$s"
    export TERM_MPC_TEST_SCRATCH="$s/scratch" TERM_MPC_STATE="$s/state" TERM_MPC_RECORD_DIR="$s/record"
    export TERM_MPC_PROJECTS_DIR="$s/projects" TERM_MPC_SAMPLES_DIR="$s/samples" TERM_MPC_CACHE_DIR="$s/cache"
    export XDG_CONFIG_HOME="$s/config" XDG_DATA_HOME="$s/data" TERM_MPC_AFPLAY=/usr/bin/true TERM_MPC_SINK=null
    node --experimental-strip-types scripts/golden/golden.mts "{{termmpc}}" fixtures/golden
