<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="mpc-rs" width="360">
</picture>

<p><strong>A pad sampler in Rust with a touch front end. Sibling of term-mpc.</strong></p>

<p>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-DEA584?logo=rust&amp;logoColor=white" alt="Rust 1.95 or newer"></a>
  <a href="#install-and-run"><img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-555" alt="Platform: Linux, macOS and Windows"></a>
  <a href="#status"><img src="https://img.shields.io/badge/status-early%3A%20sequencer-d29922" alt="Status: early, sequencer"></a>
  <a href="https://github.com/Obedience-Corp/festival"><img src="https://img.shields.io/badge/built%20with-Festival-7c3aed.svg" alt="Built with Festival"></a>
</p>

<p>
  <a href="#status">Status</a> ·
  <a href="#install-and-run">Install</a> ·
  <a href="#the-pads">Pads</a> ·
  <a href="#workspace">Workspace</a> ·
  <a href="https://github.com/lancekrogers/term-mpc">term-mpc</a>
</p>

</div>

Sixteen pads, big enough for your fingers. Touch a pad and it plays,
louder the higher up the pad you land. Touch several at once and they all
sound.

mpc-rs is built in three parts. An audio core with no UI. A real-time audio
crate. An [egui](https://github.com/emilk/egui) app on top. It reads
[term-mpc](https://github.com/lancekrogers/term-mpc) projects, so a kit you
made there plays here. It is aimed at touchscreens first and, later,
dedicated hardware.

## Status

Early: a pad grid that plays a kit the way term-mpc does, opens and saves
term-mpc projects, records and plays sequences, and runs term-mpc's effects.
Song, sampling, chop and MIDI work in the engine; most have no screen yet.

What the code does today:

- A 4x4 pad grid, pad 1 at the bottom left.
- Multi-touch: each finger plays its own pad.
- Velocity from touch height: the top of a pad is loudest.
- Mouse and keyboard play the same pads.
- A bundled drum kit, or your own with `--kit`.
- Every term-mpc pad parameter: start, end, loop, reverse, one shot or
  note on, level, pan, envelopes, velocity sensitivity, tune, offset,
  filters with their envelope, warp, mono/poly, mute groups and pad link.
  They are set in the project; there is no editing screen yet.
- Playback matches term-mpc sample for sample: `fixtures/golden` holds
  term-mpc renders that the tests compare against.
- Opens and saves term-mpc projects (`--project DIR`): all eight banks,
  128 sequences, song and settings. term-mpc reads back what mpc-rs saves,
  and what mpc-rs does not use yet is kept as it was.
- Sequences record and play as in term-mpc: tempo, bars, time signature,
  swing, Rec Quantize, SEQ REC armed then PLAY, overdub, count-in,
  metronome, ERASE held while playing, undo of a take, sequence select,
  Note On lengths and automation playback. Timing comes from the audio
  clock, less the output latency the device reports. `fixtures/sessions`
  holds scripted term-mpc sessions (audio, recorded notes, transport) that
  the tests replay; they match sample for sample.
- Chop: a pad's slices from the project play as their own slices; Full
  Level and 16 Levels follow the project. Slice playback and the sample
  edits behind chop match term-mpc (`fixtures/golden-chop`).
- Effects: Knob FX (28 types), Pad FX, Flex Beat and the bus compressor,
  set from the project and saved back with it. They match term-mpc's
  renders (`fixtures/golden-fx`). There are no effect controls yet.
- Song and export: songs play and export to 24-bit WAV byte for byte as
  term-mpc does, effects included (`fixtures/golden-song`). Resample
  renders a sequence onto a pad. No song screen yet.
- Sampling: `--input` picks the input; a finished take is written to the
  project's `samples/` and plays from its pad at once. Nothing in the
  window starts sampling yet.
- MIDI input plays pads (`--midi`), and its hits record into sequences.
- New or changed samples reach the running engine without reopening the
  project.

What has been checked: the tests pass on macOS. On a Linux touchscreen
laptop the tests passed before song and the live engine changes; earlier
builds ran there
(after updating Rust to 1.95). Two fingers on two pads at once work there
through the window. A third finger did not: KDE Plasma's compositor keeps
three-finger touchscreen gestures for itself and cancels every touch the
window has. On Linux the app now also reads the touchscreen directly (see
below); that it plays three and four fingers has not been tried on the
laptop yet. Sound feels immediate; latency has not been measured. Not
tried on a device yet: the sequencer and its transport bar, MIDI from a
real controller, sampling from a real input, effects, and the panel.
Windows has not been built. The tests run without a window or an audio
device.

What is not built yet: screens for song, sampling, chop and effects; Note
Repeat and Time Correct controls (the engine has them). Only bank A is on
the grid. `--panel` shows the full panel over a demo; it does not play the
engine yet.

The plan, in order:

1. Touch probe and pads
2. Playback parity with term-mpc
3. Project format
4. Sequence record and playback
5. Song and WAV export
6. Sampling, chop, effects
7. MIDI input
8. Full panel and lessons

## Install and run

You need Rust 1.95 or newer (`rustup update stable` if yours is older) and [just](https://github.com/casey/just).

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

**Direct touch (Linux).** A compositor may take touches away from a window,
as KDE Plasma does when a third finger lands. So on Linux the app also reads
the touchscreen from `/dev/input` itself, which needs your user in the
`input` group (`sudo usermod -aG input $USER`, then log in again). It never
grabs the device; the desktop keeps working as before.

The app cannot ask Wayland where its window is, so it learns how the screen
maps onto the window from your first taps: tap four pads one at a time, not
in a line, and the probe's `CALIB` row changes from `uncalibrated` to
`calibrated` with the error in pixels. Until then the window's own touch
plays the pads. After a resize it learns again. Touches outside the window,
or while another window has focus, play nothing; the tap that focuses the
window does not play either.

- `--touch auto` (default): direct when a touchscreen can be read, else window
- `--touch direct`: the same, but says on the terminal why it could not
- `--touch window`: window touch only
- `--touch-device /dev/input/eventN`: which touchscreen, if there are several

Then, from a clone of this repository:

```sh
just probe            # pad grid with the touch probe readout
just run              # pad grid only
just run --project DIR  # open a term-mpc project folder, SAVE writes it back
just run --kit DIR    # play another kit (not saved)
just run --help       # all flags (--buffer, --fullscreen, --touch, --midi, --input)
just run --panel      # the full panel over a demo, not the engine
just test             # tests; no window, no sound
just check all        # fmt, clippy, tests
```

The probe readout shows active touches, the most seen at once, and the last
touch (id, position, pad, velocity). It also says whether input came as touch,
mouse or key, and names the audio device, rate and buffer. `PATH` says
which touch path plays the pads (window or direct, and the device), `CALIB`
the calibration state and how many touches the compositor cancelled.

`--project DIR` opens `DIR/project.json`, the same file term-mpc keeps in
its projects folder. SAVE (or `ctrl+s`) writes it back in place, all at
once: a temp file, then a rename. A folder without a project starts from
the bundled kit and gets its samples on the first save. A project that
term-mpc has open (it leaves a `.term-mpc.lock` in the folder) is played
but not saved; quit term-mpc first.

Sample paths follow term-mpc: `./x` is inside the project folder; other
relative paths are term-mpc's own folder, looked for above the project, then
in the project's `samples/`. A sample that is not found is named on screen
and its pads stay silent.

The transport bar plays and records. Each control also has term-mpc's key:

| Control | Keys |
| --- | --- |
| PLAY / STOP | `space` (`shift+space` continues) · `p` play from the start · `P` continue |
| STOP | `.` (twice quickly: all sound off) |
| REC (SEQ REC) | `F10` or `ctrl+r`; stopped it arms, playing it punches in or out · `shift+F10` Recall |
| ERASE | hold `backspace` (or the button) and a pad: while playing, the pad's notes go as the playhead passes; armed, all of them |
| UNDO / REDO | `ctrl+z` or `_` / `ctrl+y` or `+` |
| SEQ − / + | `-` / `=`; while playing the next sequence starts at the end of this one |
| BPM − / + | buttons; 30 to 300 BPM |
| TAP | `t`: tap tempo, the average of the taps in the last 4 s |
| METRO | `T`: off, on, record only |
| COUNT | `V` (shift + pad 4, as in term-mpc): count-in, one bar |
| SAVE | `ctrl+s` |

The banner above the bar shows the state in words and colour: ARMED
(yellow), COUNT-IN (orange), RECORDING (red), PLAYING, STOPPED. Hits the
engine could not record are counted on the line under the bar. On a
narrow screen the bar wraps to two or three rows.

**MIDI.** `--midi <port>` plays pads from a MIDI input: a port name, part
of one, or an index; `--midi list` prints the ports. `--midi-channel 1-16`
(default all), `--midi-note <n>` the note of pad 1 (default 36, pads 2-16
follow), `--midi-velocity linear|soft|hard|full`. MIDI hits play and record
but do not take part in ERASE. The probe shows a `MIDI` line.

**Sampling.** `--input <name|default|index>` chooses the input to sample
from; `--input list` prints them. The device is opened only when sampling
starts, and a missing one is never swapped for another. Takes are 44.1 kHz
24-bit WAVs in the project's `samples/`, saved into the project on SAVE.

`--kit DIR` takes a folder with a term-mpc `project.json`, or a folder of
`.wav` files on pads 1 to 16 in name order. It is not saved.

`just golden ../term-mpc` regenerates the golden renders and the project
fixtures from a term-mpc checkout. It runs term-mpc's code headless with
Node (tested with 24 and 26). `just roundtrip ../term-mpc` saves every
project fixture from mpc-rs and checks that term-mpc reads it back the same.
`just crossrender ../term-mpc` records a take in mpc-rs, saves it, and
checks that term-mpc renders the saved project the same. Session fixtures
store audio as runs of zeros and samples (`[zeros u32][n u32][n stereo
f32]`). `just golden-chop`, `just golden-fx` and `just song golden` (each
with `../term-mpc`) regenerate the chop, effects and song fixtures; `just
song demos ../term-mpc` exports term-mpc's demo songs and compares the
WAVs byte for byte.

## The pads

```
keyboard        pads
1 2 3 4         13 14 15 16
q w e r          9 10 11 12
a s d f          5  6  7  8
z x c v          1  2  3  4
```

Same layout as term-mpc. Keys play at a fixed velocity of 100. With
`shift`, `ctrl` or `cmd` held a key does not play a pad.

## Workspace

| Crate | What it does |
| --- | --- |
| `mpc-core` | Samples, kits, the voice mixer, the sequencer, effects, song export and the term-mpc project file. No UI, no audio device, no threads. Renders offline for tests. |
| `mpc-audio` | Real-time output with cpal, fed from the UI through a lock-free queue and applied between 256-frame blocks as in term-mpc. MIDI and sample input. A null backend for tests. |
| `mpc-app` | The egui pad window. The binary is `mpc-rs`. |
