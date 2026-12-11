# Chop, sample-edit, 16 Levels and Full Level goldens.

# Regenerate fixtures/golden-chop from a term-mpc checkout (headless: no sink, no device)
golden-chop termmpc:
    just _term_chop scripts/golden-chop/chop.mts "{{termmpc}}" fixtures/golden-chop

# Write sample WAVs with mpc-rs and check term-mpc's loader reads them back
wav-check termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    out=/tmp/mpc-rs-golden-chop/wavs
    mkdir -p "$out"
    cargo run -q -p mpc-core --example sample_wavs -- fixtures/golden-chop "$out"
    just _term_chop scripts/golden-chop/readback.mts "{{termmpc}}" "$out"

# Runs a script against term-mpc's modules with every term-mpc path under /tmp/mpc-rs-golden-chop
[private]
[positional-arguments]
_term_chop script *args:
    #!/usr/bin/env bash
    set -euo pipefail
    s=/tmp/mpc-rs-golden-chop
    mkdir -p "$s"
    export TERM_MPC_TEST_SCRATCH="$s/scratch" TERM_MPC_STATE="$s/state" TERM_MPC_RECORD_DIR="$s/record"
    export TERM_MPC_PROJECTS_DIR="$s/projects" TERM_MPC_SAMPLES_DIR="$s/samples" TERM_MPC_CACHE_DIR="$s/cache"
    export XDG_CONFIG_HOME="$s/config" XDG_DATA_HOME="$s/data" TERM_MPC_AFPLAY=/usr/bin/true TERM_MPC_SINK=null
    node --experimental-strip-types "$@"
