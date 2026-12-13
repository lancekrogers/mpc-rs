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
`docs/media/*.mp4`. Without ffmpeg the recipe stops after filming and says where the
frames are. The scripts are `crates/mpc-app/src/panel/engine/tests/media_clips.rs`.

[Back to the README](../README.md)
