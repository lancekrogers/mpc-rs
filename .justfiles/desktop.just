# Desktop entry and icons for Linux, under the XDG data folder (~/.local/share by default)

# Build a release, then write mpc-rs.desktop and the icons; the entry runs this checkout's binary.
# The menu and icon caches are refreshed with whichever of the system's tools are present.
install-desktop *args:
    #!/usr/bin/env bash
    set -euo pipefail
    data="${XDG_DATA_HOME:-$HOME/.local/share}"
    [ -n "$data" ] || { echo "no XDG data folder"; exit 1; }
    refresh() {
        if command -v update-desktop-database >/dev/null && [ -d "$data/applications" ]; then
            update-desktop-database "$data/applications" >/dev/null 2>&1 || true
        fi
        if command -v gtk-update-icon-cache >/dev/null && [ -d "$data/icons/hicolor" ]; then
            gtk-update-icon-cache -f -t "$data/icons/hicolor" >/dev/null 2>&1 || true
        fi
        if [ "${MPC_RS_DESKTOP_NO_SYCOCA:-}" != 1 ] && command -v kbuildsycoca6 >/dev/null; then
            kbuildsycoca6 >/dev/null 2>&1 || true
        fi
    }
    if [ "${MPC_RS_DESKTOP_SKIP_BUILD:-}" != 1 ]; then cargo build --release -p mpc-app; fi
    bin="${MPC_RS_DESKTOP_BIN:-$(pwd)/target/release/mpc-rs}"
    for s in 16 32 48 64 128 256 512; do
        d="$data/icons/hicolor/${s}x${s}/apps"
        mkdir -p "$d"
        cp "assets/icons/mpc-rs-$s.png" "$d/mpc-rs.png"
    done
    mkdir -p "$data/icons/hicolor/scalable/apps" "$data/applications"
    cp assets/mark.svg "$data/icons/hicolor/scalable/apps/mpc-rs.svg"
    exec_line="$bin"
    for a in {{args}}; do exec_line="$exec_line $a"; done
    printf '%s\n' \
        '[Desktop Entry]' \
        'Type=Application' \
        'Name=mpc-rs' \
        'Comment=Pad sampler with a touch interface' \
        "Exec=$exec_line" \
        'Icon=mpc-rs' \
        'StartupWMClass=mpc-rs' \
        'Terminal=false' \
        'Categories=AudioVideo;Audio;Music;' \
        > "$data/applications/mpc-rs.desktop"
    refresh
    echo "wrote $data/applications/mpc-rs.desktop and icons under $data/icons/hicolor"
    echo "restart mpc-rs (and reopen the application menu) to see the icon"

# Remove what install-desktop wrote, and nothing else
uninstall-desktop:
    #!/usr/bin/env bash
    set -euo pipefail
    data="${XDG_DATA_HOME:-$HOME/.local/share}"
    [ -n "$data" ] || { echo "no XDG data folder"; exit 1; }
    refresh() {
        if command -v update-desktop-database >/dev/null && [ -d "$data/applications" ]; then
            update-desktop-database "$data/applications" >/dev/null 2>&1 || true
        fi
        if command -v gtk-update-icon-cache >/dev/null && [ -d "$data/icons/hicolor" ]; then
            gtk-update-icon-cache -f -t "$data/icons/hicolor" >/dev/null 2>&1 || true
        fi
        if [ "${MPC_RS_DESKTOP_NO_SYCOCA:-}" != 1 ] && command -v kbuildsycoca6 >/dev/null; then
            kbuildsycoca6 >/dev/null 2>&1 || true
        fi
    }
    rm -f "$data/applications/mpc-rs.desktop" "$data/icons/hicolor/scalable/apps/mpc-rs.svg"
    for s in 16 32 48 64 128 256 512; do
        rm -f "$data/icons/hicolor/${s}x${s}/apps/mpc-rs.png"
    done
    refresh
    echo "removed mpc-rs.desktop and its icons from $data"

# Check the two recipes against a scratch data folder
desktop-check:
    #!/usr/bin/env bash
    set -euo pipefail
    scratch=/tmp/mpc-rs-desktop-check
    mkdir -p "$scratch"
    export XDG_DATA_HOME="$scratch" MPC_RS_DESKTOP_SKIP_BUILD=1 MPC_RS_DESKTOP_NO_SYCOCA=1
    just install-desktop --fullscreen > /dev/null
    grep -q '^Exec=.*/target/release/mpc-rs --fullscreen$' "$scratch/applications/mpc-rs.desktop"
    grep -q '^StartupWMClass=mpc-rs$' "$scratch/applications/mpc-rs.desktop"
    test -f "$scratch/icons/hicolor/512x512/apps/mpc-rs.png"
    just uninstall-desktop > /dev/null
    test ! -e "$scratch/applications/mpc-rs.desktop"
    test -z "$(find "$scratch" -type f ! -name mimeinfo.cache ! -name icon-theme.cache)"
    echo "ok    install-desktop and uninstall-desktop in $scratch"

# macOS: target/mpc-rs.icns from the committed PNGs, with the system's iconutil
icns:
    #!/usr/bin/env bash
    set -euo pipefail
    set_dir=target/mpc-rs.iconset
    mkdir -p "$set_dir"
    for s in 16 32 128 256; do
        cp "assets/icons/mpc-rs-$s.png" "$set_dir/icon_${s}x${s}.png"
        cp "assets/icons/mpc-rs-$((s * 2)).png" "$set_dir/icon_${s}x${s}@2x.png" 2>/dev/null || true
    done
    cp assets/icons/mpc-rs-512.png "$set_dir/icon_512x512.png"
    iconutil -c icns "$set_dir" -o target/mpc-rs.icns
    echo "wrote target/mpc-rs.icns"
