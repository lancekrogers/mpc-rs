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

# Build mpc-rs and put it on your Android tablet (docs/android.md); name the tablet if you have several
[positional-arguments]
[unix]
android *args:
    @python3 -B crates/mpc-mobile/android/install.py "$@"

# Build mpc-rs and put it on your Android tablet (docs/android.md); name the tablet if you have several
[windows]
android *args:
    @python -B crates/mpc-mobile/android/install.py {{args}}

# Build mpc-rs and add it to the Start menu; run it again to update
[windows]
windows:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1

# Take mpc-rs off this PC; projects and settings stay
[windows]
remove-windows:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Remove
