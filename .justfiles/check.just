# Quality gates. `just check all` before a commit.

# fmt, clippy and tests; per-user folders point at scratch
all: fmt clippy
    MPC_RS_CONFIG_DIR=/tmp/mpc-rs-test/config MPC_RS_DATA_DIR=/tmp/mpc-rs-test/data XDG_CONFIG_HOME=/tmp/mpc-rs-test/xdg-config XDG_DATA_HOME=/tmp/mpc-rs-test/xdg-data cargo test --workspace

# Formatting
fmt:
    cargo fmt --all --check

# Lints, warnings are errors
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# The core builds for a target with no audio, windows or threads
core-portable:
    cargo check -p mpc-core --target wasm32-unknown-unknown
