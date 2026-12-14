# Development: fixtures, parity checks and README media

## Parity with term-mpc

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

## README media

`just media DIR` regenerates every GIF, still and MP4 the README shows. It films
scripted sessions off screen: the mouse goes through the panel as the window feeds it,
each frame is drawn by the software renderer the tests use, and the sound is the
engine's own output pulled in step with the frames. No window opens and no audio
device is used. Frames and `audio.wav` for each clip are left in `DIR/frames`; ffmpeg
(with libx264) then writes `assets/media/*.gif`, `assets/media/first-beat/*.png` and
`docs/media/*.mp4`, with the lesson stills in `assets/media/learn/`. Without ffmpeg the recipe stops after filming and says where the
frames are. The scripts are `crates/mpc-app/src/panel/engine/tests/media_clips.rs`.

## Lessons

The lessons are tables in `crates/mpc-app/src/panel/engine/learn/lessons.rs` and
`lessons_more.rs`: each step is a sentence, the controls it outlines, a test on the app's
state that says it is done, and a line on what just happened. `tests/lessons.rs` walks
every lesson at the window (pointer, touch and key events through `eframe::App::ui`, one
per frame) at 1280x800 and 800x480, with wrong presses, and checks the outline in the
drawn pixels, that sound was heard where a step plays one, and that the user's project
folder and settings file are byte for byte as before. With `MPC_LEARN_SHOTS=<dir>` every
step is also written as a PNG. Every control on the panel must have a "What is this?"
entry (`learn/explain.rs`); a test fails if one is missing.

[Back to the README](../README.md)
