# README media. Scripted sessions are filmed off screen (no window, no audio device): frames
# and the engine's own sound go into DIR, then ffmpeg makes the GIFs under assets/media and
# the MP4s with sound under docs/media.

# Film every README clip into DIR and encode them (needs ffmpeg with libx264)
media dir='target/media':
    #!/usr/bin/env bash
    set -euo pipefail
    work="{{dir}}"
    mkdir -p "$work/frames" "$work/config" "$work/data"
    MPC_MEDIA_DIR="$work/frames" MPC_RS_CONFIG_DIR="$work/config" MPC_RS_DATA_DIR="$work/data" \
        cargo test --release -q -p mpc-app media_clips:: > /dev/null
    if ! command -v ffmpeg > /dev/null; then
        echo "no ffmpeg: frames and audio.wav for each clip are in $work/frames"
        exit 1
    fi
    mkdir -p assets/media/first-beat assets/media/learn docs/media
    enc() { ffmpeg -v error -y "$@"; }
    gif() {
        local clip="$1" width="$2" fps="$3"
        enc -framerate 15 -i "$work/frames/$clip/%04d.png" -vf \
            "fps=$fps,scale=$width:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" \
            -loop 0 "assets/media/$clip.gif"
    }
    mp4() {
        local clip="$1" sound="$work/frames/$1/audio.wav"
        [ -f "$work/frames/$clip/export.wav" ] && sound="$work/frames/$clip/export.wav"
        local secs
        secs=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$sound")
        enc -framerate 15 -i "$work/frames/$clip/%04d.png" -i "$sound" \
            -vf "tpad=stop_mode=clone:stop=-1,format=yuv420p" -t "$secs" \
            -c:v libx264 -preset slow -crf 28 -tune animation -c:a aac -b:a 128k \
            -movflags +faststart "docs/media/$clip.mp4"
    }
    gif hero 800 15
    for clip in pads sample-record chop sequences effects song export; do gif "$clip" 480 12; done
    for clip in hero first-beat learn pads sample-record chop sequences effects song export; do mp4 "$clip"; done
    for still in "$work"/frames/stills/*.png; do
        name="$(basename "$still")"
        case "$name" in
            learn-*) enc -i "$still" -vf "scale=640:-1:flags=lanczos" "assets/media/learn/${name#learn-}" ;;
            *) enc -i "$still" -vf "scale=640:-1:flags=lanczos" "assets/media/first-beat/$name" ;;
        esac
    done
    du -ch assets/media/*.gif assets/media/first-beat/*.png assets/media/learn/*.png docs/media/*.mp4 | tail -1
