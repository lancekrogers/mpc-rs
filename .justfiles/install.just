# Installing mpc-rs on a device of your own.

set working-directory := '..'
set windows-shell := ['powershell.exe', '-NoLogo', '-NoProfile', '-Command']

[private]
@default:
    just --list install

# Build mpc-rs and put it on your iPad, with your own Apple account (docs/ipad.md); name the iPad if you have several
[positional-arguments]
ipad *args:
    @python3 crates/mpc-mobile/ios/install.py "$@"

# Put the latest release on your Android tablet (docs/android.md); name the tablet if you have several; --build builds it here
[positional-arguments]
[unix]
android *args:
    @python3 -B crates/mpc-mobile/android/install.py "$@"

# Put the latest release on your Android tablet (docs/android.md); name the tablet if you have several; --build builds it here
[windows]
android *args:
    @python -B crates/mpc-mobile/android/install.py {{args}}

# Put the latest release in Applications; again to update; --build builds it here
[macos]
mac how="":
    @scripts/install.sh mac {{how}}

# Take mpc-rs off this Mac; projects and settings stay
[macos]
remove-mac:
    @scripts/install.sh mac --remove

# Put the latest release in the application menu; again to update; --build builds it here
[linux]
linux how="":
    @scripts/install.sh linux {{how}}

# Take mpc-rs off this computer; projects and settings stay
[linux]
remove-linux:
    @scripts/install.sh linux --remove

# Put the latest release in the Start menu; again to update; --build builds it here
[windows]
windows how="":
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 {{ if how == "--build" { "-Build" } else { how } }}

# Take mpc-rs off this PC; projects and settings stay
[windows]
remove-windows:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Remove
