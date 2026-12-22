<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="mpc-rs" width="360">
</picture>

<p><strong>A pad sampler in Rust with a touch front end. Sibling of term-mpc.</strong></p>

<p>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-DEA584?logo=rust&amp;logoColor=white" alt="Rust 1.95 or newer"></a>
  <a href="#install-and-build"><img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows%20%7C%20iPad%20%7C%20Android-555" alt="Platform: Linux, macOS, Windows, iPad and Android"></a>
  <a href="#status"><img src="https://img.shields.io/badge/status-early%3A%20playable-d29922" alt="Status: early, playable"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <a href="https://github.com/Obedience-Corp/festival"><img src="https://img.shields.io/badge/built%20with-Festival-7c3aed.svg" alt="Built with Festival"></a>
</p>

<p>
  <a href="#quick-start">Quick start</a> ·
  <a href="#first-beat">First beat</a> ·
  <a href="#features">Features</a> ·
  <a href="#controls">Controls</a> ·
  <a href="#install-and-build">Install</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="https://github.com/lancekrogers/term-mpc">term-mpc</a>
</p>

https://github.com/user-attachments/assets/2fd9102e-f979-4a04-b19e-76e09e5ec1b4

<sub>Players start muted: turn the sound on. Drawn off screen from a scripted session with the mouse.</sub>

</div>

## What it is

Sixteen pads, big enough for your fingers. Touch a pad and it plays,
louder the higher up the pad you land. Touch several at once and they all
sound.

