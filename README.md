<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="mpc-rs" width="360">
</picture>

<p><strong>A pad sampler in Rust with a touch front end. Sibling of term-mpc.</strong></p>

<p>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-DEA584?logo=rust&amp;logoColor=white" alt="Rust 1.95 or newer"></a>
  <a href="#install-and-run"><img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-555" alt="Platform: Linux, macOS and Windows"></a>
  <a href="#status"><img src="https://img.shields.io/badge/status-early%3A%20playable-d29922" alt="Status: early, playable"></a>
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

Early, but playable end to end from the panel: pads in eight banks, the
transport, every mode and screen of the device's guide that has an engine
behind it, sampling, chop, effects, song and export. The panel window opens by
default; nothing has been tried on a device or checked by ear yet.

What the code does today:

- The full panel: 16 pads, banks A-H, K1-K3, the fader, the ENCODER, B1-B3,
  -/+, the transport and the mode buttons, over a graphical display. SHIFT,
  PAD BANK, MUTE, NOTE REPEAT, SAMPLE SELECT, ERASE and TAP TEMPO work as
  holds as well as taps. A control that does nothing in the current mode is
  dimmed, and the status line says why a press did nothing.
- Pads: velocity from where the finger lands (top is loudest), pressure from
  a vertical drag, touch force where the platform reports it, or MIDI
  aftertouch. Multi-touch: each finger plays its own pad.
- Knobs and the fader are absolute, with Pickup, Scaled and Instant takeover
  set in MIDI Config; arrows show which way to turn a knob, and the fader's
  light shows its target's value.
- Sample Mode, Chop, Step Edit, Time Correct, Sequence, Song, Project, Pad FX,
  Knob FX, Flex Beat, the compressor, Sample Record, Input Config, Resample,
  the fader targets, SAMPLE SELECT and name entry are all on screen.
- Every term-mpc pad parameter, and playback that matches term-mpc sample for
  sample (`fixtures/golden`, `golden-chop`, `golden-fx`, `golden-song`,
  `sessions`).
- Opens and saves term-mpc projects (`--project DIR`). Changes are saved a
  few seconds after the last edit and on quit, with no prompt.
- Sequences record and play as in term-mpc; songs chain them and export to
  24-bit WAV.
- Sampling from `--input`: takes are written to `samples/` as they record,
  up to 20 minutes, and a take cut short by a crash is recovered when the
  project opens. SHIFT+SAMPLE RECORD recalls the last seconds of input while
  a sampling screen is open. SAMPLE SELECT also imports AIFF, FLAC, Ogg and
  MP3.
- MIDI: `--midi` plays pads; MIDI Config holds the guide's MIDI rows. MIDI
  clock in sets the tempo and follows Start/Stop; clock out, Thru, Program
  Change to sequences and Pad MIDI Out work through `--midi-out` or the app's
  own ports (MIDI Port: USB, macOS and Linux).

Known gaps: the sample waveform has no playhead, the recording screen shows no
live take, and the compressor shows no gain reduction. Pad MIDI Out sends live
pad hits, not sequenced notes. MTC is listed but treated as Off.
[PARITY.md](PARITY.md) lists every row of the guide with its
status.

What has been checked: the tests pass on macOS, without a window or an audio
device; they drive the panel's model over a silent audio backend, and one of
them makes a song from the pads and compares its export to a direct render.
On a Linux touchscreen laptop, earlier builds played two fingers at once and
felt immediate; latency has not been measured. KDE Plasma takes three-finger
touches from the window, so on Linux the app also reads the touchscreen
directly (see below); that has not been tried with three or four fingers.
Windows has not been built.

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
just run              # the full panel
just run --project DIR  # open a term-mpc project folder; edits are saved into it
just run --kit DIR    # play another kit (not saved)
just run --simple     # the simple pad grid with a transport bar
just probe            # the simple pad grid with the touch probe readout
just run --panel-demo # the panel over a demo model: no engine, no sound
just run --help       # all flags (--buffer, --fullscreen, --touch, --midi, --input)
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

In the simple grid (`--simple`), the transport bar plays and records. Each control also has term-mpc's key:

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
but do not take part in ERASE. `--midi-out <port>` names the output for clock,
Thru and Pad MIDI Out; what is sent is set in MIDI Config (SHIFT+PAD 8), and
the settings are kept with the project.

**Sampling.** `--input <name|default|index>` chooses the input to sample
from; `--input list` prints them. The device is opened only when sampling
starts, and a missing one is never swapped for another. Takes are 44.1 kHz
24-bit WAVs in the project's `samples/`.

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
