#!/usr/bin/env bash
# Regenerates the compressed import fixtures: short sine tones, so tests can check
# frequency, level and length. WAV and AIFF fixtures are synthesised by the tests.
set -euo pipefail
out="$(cd "$(dirname "$0")/../.." && pwd)/fixtures/import"
mkdir -p "$out"
ff=(ffmpeg -hide_banner -loglevel error -y -nostdin)
# Left 1 kHz at -6 dBFS, right 2 kHz at -12 dBFS; 0.5 s (FLAC 0.05 s).
src="aevalsrc=0.5*sin(2*PI*1000*t)|0.25*sin(2*PI*2000*t):s=RATE:d=DUR:c=stereo"
tone() { local t="${src//RATE/$1}"; echo "${t//DUR/$2}"; }
"${ff[@]}" -f lavfi -i "$(tone 44100 0.5)" -c:a libmp3lame -b:a 128k -map_metadata -1 "$out/tone-44k.mp3"
"${ff[@]}" -f lavfi -i "$(tone 48000 0.5)" -c:a vorbis -strict -2 -ac 2 -q:a 3 -map_metadata -1 "$out/tone-48k.ogg"
"${ff[@]}" -f lavfi -i "$(tone 96000 0.05)" -c:a flac -sample_fmt s32 -bits_per_raw_sample 24 -map_metadata -1 "$out/tone-96k-24.flac"
ls -l "$out"
