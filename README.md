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
  <a href="#first-beat">First beat</a> ·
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

Early. Playable end to end from the panel, which opens by default: pads in
eight banks, the transport, every mode and screen of the device's guide that
has an engine behind it, sampling, chop, effects, song and export. All of it
is tested over a silent audio backend; very little of it has been tried on a
real machine, and nothing has been checked by ear.

What works from the panel:

- RESAMPLE (SHIFT + PAD 11) puts one pass of the sequence on a tapped pad.
  B2 PAD there resamples one pad instead: tap it, then an empty (green) pad,
  or B3 to replace the original. The take is one hit of the pad with its
  effects (the Knob FX if it feeds it, latched Pad FX) and their tail.
- 16 pads in banks A-H, K1-K3, the fader, the ENCODER, B1-B3, -/+, the
  transport and the mode buttons, over a graphical display. SHIFT, PAD BANK,
  MUTE, NOTE REPEAT, SAMPLE SELECT, ERASE and TAP TEMPO work as holds and as
  taps. A tap of ERASE arms it for one pad (it blinks; ERASE again, Esc,
  another control or 8 seconds cancel it), so a mouse or one finger can
  erase; SHIFT + ERASE tapped arms COPY for a source pad, then a destination.
  While a pad copy waits, B1 (SAMPLE ONLY, the default) copies the pad, and
  B2 (+ EVENTS) also copies its events in the current sequence onto the
  target, so the copy plays the same part.
  A control with nothing to do on the current screen is dimmed and the
  status line says why.
- Pads: Settings > Touch Velocity picks how a touch or click sets velocity:
  FULL (the default: every touch at the pad's full level), POSITION (higher
  on the pad is louder) or PRESSURE (touch force or contact size, once the
  screen has shown its touch-down readings really follow the hit; until then,
  and on screens where they never do, by position, and the row says so). A
  touch never plays below an audible floor; FULL LEVEL still lifts every hit,
  and keys and MIDI keep their own velocity. On Pad FX the same setting
  sets the effect's amount (FULL full, POSITION the height on the pad, a
  drag changes it, PRESSURE the touch's force once its readings while
  held have shown a real range, even on a screen whose touch-down readings
  never set velocity), a mouse uses the
  height and a key is full; the amount shows as a bar on the pad. B1 keeps
  the selected pad's effect on and B1 again lets it go. Each finger plays its own pad. A hit that cannot sound (no sample,
  muted, MAIN VOLUME down, no audio device or a stopped output) says why on
  the status line.
- Knobs and the fader are absolute, with Pickup, Scaled or Instant takeover.
- KNOB FX: a tap engages or disengages the loaded effect. Hold it and turn
  the encoder (or press Up/Down) to step through the effects from any screen;
  the status line names each, and it stays on or off as it was. With one
  finger: a tap that turns it on leaves four seconds to turn the encoder or
  press Up/Down to choose; any other control ends that. With a mouse, the
  wheel over KNOB FX steps it. SHIFT + KNOB FX opens FX SELECT.
- Sample Mode, Chop, Step Edit, Time Correct, Sequence, Song, Project, Pad FX,
  Knob FX, Flex Beat, the compressor, Sample Record, Input Config, Resample
  and name entry. Playback matches term-mpc sample for sample (the
  `fixtures/golden*` and `sessions` sets).
- term-mpc projects open and save (`--project DIR`); songs export to 24-bit
  WAV; takes are written as they record and recovered after a crash; SAMPLE
  SELECT imports AIFF, FLAC, Ogg and MP3.
- MIDI in plays pads; MIDI Config holds the guide's MIDI rows, clock in and
  out, Thru, Program Change and Pad MIDI Out.

