# Latency benches (docs/pi-bench.md). `engine` and `alloc` open no device. `device`,
# `device-sweep` and `loopback` open real devices and need --i-am-at-the-machine from you.

set working-directory := '..'

# Time the audio callback under a dense session, no device (flags: just bench engine --help)
[positional-arguments]
engine *args:
    cargo run --release -q -p mpc-app -- bench engine "$@"

# Both rates, every block size, 30 s each; tables into DIR (default bench-results)
engine-sweep dir='bench-results':
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{dir}}"
    cargo build --release -q -p mpc-app
    for rate in 48000 44100; do
        target/release/mpc-rs bench engine --rate "$rate" --seconds 30 | tee "{{dir}}/engine-$rate.txt"
    done

# Check the timed callbacks make no allocation (a test build with a counting allocator, no device)
alloc:
    cargo test --release -q -p mpc-audio --test bench

# List output devices and their ids (opens nothing, but asks for the guard like the rest)
[positional-arguments]
list *args:
    cargo run --release -q -p mpc-app -- bench device --list "$@"

# Run the session silently through an output device (pass --i-am-at-the-machine)
[positional-arguments]
device *args:
    cargo run --release -q -p mpc-app -- bench device "$@"

# The device bench at 64, 128, 256 and 512 frames, SECONDS each; JSON into bench-results
[positional-arguments]
device-sweep seconds *args:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p bench-results
    cargo build --release -q -p mpc-app
    shift
    for block in 64 128 256 512; do
        out="bench-results/device-$block.json"
        target/release/mpc-rs bench device --block "$block" --seconds "{{seconds}}" --json "$@" > "$out" \
            && echo "wrote $out" || echo "block $block failed (see above)"
    done

# Click round trip from an output to an input through a cable; MAKES SOUND (pass --i-am-at-the-machine)
[positional-arguments]
loopback *args:
    cargo run --release -q -p mpc-app -- bench loopback "$@"
