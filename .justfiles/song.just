# Song and export parity with term-mpc. `just song golden <term-mpc-dir>` regenerates the fixtures.

set working-directory := '..'

# Regenerate fixtures/golden-song from a term-mpc checkout (headless: no sink, no device)
golden termmpc:
    just song _term scripts/golden/song.mts "{{termmpc}}" fixtures/golden-song /tmp/mpc-rs-golden-song/export

# Export a term-mpc demo's song from both apps and compare the WAV files byte for byte
[positional-arguments]
demo termmpc project:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf /tmp/mpc-rs-golden-song/demo/mpc-rs
    out=/tmp/mpc-rs-golden-song/demo
    mkdir -p "$out"
    rs=$(cargo run -q -p mpc-core --example export_song -- "$2" "$out/mpc-rs")
    just song _term scripts/golden/song-demo.mts "$1" "$2" "$rs" "$out/term-mpc"

# Every demo term-mpc ships with a song
demos termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    for d in "{{termmpc}}"/content/demos/*/; do just song demo "{{termmpc}}" "${d%/}"; done

# Runs a script against term-mpc's modules with every term-mpc path under /tmp/mpc-rs-golden-song
[private]
[positional-arguments]
_term script *args:
    #!/usr/bin/env bash
    set -euo pipefail
    s=/tmp/mpc-rs-golden-song
    mkdir -p "$s"
    export TERM_MPC_TEST_SCRATCH="$s/scratch" TERM_MPC_STATE="$s/state" TERM_MPC_RECORD_DIR="$s/record"
    export TERM_MPC_PROJECTS_DIR="$s/projects" TERM_MPC_SAMPLES_DIR="$s/samples" TERM_MPC_CACHE_DIR="$s/cache"
    export XDG_CONFIG_HOME="$s/config" XDG_DATA_HOME="$s/data" TERM_MPC_AFPLAY=/usr/bin/true TERM_MPC_SINK=null
    node --experimental-strip-types "$@"
