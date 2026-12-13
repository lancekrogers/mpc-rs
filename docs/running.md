# Running mpc-rs: flags, touch, MIDI and sampling

The [README](../README.md#install-and-build) covers installing and the everyday `just` commands; this page has every flag and how each input works. "Your files" is [files.md](files.md).

## Flags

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

[Back to the README](../README.md)
