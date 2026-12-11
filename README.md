<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="mpc-rs" width="360">
</picture>

<p><strong>A pad sampler in Rust with a touch front end. Sibling of term-mpc.</strong></p>

<p>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-DEA584?logo=rust&amp;logoColor=white" alt="Rust 1.95 or newer"></a>
  <a href="#install-and-run"><img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS-555" alt="Platform: Linux and macOS"></a>
  <a href="#status"><img src="https://img.shields.io/badge/status-early%3A%20touch%20probe-d29922" alt="Status: early, touch probe"></a>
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

Early: a pad grid that plays a kit the way term-mpc does, plus a touch
probe readout.

What the code does today:

- A 4x4 pad grid, pad 1 at the bottom left.
- Multi-touch: each finger plays its own pad.
- Velocity from touch height: the top of a pad is loudest.
- Mouse and keyboard play the same pads.
- A bundled drum kit, or your own with `--kit`.
- Every term-mpc pad parameter: start, end, loop, reverse, one shot or
  note on, level, pan, envelopes, velocity sensitivity, tune, offset,
  filters with their envelope, warp, mono/poly, mute groups and pad link.
  They are set in the kit's `project.json`; there is no editing screen yet.
- Playback matches term-mpc sample for sample: `fixtures/golden` holds
  term-mpc renders that the tests compare against.

What has been checked: it builds and runs on a Linux touchscreen laptop
(after updating Rust to 1.95). Two fingers on two pads at once work there
through the window. A third finger did not: KDE Plasma's compositor keeps
three-finger touchscreen gestures for itself and cancels every touch the
window has. On Linux the app now also reads the touchscreen directly (see
below); that it plays three and four fingers has not been tried on the
laptop yet. Sound
feels immediate; latency has not been measured. The tests run without a window or an audio
device.

What is not built yet: sequencer, song, sampling, effects, MIDI, saving
projects.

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
just run --kit DIR    # another kit
just run --help       # all flags (--buffer, --fullscreen, --touch)
just test             # tests; no window, no sound
just check all        # fmt, clippy, tests
```

The probe readout shows active touches, the most seen at once, and the last
touch (id, position, pad, velocity). It also says whether input came as touch,
mouse or key, and names the audio device, rate and buffer. `PATH` says
which touch path plays the pads (window or direct, and the device), `CALIB`
the calibration state and how many touches the compositor cancelled.

`--kit DIR` takes a folder with a term-mpc `project.json`. Sample paths are
looked for relative to the folder, then in its `samples/`. Bank A is read
with every pad parameter, plus the tempo and kit volume. A folder of `.wav`
files also works: they go on pads 1 to 16 in name order.

`just golden ../term-mpc` regenerates the golden renders from a term-mpc
checkout. It runs term-mpc's engine headless with Node (tested with 26).

## The pads

```
keyboard        pads
1 2 3 4         13 14 15 16
q w e r          9 10 11 12
a s d f          5  6  7  8
z x c v          1  2  3  4
```

Same layout as term-mpc. Keys play at a fixed velocity of 100.

## Workspace

| Crate | What it does |
| --- | --- |
| `mpc-core` | Samples, kits and the voice mixer. No UI, no audio device, no threads. Renders offline for tests. |
| `mpc-audio` | Real-time output with cpal, fed from the UI through a lock-free queue. A null backend for tests. |
| `mpc-app` | The egui pad window. The binary is `mpc-rs`. |
