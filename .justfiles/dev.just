# Everyday recipes, imported at the top level.

# Build every crate (release)
build:
    cargo build --workspace --release

# Run all tests (no audio device, no window; per-user folders point at scratch)
[unix]
test:
    MPC_RS_CONFIG_DIR=/tmp/mpc-rs-test/config MPC_RS_DATA_DIR=/tmp/mpc-rs-test/data XDG_CONFIG_HOME=/tmp/mpc-rs-test/xdg-config XDG_DATA_HOME=/tmp/mpc-rs-test/xdg-data cargo test --workspace

# Run all tests (no audio device, no window; per-user folders point at scratch)
[windows]
test:
    $env:MPC_RS_CONFIG_DIR="$env:TEMP\mpc-rs-test\config"; $env:MPC_RS_DATA_DIR="$env:TEMP\mpc-rs-test\data"; cargo test --workspace; exit $LASTEXITCODE

# Open the pad window (mpc-rs flags: just run --help)
[unix]
[positional-arguments]
run *args:
    cargo run --release -p mpc-app -- "$@"

# Open the pad window (mpc-rs flags: just run --help)
[windows]
run *args:
    cargo run --release -p mpc-app -- {{args}}

# Open the pad window with the touch probe readout
[positional-arguments]
probe *args:
    cargo run --release -p mpc-app -- --probe "$@"

# Regenerate every fixture from a term-mpc checkout (headless: no sink, no device)
golden termmpc:
    just _term scripts/golden/golden.mts "{{termmpc}}" fixtures/golden
    just _term scripts/golden/projects.mts "{{termmpc}}" fixtures/projects
    just _term scripts/golden/sessions.mts "{{termmpc}}" fixtures/sessions
    just _term scripts/golden/seqedit.mts "{{termmpc}}" fixtures/projects fixtures/seqedit.json

# Save every project fixture from mpc-rs (with edits) and one from the panel; check term-mpc reads them back
roundtrip termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    out=/tmp/mpc-rs-golden/roundtrip
    mkdir -p "$out"
    cargo run -q -p mpc-core --example roundtrip -- fixtures/projects "$out"
    just _term scripts/golden/roundtrip.mts "{{termmpc}}" fixtures/projects "$out"
    export MPC_RS_CONFIG_DIR=/tmp/mpc-rs-test/config MPC_RS_DATA_DIR=/tmp/mpc-rs-test/data XDG_CONFIG_HOME=/tmp/mpc-rs-test/xdg-config XDG_DATA_HOME=/tmp/mpc-rs-test/xdg-data
    MPC_RS_PANEL_SAVE_DIR="$out/panel" cargo test -q -p mpc-app a_project_saved_from_the_panel_keeps_unknown_keys > /dev/null
    just _term scripts/golden/panel-save.mts "{{termmpc}}" fixtures/projects/starter-beat/project.json "$out/panel"
    MPC_RS_PANEL_FOLDER_DIR="$out/folder" cargo test -q -p mpc-app a_sample_moved_into_a_subfolder_is_saved_as_a_local_path > /dev/null
    just _term scripts/golden/panel-folder.mts "{{termmpc}}" "$out/folder"

# Record a take in mpc-rs, save it, and check term-mpc renders the saved project the same
crossrender termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    out=/tmp/mpc-rs-golden/crossrender
    mkdir -p "$out"
    cargo run -q -p mpc-core --example record_take -- kits/basic "$out"
    just _term scripts/golden/crossrender.mts "{{termmpc}}" "$out" 3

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

# Regenerate fixtures/golden-fx (effects) from a term-mpc checkout (headless: no sink, no device)
golden-fx termmpc:
    #!/usr/bin/env bash
    set -euo pipefail
    s=/tmp/mpc-rs-golden-fx
    mkdir -p "$s"
    export TERM_MPC_TEST_SCRATCH="$s/scratch" TERM_MPC_STATE="$s/state" TERM_MPC_RECORD_DIR="$s/record"
    export TERM_MPC_PROJECTS_DIR="$s/projects" TERM_MPC_SAMPLES_DIR="$s/samples" TERM_MPC_CACHE_DIR="$s/cache"
    export XDG_CONFIG_HOME="$s/config" XDG_DATA_HOME="$s/data" TERM_MPC_AFPLAY=/usr/bin/true TERM_MPC_SINK=null
    node --experimental-strip-types scripts/golden-fx/golden-fx.mts "{{termmpc}}" fixtures/golden-fx
