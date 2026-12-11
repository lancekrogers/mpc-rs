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

# Regenerate fixtures/golden and fixtures/projects from a term-mpc checkout (headless: no sink, no device)
golden termmpc:
    just _term scripts/golden/golden.mts "{{termmpc}}" fixtures/golden
    just _term scripts/golden/projects.mts "{{termmpc}}" fixtures/projects

# Save every project fixture from mpc-rs (with edits) and check term-mpc reads them back
roundtrip termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    out=/tmp/mpc-rs-golden/roundtrip
    mkdir -p "$out"
    cargo run -q -p mpc-core --example roundtrip -- fixtures/projects "$out"
    just _term scripts/golden/roundtrip.mts "{{termmpc}}" fixtures/projects "$out"

# Runs a script against term-mpc's modules with every term-mpc path under /tmp/mpc-rs-golden
[private]
[positional-arguments]
_term script *args:
    #!/usr/bin/env bash
    set -euo pipefail
    s=/tmp/mpc-rs-golden
    mkdir -p "$s"
    export TERM_MPC_TEST_SCRATCH="$s/scratch" TERM_MPC_STATE="$s/state" TERM_MPC_RECORD_DIR="$s/record"
    export TERM_MPC_PROJECTS_DIR="$s/projects" TERM_MPC_SAMPLES_DIR="$s/samples" TERM_MPC_CACHE_DIR="$s/cache"
    export XDG_CONFIG_HOME="$s/config" XDG_DATA_HOME="$s/data" TERM_MPC_AFPLAY=/usr/bin/true TERM_MPC_SINK=null
    node --experimental-strip-types "$@"

# Store synthetic takes from mpc-rs and check term-mpc's loaders read them (headless: no device)
take-check termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    s=/tmp/mpc-rs-capture
    mkdir -p "$s"
    export TERM_MPC_TEST_SCRATCH="$s/scratch" TERM_MPC_STATE="$s/state" TERM_MPC_RECORD_DIR="$s/record"
    export TERM_MPC_PROJECTS_DIR="$s/projects" TERM_MPC_SAMPLES_DIR="$s/samples" TERM_MPC_CACHE_DIR="$s/cache"
    export XDG_CONFIG_HOME="$s/config" XDG_DATA_HOME="$s/data" TERM_MPC_AFPLAY=/usr/bin/true TERM_MPC_SINK=null
    cargo run -q -p mpc-core --example take -- "$s/out"
    node --experimental-strip-types scripts/capture/take.mts "{{termmpc}}" "$s/out"
