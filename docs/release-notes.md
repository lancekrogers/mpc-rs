mpc-rs is a pad sampler for touchscreens. Early: playable end to end.

| Your device | Download | Then |
| --- | --- | --- |
| Mac (macOS 11 or newer, Apple silicon or Intel) | `mpc-rs-macos.zip` | Open the zip and drag mpc-rs to Applications. macOS blocks the first start, because Apple has not checked the app: System Settings > Privacy & Security > Open Anyway |
| Windows 10 or 11 | `mpc-rs-windows.zip` | Extract it and open `mpc-rs.exe`. If Windows warns that it does not know the app: More info > Run anyway |
| Linux, Intel or AMD | `mpc-rs-linux-x86_64.tar.gz` | Extract it and run `mpc-rs/mpc-rs` |
| Linux, 64-bit ARM | `mpc-rs-linux-aarch64.tar.gz` | The same |
| Android tablet (Android 10 or newer, 64-bit ARM) | `mpc-rs-android.apk` | Open it on the tablet and allow your browser to install apps when it asks |
| iPad | none | Apple lets an iPad install only apps signed for it. With a Mac and a cable: [docs/ipad.md](https://github.com/lancekrogers/mpc-rs/blob/main/docs/ipad.md) |

Or, with [just](https://github.com/casey/just) and a clone of the repository, one command that
also updates it: `just install mac`, `windows`, `linux` or `android`.

The Android app has run only in emulators so far. If you have a real tablet, please open an
issue and say how it plays.

`SHA256SUMS` has the checksum of each file; `THIRD-PARTY.txt` the licences of what mpc-rs is built from.
