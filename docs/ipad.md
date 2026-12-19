# mpc-rs on an iPad

The `crates/mpc-mobile` crate is the same panel and engine as the desktop app, built as an
iPad app. It needs iPadOS 17 or newer and is not in the App Store: you build it on a Mac
and install it on your own iPad.

<img src="media/ipad.png" alt="The panel upright on a 13-inch iPad, and the Files picker open over it to import audio" width="720">

## Build and install

You need Xcode, [xcodegen](https://github.com/yonaskolb/XcodeGen), Rust's iOS targets and an
Apple account signed in to Xcode (Settings > Accounts):

```sh
brew install xcodegen
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
```

Connect the iPad, trust the Mac, turn on Developer Mode (Settings > Privacy & Security) and:

```sh
xcrun devicectl list devices          # the iPad's name or identifier
MPC_IOS_TEAM=ABCDE12345 MPC_IOS_BUNDLE=com.yourname.mpc-rs just ios device-run "My iPad"
```

The team id is the ten characters under Membership on developer.apple.com. The bundle id is
any name of your own; keep the same one, since a different one is a different app with its
own projects. Neither is written into the repository. With a free Apple account the app
stops opening after seven days; run the command again, and your projects stay.

In a simulator, with no account:

```sh
just ios sim-run                      # or: just ios sim-run "iPad mini (A17 Pro)"
just ios sim-shot shot.png
```

## What is different from a computer

- **Sound** plays through the speaker, headphones, Bluetooth or a USB interface, also with
  the iPad silenced. While a sequence plays or a take is recorded it goes on with the app in
  the background or the screen locked; otherwise the sound output stops there.
- **Sampling** uses the microphone or the interface that is plugged in. The first SAMPLE REC
  asks for permission: allow it, then press again.
- **Files** are in the Files app under On My iPad > mpc-rs > mpc-rs: `projects/`, each with
  its `samples/` and `recordings/`. Copy a project folder in or out there.
- **Import** audio with MENU > Import audio from Files, or SHIFT+B3 in SAMPLE SELECT. The
  files are copied into the open folder of `samples/`.
- **Exporting a song** opens the share sheet. MENU > Share the last exported song opens it
  again.
- **MIDI**: the first controller plugged in plays the pads; nothing to choose. MIDI Port USB
  in MIDI Config makes mpc-rs a port other apps on the iPad can use instead, from the next
  start.
- **Saving** also happens each time the app leaves the screen, as iPadOS may end it there.
- Both orientations work. There is no quit, and no key names beside the controls.

## Working on it

`just ios check` lints for the device and the simulator, `just ios sim-build` and
`just ios device-build` build without signing, and `just test` covers the tablet's layout,
files and saving on the computer. A simulator cannot be tapped from a script, so there
`xcrun simctl launch <udid> org.example.mpc-rs --sheet import` shows the file picker, and
`--sheet <file>` the share sheet for a file in the app's Documents.

`ios/main.m` calls `mpc_start` in `src/ios.rs`, which opens `mpc_app::tablet`. The Xcode
project is written from `ios/project.yml`; do not edit it. iOS draws with Metal through wgpu,
as eframe's OpenGL has no iOS side.

[Back to the README](../README.md)
