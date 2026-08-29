#!/bin/sh
set -eu

script_directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$script_directory/.." && pwd)
output_directory=${1:-"$repository_root/artifacts/videos/apta-product-proof-2026-08-28"}
narration_file=${2:-"$output_directory/narration-deepgram-jupiter.mp3"}
output_file=${3:-"$output_directory/Apta-Live-Product-Proof-Conventional-vs-Weilliptic-HD.mp4"}
ffmpeg_bin=${APTA_FFMPEG_BIN:-ffmpeg}

if ! "$ffmpeg_bin" -hide_banner -filters 2>/dev/null | grep -q drawtext; then
  for candidate in /opt/homebrew/opt/ffmpeg-full/bin/ffmpeg /opt/homebrew/Cellar/ffmpeg/*/bin/ffmpeg; do
    [ -x "$candidate" ] || continue
    if "$candidate" -hide_banner -filters 2>/dev/null | grep -q drawtext; then
      ffmpeg_bin=$candidate
      break
    fi
  done
fi

if ! "$ffmpeg_bin" -hide_banner -filters 2>/dev/null | grep -q drawtext; then
  echo "A drawtext-enabled ffmpeg build is required" >&2
  exit 1
fi
ffprobe_bin=$(dirname "$ffmpeg_bin")/ffprobe

"$ffmpeg_bin" -y \
  -i "$output_directory/terminal-conventional.mp4" \
  -i "$output_directory/terminal-weilliptic.mp4" \
  -i "$output_directory/product-conventional.webm" \
  -i "$output_directory/product-weilliptic.webm" \
  -i "$narration_file" \
  -/filter_complex "$script_directory/apta-product-proof-filter.txt" \
  -map "[vout]" \
  -map 4:a:0 \
  -filter:a "loudnorm=I=-16:LRA=11:TP=-1.5" \
  -c:v libx264 \
  -profile:v high \
  -preset medium \
  -crf 18 \
  -r 30 \
  -c:a aac \
  -b:a 192k \
  -ar 48000 \
  -movflags +faststart \
  -shortest \
  "$output_file"

"$ffprobe_bin" -v error \
  -show_entries format=duration,size \
  -show_entries stream=index,codec_name,width,height,r_frame_rate,sample_rate,channels \
  -of json \
  "$output_file"
