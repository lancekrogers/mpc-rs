# Can a Raspberry Pi run mpc-rs? A bench

This page explains how to find out whether a Raspberry Pi 5 (or a Pi 4) can run
mpc-rs at a playable latency without dropouts. It has three benches, and it ends
with a results table to fill in and send back.

| Bench | Opens a device | Makes sound | What it answers |
| --- | --- | --- | --- |
| `mpc-rs bench engine` | no | no | Is the CPU fast enough? It times the real audio callback under a heavy session. |
| `mpc-rs bench device` | output | no (silence) | Does the audio stack deliver callbacks on time at a given buffer size, with no xruns? |
| `mpc-rs bench loopback` | output and input | yes, quiet clicks | What is the round trip through the real hardware? |

`device` and `loopback` refuse to start unless `--i-am-at-the-machine` is given,
so a script or a remote session can never open an audio device by accident.

## The load

All three benches use the same synthesised session. No files are read and
nothing is written.

- 16 pads, each with its own 2.5 to 4 s stereo sample at 44.1 kHz, so the
  engine resamples at 48 kHz. The pads have resonant filters, filter
  envelopes, attack, pitch, looping on four pads and warp stretch on eight.
- One bar at 120 BPM with a new pad on every 32nd note, a three-pad chord on
  every eighth, cutoff and pan automation, and the metronome on.
- Live hits every 30 ms and Pad FX pressure changes every 10 ms. These come
  from the UI side, as fingers would.