Never run on a real device: three or more fingers, contact size and the
saved touch calibration on Linux; MIDI with a controller (and, on Linux, ALSA
MIDI and the app's own MIDI port); sampling from a real microphone; touch on
macOS or Windows. Latency has not been measured on real hardware yet;
[docs/pi-bench.md](docs/pi-bench.md) has the benches for it (`just bench`). Windows has not been built.
The current code was built and tested on macOS only. Code that only builds on
Linux (the touchscreen reader's contact-size reads, ALSA MIDI, the app's own
MIDI port) has never been compiled.
On one Linux touchscreen laptop, earlier builds played two fingers at once
and felt immediate.

MIDI Sync In and Out take MIDI Clock or MTC (sent at 30 fps non-drop,
followed at any MTC rate); Pad MIDI Out sends live and sequenced notes. [PARITY.md](PARITY.md) gives every row of
the guide a status.

## Your files

Like the device, the app saves as you work and starts where you left off.
`just run` (or the desktop entry) opens the project that was open last time.
The very first time it makes a project from the bundled kit, `Basic Kit`, with
four sequences ready to play, in the data folder:

| | Settings file | Projects |
| --- | --- | --- |
| Linux | `$XDG_CONFIG_HOME/mpc-rs/settings.json` (`~/.config/...`) | `$XDG_DATA_HOME/mpc-rs/projects/` (`~/.local/share/...`) |
| macOS | `~/Library/Application Support/mpc-rs/settings.json` | `~/Library/Application Support/mpc-rs/projects/` |
| Windows | `%APPDATA%\mpc-rs\settings.json` | `%APPDATA%\mpc-rs\projects\` |

`MPC_RS_CONFIG_DIR` and `MPC_RS_DATA_DIR` move either folder. The project is
saved by itself, without asking: a few seconds after each change and on quit,
plus takes, exports, imports and saved samples into its `samples/` and
`recordings/`. The Project menu's New, Save As and Load work beside it, so in
the projects folder. `--project DIR` opens another folder instead (term-mpc's
format; try a copy first) and becomes the one the next plain launch opens.

The settings file keeps what belongs to this computer rather than a project:
the input to sample from (by id, with its label), its channels, REC GAIN,
Monitor, the threshold, touch calibrations, the takeover modes, MIDI Config,
the MIDI ports last given with `--midi` and `--midi-out`, the coach line, Big
Lists and Sample Preview once they are set, and the last project. The input, channels, REC GAIN, calibrations, takeover modes
and MIDI Config are also written into the project, where term-mpc reads them,
so a project still carries them. When both have a value, the settings file
wins; a value only the project has is taken over into the settings file. A
saved input that is not plugged in is replaced by the system default for that
run, with a note on the status line, and stays saved for when it comes back.
Choosing an input opens nothing; it is opened when sampling starts.

`--kit DIR` plays a kit without saving it (settings are still kept).
`--no-project` plays the bundled kit and writes nothing at all, settings
included; the status line then shows `not saved: no project folder`, and takes
stay in memory (up to 20 minutes, or until memory runs out). `--read-only`
also writes nothing at all and shows `read-only`.

SAMPLE SELECT shows `samples/` as folders. SHIFT+B3 there opens a file menu:
new folder, rename, move to a folder, delete and restore. A move or rename
saves the project at once so every pad keeps its sample. Delete never removes
a file: it moves it into `samples/.trash/` at the same path (a `-2` suffix if
that name is taken), clears the pads that used it (SHIFT + − undoes that), and
"restore last deleted" puts it back. The app never empties the trash; delete
files in `samples/.trash/` yourself when you no longer want them. An empty
folder can be deleted; a folder with files in it cannot.

## First beat

A plain launch opens the last project; the very first one makes `Basic Kit`,
which has four sequences to play. The blue line under the pads (the coach
line) always says the next step, and MENU (top right, or `?`) lists every page
with the buttons that reach it: one tap on an entry goes there, CLOSE, MENU,
B1 or Esc closes it.

1. Tap pads to hear them. PLAY plays sequence 1; STOP stops.
2. Press SEQ. Lit pads hold sequences; tap a dim one (PAD 9) for an empty one.
3. Turn K1 for the length in bars. B3 turns Rec Quantize on or off. SHIFT +
   PAD 4 turns the one-bar count-in on.
4. Press SEQ REC. It flashes: armed, not recording yet. The pads play samples
   now.
5. Press PLAY. COUNT-IN flashes for a bar, then SEQ REC stays lit while you
   record. Tap pads. At the end of the loop it keeps recording on top
   (overdub).
6. Press SEQ REC to stop recording and keep playing, or STOP to stop both.
7. A wrong note: SHIFT + − undoes the take. To remove one pad's notes, press
   SAMPLE, PLAY, then tap ERASE (or hold it) and hold that pad for a loop.
   To erase a pad's sample, STOP, tap ERASE, then tap the pad; in SEQ the
   pad's sequence is erased. The coach line offers "tap here to undo".
   Each undo and redo names what it did and where it is in the history,
   for example `Undo 2/7: erase pad A03`; MENU > Fix a mistake shows the
   next undo and redo.
8. Mute parts as the beat plays: while SEQ REC records, tap MUTE and then
   pads; each mute and unmute is recorded and plays back every loop. ERASE +
   MUTE erases the recorded mutes.
9. Record a sound of your own: SAMPLE REC, tap a pad, make the sound, tap the
   pad again (or STOP). SAMPLE REC flashes while it waits for sound over the
   threshold (K3) and stays lit while it records.

Everything saves on its own a couple of seconds after a change.

## Lists on the display

Settings, MIDI Config, Project, Song, FX SELECT, SAMPLE SELECT, MENU and the
Fader menu show rows. They all move the same way (except that one tap on a
MENU entry goes there):

| Input | On a list of settings (Settings, MIDI Config) | On a list to pick from |
| --- | --- | --- |
| `up` / `down` | highlight up / down a row | highlight up / down a row |
| `left` / `right` | lower / raise the highlighted value | back (up a folder, cancel, close the menu) / open or choose |
| `enter`, ENCODER push | use the highlighted row | open or choose |
| ENCODER turn | down the list clockwise | down the list clockwise |
| − / + | lower / raise the value (guide p.17) | down / up a row (guide p.17) |
| wheel or two-finger scroll over the display | highlight up on scroll up | highlight up on scroll up |
| tap a row | highlight it; tap it again to use it | highlight it; tap it again to open or choose it |
| drag on the display | the list follows the finger | the list follows the finger |

### Big lists

On a touchscreen the long lists (SAMPLE SELECT, Project, Settings, MIDI Config,
FX SELECT, Song) also open big over the pads, rows at least 44 points tall,
while the display keeps the device's own page. A tap highlights a row; the
highlighted row carries its button: LOAD or OPEN in SAMPLE SELECT, GO in
Project, CHOOSE in FX SELECT, INSERT in Song, − and + on a setting. The keys,
the encoder and −/+ move both lists. Pads under the list do not play, and the
coach line says so. On a wide window the list covers pads 5-16 and pads 1-4
still play; on a tall one it covers all sixteen. PADS moves the list off the
pads until the page is left; a tap on the coach line brings it back. Settings
> Big Lists turns it on or off; until it is set it follows the screen: on once
a touch is seen, off with only a mouse.

SAMPLE SELECT plays the highlighted sample, as the device does: a preview of
up to 30 seconds through its own voice at MAIN VOLUME, never recorded into a
sequence and never in an export or a resample. Moving the highlight, loading,
or leaving the page stops it; B3 (PREVIEW) or Settings > Sample Preview turns
it off.

Using a row is the ENCODER push: on Settings it opens the input list, turns
TEST on or off, or steps the value round. A finger resting on the display does
not stop the pads. The list scrolls to keep the highlight in view; the arrows
in the scroll bar show that more rows lie above or below. Rows the app cannot
change (Audio Output, and the MIDI ports chosen at launch) carry a lock and
say why when used.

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
Finder too, `just icns` writes `target/mpc-rs.icns` with the system's
`iconutil`; use it in an app bundle or paste it onto the binary in Finder's
Get Info window.

| Flag | What it does |
| --- | --- |
| (none) | the project open last time, or the first project (see Your files) |
| `--project DIR` | open and save a term-mpc project folder (see Your files) |
| `--no-project` | the bundled kit; write nothing, settings included |
| `--read-only` | write nothing: no saves, takes, exports, imports or settings |
| `--kit DIR` | play a project or a folder of WAVs; never saved |
| `--simple`, `--probe` | the simple pad grid, with the touch probe readout for `--probe` |
| `--fullscreen` | start fullscreen |
| `--touch auto\|direct\|window` | how touches are read (below); applies to the panel and the grid |
| `--touch-device /dev/input/eventN` | which touchscreen, if there are several |
| `--touch-log FILE` | append a line per touchscreen contact down and up (below); off by default |
| `--input NAME\|default\|N`, `--input list` | the input to sample from |
| `--midi PORT`, `--midi-out PORT`, `--midi list` | MIDI in and out (below) |
| `--buffer FRAMES` | requested audio buffer (default 256) |

**Direct touch (Linux).** A compositor may take touches away from a window;
some cancel every touch when a third finger lands. So on Linux the app also
reads the touchscreen from `/dev/input` itself, which needs your user in the
`input` group (`sudo usermod -aG input $USER`, then log in again). It never
grabs the device; the desktop keeps working as before.

The app cannot ask Wayland where its window is, so it learns how the screen
maps onto the window from your first taps: tap four pads one at a time, not
in a line. The status line of the panel says where it is:

- `touch: calibrating 2/4`: still learning; the window's own touch plays,
  two fingers at most. `touch: calibrating, spread the taps out` means the
  taps so far were in a line.
- `touch: direct`: the touchscreen plays every control, as many fingers as
  it reports, with contact size for velocity and pressure.
- `touch: direct (saved)`: a calibration kept from an earlier run in the
  same window size, scale, fullscreen state and (where the platform says)
  window position; it plays at once. Two taps that disagree with it, or
  three touches in a row that land on no control while the window's own
  touches land on pads, drop it: `touch: recalibrating 0/4, ...` says why.
- `touch: window only` or `touch: direct lost`: the touchscreen cannot be
  read (`--touch direct`) or went away.
- No `touch:` note on Linux: the touchscreen could not be read and the window
  plays, two fingers at most; `--touch direct` says why on the terminal.

Calibrations are kept in the settings file (see Your files), by the
touchscreen's name and the window geometry; a resize learns again. Touches outside the
window, or while another window has focus, play nothing. The probe
(`just probe`) shows the same state in its `PATH` and `CALIB` rows.

**Touch log.** `--touch-log FILE` appends one line per touchscreen contact
down and up, for diagnosing a touch problem from a file:

    12.304 down id=7 pressure=10 major=2 x=212.0 y=610.5 hit=pad1 vel=127 src=full
    12.391 up id=7 pressure=0 major=0 x=212.0 y=610.5

`pressure` and `major` are the device's raw values in the down's own frame
(`-` when it had not reported them yet), `x y` the window position in
points, `hit` the control it landed on, `vel` and `src` the velocity and
where it came from (`full`, `position`, `force`, `area`, or
`position-fallback` when PRESSURE was asked for). A down the device path did
not play says `ignored=` and why (`window-plays`, `uncalibrated`,
`outside-window`, `unfocused`). No audio and no device name or path is
written.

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
Thru and Pad MIDI Out; what is sent is set in MIDI Config (SHIFT+PAD 8). The
settings and the ports are kept for the next launch; `--midi off` forgets the
input port.

**Sampling.** K2 on Sample Record (and Input Config) sets Rec Length: FREE
records until you stop it, SEQ records exactly one pass of the current
sequence and, while the sequence plays, waits for the end of the loop to
start. `--input <name|default|index>` chooses the input to sample
from; `--input list` prints them; without it the input chosen last time (on
the Settings page or with `--input`) is used, else the system default. The
device is opened only when sampling starts; a saved one that is missing is
replaced by the system default for that run only, and says so. Takes are 44.1 kHz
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
