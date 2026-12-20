#!/usr/bin/env just --justfile
# mpc-rs: pad sampler with a touch interface. Run `just` for the recipes.

set dotenv-load := false
set windows-shell := ['powershell.exe', '-NoLogo', '-NoProfile', '-Command']

[doc('Install on your tablet or PC: just install ipad, android or windows')]
mod install '.justfiles/install.just'

[doc('Checks: fmt, clippy, core without devices')]
mod check '.justfiles/check.just'

[doc('Song and export parity with term-mpc')]
mod song '.justfiles/song.just'

[doc('Latency benches: engine (no device), device and loopback (at the machine)')]
mod bench '.justfiles/bench.just'

[doc('The iPad app: simulator and device (docs/ipad.md)')]
mod ios '.justfiles/ios.just'

[doc('The Android app: checks, APK and log (docs/android.md)')]
mod android '.justfiles/android.just'

import '.justfiles/dev.just'
import '.justfiles/chop.just'
import '.justfiles/desktop.just'
import '.justfiles/media.just'

[private]
@default:
    just --list --unsorted
