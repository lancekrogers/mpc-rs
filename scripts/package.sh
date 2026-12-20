#!/usr/bin/env bash
# Makes this system's release download in target/dist: package.sh mac|linux
set -euo pipefail
cd "$(dirname "$0")/.."
dist=target/dist
work="$(mktemp -d)"
trap 'rm -r -- "$work"' EXIT
mkdir -p "$dist"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

mac() {
    export MACOSX_DEPLOYMENT_TARGET=11.0
    local arch app="$work/mpc-rs.app" set_dir="$work/mpc-rs.iconset"
    for arch in aarch64 x86_64; do
        cargo build --release --locked -p mpc-app --target "$arch-apple-darwin"
    done
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$set_dir"
    lipo -create -output "$app/Contents/MacOS/mpc-rs" \
        target/{aarch64,x86_64}-apple-darwin/release/mpc-rs
    for s in 16 32 128 256; do
        cp "assets/icons/mpc-rs-$s.png" "$set_dir/icon_${s}x${s}.png"
        cp "assets/icons/mpc-rs-$((s * 2)).png" "$set_dir/icon_${s}x${s}@2x.png"
    done
    cp assets/icons/mpc-rs-512.png "$set_dir/icon_512x512.png"
    iconutil -c icns "$set_dir" -o "$app/Contents/Resources/mpc-rs.icns"
    cp LICENSE "$app/Contents/Resources/LICENSE.txt"
    python3 scripts/licences.py "$app/Contents/Resources/THIRD-PARTY.txt"
    sed "s/VERSION/$version/" scripts/Info.plist > "$app/Contents/Info.plist"
    plutil -lint -s "$app/Contents/Info.plist"
    codesign --force --sign - "$app"
    ditto -c -k --norsrc --noextattr --noacl --keepParent "$app" "$dist/mpc-rs-macos.zip"
    echo "$dist/mpc-rs-macos.zip"
}

linux() {
    local dir="$work/mpc-rs" out
    out="$dist/mpc-rs-linux-$(uname -m).tar.gz"
    cargo build --release --locked -p mpc-app
    mkdir -p "$dir"
    cp target/release/mpc-rs "$dir/"
    strip "$dir/mpc-rs"
    cp assets/icons/mpc-rs-512.png "$dir/mpc-rs.png"
    cp LICENSE "$dir/LICENSE.txt"
    python3 scripts/licences.py "$dir/THIRD-PARTY.txt"
    tar -C "$work" -czf "$out" mpc-rs
    echo "$out"
}

case "${1:-}" in
    mac | linux) "$1" ;;
    *) echo "package.sh mac|linux" >&2; exit 2 ;;
esac