mpc-rs is built in three parts. An audio core with no UI. A real-time audio
crate. An [egui](https://github.com/emilk/egui) app on top. It reads
[term-mpc](https://github.com/lancekrogers/term-mpc) projects, so a kit you
made there plays here. It is aimed at touchscreens first and, later,
dedicated hardware.

mpc-rs is an independent project, not affiliated with or endorsed by Akai.
"MPC" and "Akai" are their trademarks.

## Quick start

With Rust and [just](https://github.com/casey/just) installed (see
[Install and build](#install-and-build) for Linux packages), from a clone of
this repository:

```sh
rustup update stable
just run
```

The first launch makes the project `Basic Kit`. Tap a pad, then PLAY to hear sequence 1 and
STOP to stop. The blue line under the pads always says what to try next, and
MENU (top right, or `?`) lists every page.

## Learn

Nine short lessons, about two minutes each, teach the panel on a practice project: play the
pads and switch banks, record a first beat, fix it (undo, erase one pad, timing), record a
sound onto a pad, trim and chop it, pad settings, effects, a song, and save, reopen and
export. The first launch offers them once; after that they are at the top of MENU, or on
`ctrl+G`.

Each step says in one sentence what to do and why, outlines the control it needs and dims
the rest (still usable), and moves on when the app sees it done, after a line on what just
happened. A press the step did not ask for still works; the band says what it did and how
to get back. BACK, SKIP STEP and QUIT LESSON are always there, and quitting puts your own
project back exactly as it was. Lessons done are ticked in the list.

<img src="assets/media/learn/02-step.png" alt="Lesson 1, step 1: PAD 1 outlined in pink, the band beside the panel says Tap PAD 1" width="480">
<img src="assets/media/learn/04-wrong.png" alt="SEQ pressed by mistake: the band says what it did and to press SAMPLE to get back" width="480">

The ? at the end of the coach line (or `\`) is "What is this?": the next control you touch
is explained instead of used, in two lines, with the lesson that teaches it.

<img src="assets/media/learn/05-explain.png" alt="What is this? on PLAY: what it does, CONTINUE after SHIFT, and the lesson that teaches it" width="480">

The first lesson and "What is this?", with sound:

https://github.com/user-attachments/assets/e81516ae-27e1-4354-90ba-06f0b261a180

## Status

Early. Playable end to end from the panel, which opens by default: pads in
eight banks, the transport, every mode and screen of the device's guide that
has an engine behind it, sampling, chop, effects, song and export. It has been
used on an iPad and a Windows PC and works on both. The Android app has run
only in emulators. The automated tests use a silent audio backend, and the
effects have not been checked by ear one by one.

What works, what has never run on a real device and what MIDI sync does:
[docs/status.md](docs/status.md). [PARITY.md](PARITY.md) gives every row of
the guide a status.

## First beat

A plain launch opens the last project; the very first one makes `Basic Kit`,
which has four sequences to play. The blue line under the pads (the coach
line) always says the next step, and MENU (top right, or `?`) lists every page
with the buttons that reach it: one tap on an entry goes there, CLOSE, MENU,
B1 or Esc closes it.

1. Tap pads to hear them. PLAY plays sequence 1; STOP stops.

   <img src="assets/media/first-beat/01-tap-pads.png" alt="Pad 1 lit after a tap, the display showing its kick sample" width="480">
2. Press SEQ. Lit pads hold sequences; tap a dim one (PAD 9) for an empty one.

   <img src="assets/media/first-beat/02-seq.png" alt="Sequence Mode: the pads show SEQ 1 to SEQ 16" width="480">
3. Turn K1 for the length in bars. B3 turns Rec Quantize on or off. SHIFT +
   PAD 4 turns the one-bar count-in on.

   <img src="assets/media/first-beat/03-length.png" alt="K1 LENGTH turned to 2 bars" width="480">
4. Press SEQ REC. It flashes: armed, not recording yet. The pads play samples
   now.

   <img src="assets/media/first-beat/04-armed.png" alt="REC ARMED in the transport, SEQ REC lit" width="480">
5. Press PLAY. COUNT-IN flashes for a bar, then SEQ REC stays lit while you
   record. Tap pads. At the end of the loop it keeps recording on top
   (overdub).

   <img src="assets/media/first-beat/05-recording.png" alt="RECORDING, with the first notes on the sequence grid" width="480">
6. Press SEQ REC to stop recording and keep playing, or STOP to stop both.

   <img src="assets/media/first-beat/06-playing.png" alt="PLAYING with the recorded notes on the grid" width="480">
7. A wrong note: SHIFT + − undoes the take. To remove one pad's notes, press
   SAMPLE, PLAY, then tap ERASE (or hold it) and hold that pad for a loop.
   To erase a pad's sample, STOP, tap ERASE, then tap the pad; in SEQ the
   pad's sequence is erased. The coach line offers "tap here to undo".
   Each undo and redo names what it did and where it is in the history,
   for example `undid: erase pad A03 (2 of 7)`; MENU > Fix a mistake shows the
   next undo and redo.

   <img src="assets/media/first-beat/07-undo.png" alt="The status line reads undid: recording into SEQ 1 (3 of 3)" width="480">
8. Mute parts as the beat plays: while SEQ REC records, tap MUTE and then
   pads; each mute and unmute is recorded and plays back every loop. ERASE +
   MUTE erases the recorded mutes.

   <img src="assets/media/first-beat/08-mute.png" alt="Pad 2 muted in red while recording" width="480">
9. Record a sound of your own: SAMPLE REC, tap a pad, make the sound, tap the
   pad again (or STOP). SAMPLE REC flashes while it waits for sound over the
   threshold (K3) and stays lit while it records.

   <img src="assets/media/first-beat/09-sample-record.png" alt="Sample Record waiting: Tap pad to record" width="480">

Everything saves on its own a couple of seconds after a change.

The whole walk, with sound:

https://github.com/user-attachments/assets/a2426b19-c23a-4e32-9b04-95e9dec230d3

## Features

Each clip is a scripted session drawn off screen, with sound.

<table>
<tr>
<td width="50%" valign="top">

https://github.com/user-attachments/assets/58ef9bbd-359e-491b-b137-892c7e37e075

<b>Pads</b>: 16 pads in banks A-H, each finger its own pad.</td>
<td width="50%" valign="top">

https://github.com/user-attachments/assets/c980af43-ec74-4eb5-9e35-441b52ea7242

<b>Sample record</b>: SAMPLE REC, tap a pad, make the sound.</td>
</tr>
<tr>
<td valign="top">

https://github.com/user-attachments/assets/3320a12c-65ea-4693-915e-8f2b69c66420

<b>Chop</b>: regions of a sample onto pads.</td>
<td valign="top">

https://github.com/user-attachments/assets/41fcd2b0-c55c-4524-937b-83cf2c4b94fc

<b>Sequences</b>: tap a pad to queue the next one.</td>
</tr>
<tr>
<td valign="top">

https://github.com/user-attachments/assets/9926777c-b214-4341-9fdf-28412c7c646c

<b>Effects</b>: Pad FX held or latched, Knob FX on chosen pads.</td>
<td valign="top">

https://github.com/user-attachments/assets/066f0c84-7ab5-419b-84b8-b2e5ad2b0d41

<b>Song</b>: chain sequences, PLAY runs them in order.</td>
</tr>
<tr>
<td valign="top">

https://github.com/user-attachments/assets/1fa44fcd-a982-4a41-97ca-4b9d9010e849

<b>Export</b>: songs to 24-bit WAV. The sound is the exported file.</td>
<td valign="top"><b>And</b>: Step Edit, Time Correct, Flex Beat, the compressor, Resample,
Input Config, term-mpc projects, MIDI in and out with clock. The full list is in
<a href="docs/status.md">docs/status.md</a>; the guide's workflows walked press by press are
in <a href="WORKFLOW.md">WORKFLOW.md</a>.</td>
</tr>
</table>

## Controls

The red name under a control is its SHIFT function: hold SHIFT, or tap it once
(it latches for the next control), then use the control.

| To | Touch | Mouse | Keys | MIDI |
| --- | --- | --- | --- | --- |
| Play a pad | tap it; several fingers play several pads | click it | the 4x4 block below, velocity 100 | notes from 36 (`--midi-note`), `--midi PORT` |
| Set how hard | Settings > Touch Velocity: FULL, POSITION or PRESSURE | as touch (FULL or POSITION) | fixed | `--midi-velocity linear\|soft\|hard\|full`; aftertouch is pad pressure |
| SHIFT function | hold SHIFT, or tap it, then the control | tap SHIFT, then the control | `tab`, or the key with shift | |
| Turn K1-K3 | drag up or down | drag, or the wheel over it | `y`/`h`, `u`/`j`, `i`/`k` | CC 70, 71, 72 |
| Move the fader | touch or drag along it | click or drag, or the wheel | `o` / `l` | CC 7 |
| MAIN VOLUME | drag the VOL knob | drag, or the wheel | `]` / `[` | |
| ENCODER | tap to push, drag to turn | click to push, drag or wheel to turn | `enter`; `left` / `right` | |
| B1-B3 under the display | tap | click | `7` `8` `9` | |
| PLAY, STOP, SEQ REC | tap | click | `p`, `.`, `f10`; `space` plays or stops | clock in and out (MIDI Config) |
| Modes | tap SAMPLE, SEQ, PAD FX, KNOB FX | click | `f1` to `f4` | |
| Undo / redo | SHIFT + − / + | same | `ctrl+z` / `ctrl+y` | |
| Lists | tap a row, drag to scroll | wheel over the display | `up` / `down`, `left` / `right` | |
| Menu, back, save, quit | MENU | MENU | `?`, `escape`, `ctrl+s`, `ctrl+q` | |

Every key and how each list moves: [docs/lists.md](docs/lists.md) and the simple
grid's keys in [docs/running.md](docs/running.md).

### The pads

```
keyboard        pads
1 2 3 4         13 14 15 16
q w e r          9 10 11 12
a s d f          5  6  7  8
z x c v          1  2  3  4
```

Same layout as term-mpc. Keys play at a fixed velocity of 100. With
`shift`, `ctrl` or `cmd` held a key does not play a pad.

## Install and build

**Download it** from the [latest release](https://github.com/lancekrogers/mpc-rs/releases/latest):
macOS, Windows, Linux and Android. The table there says what to do with each file.

**Or with one command**, from a clone of this repository with [just](https://github.com/casey/just).
Run it again to update; your projects stay.

| Device | Command | Needs |
| --- | --- | --- |
| Mac | `just install mac` | nothing else |
| Windows 10 or 11 | `just install windows` | nothing else |
| Linux (x86_64, aarch64) | `just install linux` | the run-time libraries below |
| Android tablet | `just install android` | Python 3, `adb`, and a cable: [docs/android.md](docs/android.md) |
| iPad | `just install ipad` | a Mac with Xcode, as it is built and signed for your iPad: [docs/ipad.md](docs/ipad.md) |

`--build` after the first four builds this checkout instead of downloading the release.
`just install remove-mac`, `remove-windows` and `remove-linux` take it off again.

### Build it yourself

You need Rust 1.95 or newer (`rustup update stable` if yours is older) and just.

**macOS:** the Xcode command line tools and Rust. Nothing else.

**Arch Linux:**

```sh
sudo pacman -S --needed base-devel rustup just pkgconf alsa-lib \
  wayland libxkbcommon mesa libx11 libxcursor libxrandr libxi
rustup default stable && rustup update stable
```

`alsa-lib` and `pkgconf` are needed to build. The rest load at run time:
`wayland`, `libxkbcommon` and `mesa` for a Wayland window, the X11 libraries
for X11. On a PipeWire desktop, sound goes through `pipewire-alsa`.

**Windows 10 or 11:** Rust with the C++ build tools its installer offers, and
`winget install Casey.Just`. The recipes other than `run`, `test` and `install` are for macOS
and Linux.

**Tablets:** [docs/ipad.md](docs/ipad.md) and [docs/android.md](docs/android.md).

Then, from a clone of this repository:

```sh
just run                    # the full panel, on the project open last time
just run --project DIR      # open a term-mpc project folder; edits are saved into it
just run --no-project       # the bundled kit; nothing is written anywhere
just run --project DIR --read-only   # open it without writing anything
just run --kit DIR          # play another kit (not saved)
just run --simple           # the simple pad grid with a transport bar
just probe                  # the simple pad grid with the touch probe readout
just run --panel-demo       # the panel over a demo model: no engine, no sound
just run --help             # every flag
just test                   # tests; no window, no sound
just check all              # fmt, clippy, tests
```

Every flag, direct touch, the touch log, MIDI and sampling: [docs/running.md](docs/running.md).
Where projects and settings live: [docs/files.md](docs/files.md).

### Desktop entry and icon

On Linux, `just install-desktop` builds a release and adds an mpc-rs entry,
with its icon, to the application menu; arguments after it go into the entry,
for example `just install-desktop --fullscreen`. Without `--project` the
entry opens the last project, as `just run` does. The entry runs this
checkout's binary. `just uninstall-desktop` removes exactly what it
wrote. Both use `$XDG_DATA_HOME` (`~/.local/share` when unset), then refresh
the menu and icon caches with `update-desktop-database`,
`gtk-update-icon-cache` and `kbuildsycoca6` where installed; an old icon
cache otherwise leaves the icon blank on KDE. Restart the app after
installing to see the icon on its window.

On macOS the window and Dock show the icon while the app runs. To have it in
Finder too, use `just install mac`; or `just icns` writes `target/mpc-rs.icns` with the system's
`iconutil`; use it in an app bundle or paste it onto the binary in Finder's
Get Info window.

## Troubleshooting

**No sound.** A hit that cannot sound says why on the status line, once per cause:

- `no audio device: pads make no sound`, or `the audio output stopped`: restart the app
  or check the output.
- `pad A01 is empty`: SAMPLE REC or SAMPLE SELECT puts a sound on it.
- `pad A01 is muted`: MUTE, then the pad, unmutes it.
- `MAIN VOLUME is all the way down` or `KIT VOLUME is off`: turn the VOL knob up, or
  SHIFT + K2 on the MIX page (B1) for KIT VOL.
- A sample that is not found is named on screen and its pads stay silent; see the sample
  paths in [docs/running.md](docs/running.md).

**Touch pads silent.**

- On Linux the app reads the touchscreen itself and needs your user in the `input` group
  (`sudo usermod -aG input $USER`, then log in again).
- While the status line says `touch: calibrating 2/4`, tap four pads one at a time, not in
  a line; until then the window's own touch plays, two fingers at most.
- `touch: window only` or `touch: direct lost`: the touchscreen cannot be read or went
  away. `--touch direct` says why on the terminal.
- Touches outside the window, or while another window has focus, play nothing.
- A big list over the pads (SAMPLE SELECT, Settings and the other long lists) stops the
  pads under it, and the coach line says so. PADS moves it off; Settings > Big Lists turns
  it off.
- `--touch-log FILE` writes a line per contact with where it landed and why it was ignored.
  Details: [docs/running.md](docs/running.md).

**Nothing recorded.**

- SEQ REC flashing means armed, not recording: press PLAY. With the count-in on,
  COUNT-IN flashes for a bar first.
- SAMPLE REC flashing means it waits for sound over the threshold (K3). Lower K3, or check
  the input on Input Config (SHIFT + SAMPLE) or with `--input list`.
- `Sampling is off: no input device could be used`: pick an input in Settings or with
  `--input`.
- `read-only` or `not saved: no project folder` on the status line: `--read-only` and
  `--no-project` write nothing; takes stay in memory.

**Blank icon on KDE.** An old icon cache leaves the menu icon blank. `just install-desktop`
refreshes it with `kbuildsycoca6` where installed; run it again (or `kbuildsycoca6`), then
restart the app and reopen the application menu.

## More

- [WORKFLOW.md](WORKFLOW.md): the guide's workflows and a new user's tasks, walked press by
  press.
- [PARITY.md](PARITY.md): every row of the guide with its status.
- [docs/pi-bench.md](docs/pi-bench.md): latency benches and the Raspberry Pi setup.
- [docs/status.md](docs/status.md), [docs/files.md](docs/files.md),
  [docs/lists.md](docs/lists.md), [docs/running.md](docs/running.md), [docs/ipad.md](docs/ipad.md),
  [docs/android.md](docs/android.md) and
  [docs/development.md](docs/development.md) (fixtures, parity checks and `just media`).

## Workspace

| Crate | What it does |
| --- | --- |
| `mpc-core` | Samples, kits, the voice mixer, the sequencer, effects, song export and the term-mpc project file. No UI, no audio device, no threads. Renders offline for tests. |
| `mpc-audio` | Real-time output with cpal, fed from the UI through a lock-free queue and applied between 256-frame blocks as in term-mpc. MIDI and sample input. A null backend for tests. |
| `mpc-app` | The egui pad window. The binary is `mpc-rs`. |
| `mpc-mobile` | The same panel as an iPad and Android app: their start, sound, file picker and share sheet. |

## License

Copyright (C) 2026 lancekrogers. mpc-rs is free software under the [GNU General Public
License, version 3](LICENSE): use it, change it and share it, and if you distribute your
version, share its source under the same license. It comes with no warranty.

The sounds in `kits/` are the exception. They were synthesized for term-mpc and are dedicated to the
public domain under [CC0 1.0](LICENSES/CC0-1.0.txt), so use them in any music. What you make
with mpc-rs is yours.
