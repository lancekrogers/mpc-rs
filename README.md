# mpc-rs

A 16-pad sampler in Rust with a multi-touch interface. It reads term-mpc projects.

## Status

Early. What works today:

- A 4x4 pad grid (pad 1 bottom-left) that plays a drum kit from fingers, mouse or keyboard.
  Each finger plays its own pad; velocity comes from where the finger lands (top of a pad is loudest).
- A touch probe readout: active touches, the most seen at once, the last touch (id, position,
  pad, velocity) and whether input arrived as touch, mouse or key, plus the audio device, rate and buffer.
- Kits from a term-mpc `project.json` (bank A: sample, tune, pan, level, end, reverse) or a folder of WAVs.

Not yet: sequencer, song, sampling, effects, MIDI, saving projects.

The window, touch and sound have so far been checked only by tests that run without a window
or an audio device.

## Layout

| Crate | What it does |
| --- | --- |
| `mpc-core` | Samples, kits and the voice mixer. No UI, no audio device, no threads; renders offline for tests. |
| `mpc-audio` | Real-time output with cpal, fed from the UI through a lock-free queue; a null backend for tests. |
| `mpc-app` | The egui pad window (binary `mpc-rs`). |

## Run

Needs Rust (stable, 2024 edition) and [just](https://github.com/casey/just).

```sh
just probe            # pad grid with the touch probe readout
just run              # pad grid only
just run --kit DIR    # another kit
just run --help       # all flags (--buffer, --fullscreen)
just test             # tests; no window, no sound
just check all        # fmt, clippy, tests
```

Keys: `z x c v` play pads 1-4, `a s d f` 5-8, `q w e r` 9-12, `1 2 3 4` 13-16.

`--kit DIR` takes a folder holding a term-mpc `project.json` (library paths are looked up relative to
the folder, then in its `samples/`), or a folder of `.wav` files, which go on pads 1-16 in name order.

### Linux

On Arch:

```sh
sudo pacman -S --needed base-devel rustup just pkgconf alsa-lib \
  wayland libxkbcommon mesa libx11 libxcursor libxrandr libxi
rustup default stable
```

`alsa-lib` and `pkgconf` are needed to build. The others are loaded at run time: `wayland`,
`libxkbcommon` and `mesa` for the window under Wayland, the X11 libraries for X11 sessions.
On a PipeWire desktop, sound reaches PipeWire through `pipewire-alsa`.

### macOS

Xcode command line tools and Rust; nothing else.