- Knob FX `Reverb Large` on every pad (`--knob-fx NAME` picks another), and
  the four heaviest Pad FX latched together (the engine's maximum). Also
  Flex Beat looping, the compressor in with colour, MIDI clock and time code
  out, and the output feeding the resample ring as it does while listening
  for Recall.

The voice pool (32) stays full: every report shows the voices it sustained.

### How the engine renders, and why small buffers are the risk

The engine always renders 256 frames at a time and plays them out over as
many device callbacks as it takes. This matches term-mpc's block order
sample for sample. At a 64-frame buffer, three callbacks in four only copy
and the fourth renders a whole 256-frame block inside a 64-frame budget.
The mean therefore looks small, but p99 and max show the costly callback.
Below 256 frames, judge by **p99.9 and max**, not by the mean.

## 1. Prepare the Pi

Use **Raspberry Pi OS (64-bit)**, the current Debian 13 "Trixie" based
release. Its desktop is Wayland (labwc), and its sound server is PipeWire.
The Lite image works for the benches; the app needs a desktop session.

Audio hardware:

- **Pi 5** has no analog audio jack. For the device bench use a USB audio
  interface, or HDMI audio (HDMI tends to need large buffers, so use it only
  for comparison). The loopback bench needs an interface with both an output
  and an input.
- **Pi 4** has a 3.5 mm output (no input), which works for the device bench.
  For loopback, use a USB interface.

A Pi 5 needs its active cooler (or a case fan) for sustained load. Otherwise
it throttles and the numbers measure the heat, not the code.

Packages, from a terminal. The build needs ALSA headers and `pkg-config`
(`alsa-sys` is the only native library the workspace links). The window
libraries are loaded at run time and ship with the desktop image.

```sh
sudo apt update
sudo apt install -y build-essential pkg-config libasound2-dev git just \
  alsa-utils pipewire-bin pipewire-alsa
# Lite image only, to run the app later (the desktop image already has these):
sudo apt install -y libwayland-client0 libxkbcommon0 libegl1 libgles2 libgl1-mesa-dri
```

Rust, through rustup (the workspace needs Rust 1.95 or newer):

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
rustup default stable && rustup update stable
```

Debian's `just` (1.40 in Trixie) is expected to read the justfile. If a
recipe fails to parse, use `cargo install just` instead.

Build:

```sh
git clone <this repository> mpc-rs && cd mpc-rs
cargo build --release -p mpc-app      # the first build takes a while on a Pi
```

### CPU governor

Raspberry Pi OS scales the clock with load. For the benches, pin it:

```sh
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor   # note it, to restore later
echo performance | sudo tee /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor
vcgencmd measure_temp; vcgencmd get_throttled              # 0x0 = never throttled
```

Run `vcgencmd get_throttled` again after each long bench. A value other than
`0x0` means the run throttled (or was under-volted), and its numbers do not
count. The setting lasts until reboot.

### Optional: a PREEMPT_RT kernel

Linux 6.12 brought PREEMPT_RT into mainline. Check first whether your Raspberry
Pi OS release offers an RT kernel image (`apt-cache search linux-image | grep -i
rt`). If it does not, build one from the Raspberry Pi kernel tree with
`CONFIG_PREEMPT_RT=y`, or use a community build. Do the stock-kernel
runs first. Try RT only if the device bench shows late callbacks or xruns
that the engine bench cannot explain (engine p99.9 well under budget). If you
do, label the RT rows separately in the results.

The cpal build here does not enable cpal's `realtime` feature. cpal runs its
own worker thread for every ALSA device, `alsa:pipewire` and `alsa:default`
included, so the audio callback always runs at normal priority. That is part
of what the device bench measures. Enabling the feature is a separate decision
(it adds a dependency); weigh it if the device bench shows late callbacks
while the engine bench is well inside budget.

## 2. Engine bench (no device)

```sh
just bench engine                                # 48 kHz, 64/128/256/512, 10 s each
just bench engine --rate 44100 --seconds 30
just bench engine-sweep                          # both rates, 30 s each, tables into bench-results/
just bench engine --json > bench-results/engine.json
just bench alloc                                 # passes if no timed callback allocates
```

Each row shows mean, p50, p99, p99.9 and max time inside the callback, in µs
and as a percentage of the callback's real-time budget (block / rate). It also
counts callbacks over 50% and over 100% of budget. The first second is
rendered untimed, so the session is dense before timing starts. Allocations
show `-` in the CLI. The app does not run under a counting allocator, so
`just bench alloc` checks the same callbacks in a test build.

**Good:** p99.9 under 50% of budget, max under 100%, and zero callbacks
over 100%.

Why 50%: the engine bench runs alone on a quiet CPU. In the app, the GUI
thread, the touch reader, the compositor and PipeWire all compete with it,
and the scheduler can wake the callback late. Half the budget leaves that
slack. A callback over 100% is a guaranteed glitch if it happens on the
device.

## 3. Device bench (opens an output, plays silence)

This bench runs the same session through a real output stream. **It plays
silence.** The engine renders every block at full level into a scratch
buffer and converts it to the device's format as the app does. The buffer
handed to the device is then overwritten with zeros (the format's silence)
before the callback returns. The CPU work is real, but nothing is heard.

```sh
just bench list --i-am-at-the-machine            # output devices and ids (queries each, plays nothing)
just bench device --i-am-at-the-machine --block 128 --seconds 600
just bench device --i-am-at-the-machine --device 'alsa:hw:CARD=Device,DEV=0' --block 64
just bench device-sweep 600 --i-am-at-the-machine      # 64, 128, 256, 512; JSON into bench-results/
```

The report includes:

- the rate, channels and format the stream opened with
- the buffer asked for, what the stream reports, and the smallest and
  largest callback actually seen
- time in the callback against budget
- callback spacing (nominal, mean, jitter as a standard deviation, p99 and
  max), and **late** callbacks (more than 1.5 periods after the one before)
- **xruns**: underruns ALSA reported through cpal's error callback, counted
  by kind
- other stream errors, and whether the device was lost

### PipeWire or direct ALSA

cpal is built with its ALSA host only, so every device id starts with `alsa:`.

- **Through PipeWire** (`alsa:default` or `alsa:pipewire`, the desktop's
  normal path): the graph's quantum is expected to decide the real buffer,
  whatever `--block` asks for (to confirm on the Pi: compare the report's
  callback frames and spacing with the quantum `pw-top` shows). Set the
  quantum to match the block, then run the bench:

  ```sh
  pw-metadata -n settings 0 clock.force-rate 48000
  pw-metadata -n settings 0 clock.force-quantum 128
  just bench device --i-am-at-the-machine --rate 48000 --block 128 --seconds 600
  pw-metadata -n settings 0 clock.force-quantum 0      # back to normal
  ```

  `pw-top` shows the quantum (QUANT) and an ERR column. ERR is taken here to
  count the graph's own xruns. It has not been confirmed that an xrun inside
  PipeWire reaches the ALSA client as an error, so watch `pw-top` during the
  run and note QUANT and ERR in the results.

- **Direct ALSA** (`alsa:hw:CARD=...,DEV=0` or `alsa:plughw:...` from the
  list): the bench owns the card, and the buffer is what ALSA grants. Stop
  PipeWire's hold on the card first (`systemctl --user stop wireplumber
  pipewire pipewire-pulse`, then `systemctl --user start` them after).
  `hw:` may refuse the rate or format. `plughw:` converts and accepts more.

Run both paths if you can. The comparison tells you whether PipeWire costs
anything on this Pi.

**Good:** zero xruns and zero late callbacks over 10 minutes at the block
size you mean to play at, with time in the callback as in the engine bench.
One xrun in ten minutes is an audible click a player would hear within a
session.

## 4. Loopback bench (makes sound)

**This bench plays clicks through the output and records an input.** Turn
monitors and headphones down, or disconnect them. Connect the interface's
output to its input with a cable (line out to line in; avoid the mic input
with phantom power).

```sh
just bench loopback --i-am-at-the-machine --output 'alsa:hw:CARD=Device,DEV=0' \
  --input 'alsa:hw:CARD=Device,DEV=0' --block 128
target/release/mpc-rs --input list                         # input names and ids
```

The bench sends 20 short clicks (a Hann-windowed noise burst, about 3 ms) at
-20 dBFS, one every 250 ms. `--clicks` and `--level-db` change them; the level
is capped at -6 dBFS. When each click is written, the output callback stamps
it with the input frame being captured at that moment. The bench then finds
each click in the recording by cross-correlation, and reports:

- **output callback → input capture**: frames and ms from writing a click
  to capturing it, as a median with the spread (min, max, standard
  deviation). This covers the output buffer, the converters and the cable.
- **round trip as the app hears it**: the same plus one input buffer.
- clicks found, outliers and missed; the input channel used; the level that
  came back

If nothing came back, it says so plainly and exits with status 1. A silent
input points to the cable or the wrong input. Sound without clicks points to
the wrong input or a level too low for the noise. Both streams run at the
same rate; the input must offer the output's rate.

**Good:** a round trip under about 10 ms, with a spread of a few frames. A
pad is an output-only path, so what a player feels is the touch latency
plus the output half of this number. About 10 ms round trip keeps the
output half near 5 ms, comfortably under the 10 ms or so at which finger
drumming starts to feel late. The touchscreen's own latency (often 10-30 ms)
comes on top and is not measured here. A wide spread means the two streams
drift against each other, or callbacks are late.

## 5. Running the app on the Pi

With a touch display (the official DSI displays, or USB/HDMI touch monitors)
in the desktop session:

```sh
sudo usermod -aG input "$USER"            # direct touch, then log out and in
just run --fullscreen --buffer 128        # the panel, full screen
just install-desktop --fullscreen         # a menu entry that does the same
```

The app opens the system default output, which on the desktop is PipeWire.
`--buffer` is the frame count it asks for. Under PipeWire, set the quantum
as above to get it. Use the block size that passed the device bench. The
status line shows how touch is read (see Direct touch in [running.md](running.md)).

## 6. Results to send back

Fill in one table per board. State the OS image date, kernel (`uname -r`),
governor, cooler, interface and the path (PipeWire with its quantum, or
direct `hw:`/`plughw:`).

```
Board: Pi 5 8GB / Pi 4 4GB      OS image:            kernel:
Cooling:                        governor: performance   throttled after runs (get_throttled):
Interface:                      Path: PipeWire q=___ / ALSA hw / plughw

Engine bench (no device), rate ____
| block | budget us | mean % | p99 % | p99.9 % | max % | >50% | >100% | voices |
|    64 |           |        |       |         |       |      |        |        |
|   128 |           |        |       |         |       |      |        |        |
|   256 |           |        |       |         |       |      |        |        |
|   512 |           |        |       |         |       |      |        |        |
bench alloc: pass / fail

Device bench, 600 s each
| block asked | stream buffer | callback frames | p99.9 % | max % | jitter us | late | xruns | pw-top QUANT | pw-top ERR |
|          64 |               |                 |         |       |           |      |       |              |            |
|         128 |               |                 |         |       |           |      |       |              |            |
|         256 |               |                 |         |       |           |      |       |              |            |
|         512 |               |                 |         |       |           |      |       |              |            |

Loopback, block ____
| frames | ms | spread (min..max) | app round trip ms | found/expected | level back dB |
|        |    |                   |                   |                |               |

Notes (glitches heard while playing the app, temperatures, anything odd):
```

## For reference: a desktop Mac, not a Pi

`mpc-rs bench engine --rate 48000,44100 --seconds 10` on an Apple Silicon Mac
(release build). It only shows that the bench works. The Pi's figures will be
several times higher.

```
  rate block    budget     mean          p99            p99.9          max
 48000    64    1333.3     35.6  2.7%    161.4 12.1%    175.0 13.1%    182.3 13.7%
 48000   128    2666.7     72.0  2.7%    173.3  6.5%    190.5  7.1%    195.0  7.3%
 48000   256    5333.3    144.3  2.7%    172.9  3.2%    187.0  3.5%    187.2  3.5%
 48000   512   10666.7    284.9  2.7%    338.3  3.2%    352.2  3.3%    352.2  3.3%
 44100    64    1451.2     36.7  2.5%    170.2 11.7%    184.5 12.7%    201.0 13.8%
 44100   256    5805.0    141.2  2.4%    167.9  2.9%    177.9  3.1%    178.5  3.1%
voices 31-32 on every row; no callback over 50%.
```

At 64 frames, one 256-frame render costs about 13% of the budget on this Mac.
A CPU 4x slower would put that callback past 50%, and 8x slower past 100%.
That is the row to watch on the Pi.
