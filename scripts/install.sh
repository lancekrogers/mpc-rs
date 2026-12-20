#!/usr/bin/env bash
# Installs mpc-rs for `just install mac` and `just install linux`: the latest release, or with
# --build this checkout. --remove takes it off.
set -euo pipefail
cd "$(dirname "$0")/.."
from="${MPC_RS_DOWNLOADS:-https://github.com/lancekrogers/mpc-rs/releases/latest/download}"
system="$1"
how="${2:-}"
work="$(mktemp -d)"
trap 'rm -r -- "$work"' EXIT

stop() { printf '%s\n' "$@" >&2; exit 1; }

case "$(uname -s)" in
    Darwin) here=mac ;;
    Linux) here=linux ;;
    *) here=other ;;
esac
[ "$here" = "$system" ] || stop "This installs on the computer it runs on, and this one is not $system."
case "$how" in '' | --build | --remove) ;; *) stop "just install $system [--build]" ;; esac

# Puts the download, checked or just built, into $work.
get() {
    local file="$1" want got
    if [ "$how" = --build ]; then
        scripts/package.sh "$system"
        cp "target/dist/$file" "$work/"
        return
    fi
    echo "Downloading $file"
    curl -fL --progress-bar -o "$work/$file" "$from/$file" &&
        curl -fsSL -o "$work/SHA256SUMS" "$from/SHA256SUMS" ||
        stop "The download failed. To build it here instead: just install $system --build"
    want="$(awk -v f="$file" '$2 == f { print $1 }' "$work/SHA256SUMS")"
    got="$(openssl dgst -sha256 -r "$work/$file" | cut -d' ' -f1)"
    [ -n "$want" ] && [ "$want" = "$got" ] || stop "$file is not the file that was released; nothing was installed."
}

mac() {
    local apps=/Applications app
    [ -w "$apps" ] || apps="$HOME/Applications"
    app="$apps/mpc-rs.app"
    if pgrep -qf "^$app/Contents/MacOS/mpc-rs"; then stop "mpc-rs is open: quit it, then run this again."; fi
    if [ "$how" != --remove ]; then
        get mpc-rs-macos.zip
        ditto -x -k "$work/mpc-rs-macos.zip" "$work/new"
        codesign --verify --strict "$work/new/mpc-rs.app"
        mkdir -p "$apps"
    fi
    if [ -e "$app" ]; then mv "$app" "$work/old.app"; fi
    if [ "$how" = --remove ]; then
        echo "Removed. Your projects and settings are still in ~/Library/Application Support/mpc-rs."
        return
    fi
    mv "$work/new/mpc-rs.app" "$app"
    echo "mpc-rs is in $apps."
}

linux() {
    local bin="$HOME/.local/bin/mpc-rs" arch missing
    if [ "$how" = --remove ]; then
        rm -f "$bin"
        just uninstall-desktop
        echo "Removed. Your projects and settings are still in ~/.local/share/mpc-rs and ~/.config/mpc-rs."
        return
    fi
    arch="$(uname -m)"
    case "$arch" in x86_64 | aarch64) ;; *) [ "$how" = --build ] || stop "There is no download for $arch: just install linux --build" ;; esac
    get "mpc-rs-linux-$arch.tar.gz"
    tar -C "$work" -xzf "$work/mpc-rs-linux-$arch.tar.gz"
    missing="$(ldd "$work/mpc-rs/mpc-rs" 2>&1 | grep 'not found' || true)"
    [ -z "$missing" ] || stop "This system is missing something mpc-rs needs (the README lists the packages):" "$missing"
    install -D -m 755 "$work/mpc-rs/mpc-rs" "$bin"
    MPC_RS_DESKTOP_SKIP_BUILD=1 MPC_RS_DESKTOP_BIN="$bin" just install-desktop > /dev/null
    echo "mpc-rs is in the application menu, and at $bin."
}

"$system"
