# Status in detail

What runs today, what has been tried on real hardware and what has not. The short version is in the [README](../README.md#status).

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

Used on real machines: the iPad app and the Windows app, and both work.

Not yet tried on a real device: three or more fingers, contact size and the
saved touch calibration on Linux; MIDI with a controller (and, on Linux, ALSA
MIDI and the app's own MIDI port); sampling from a real microphone; touch on
macOS or Windows. Latency has not been measured on real hardware yet;
[docs/pi-bench.md](pi-bench.md) has the benches for it (`just bench`). On Windows 11 the tests pass.
The Android app has run in tablet emulators only (Android 10 and 16): touch, four fingers at once,
recording, files, rotation and playing in the background work there; its sound delay and MIDI
on a real tablet are unknown.
GitHub builds each release for macOS, Windows, Linux (x86_64 and ARM) and Android. The parts
that only exist on Linux (the touchscreen reader's contact-size reads, ALSA MIDI, the app's own
MIDI port) are compiled there but have not been tried with real hardware.
On one Linux touchscreen laptop, earlier builds played two fingers at once
and felt immediate.

MIDI Sync In and Out take MIDI Clock or MTC (sent at 30 fps non-drop,
followed at any MTC rate); Pad MIDI Out sends live and sequenced notes. [PARITY.md](../PARITY.md) gives every row of
the guide a status.

[Back to the README](../README.md)
