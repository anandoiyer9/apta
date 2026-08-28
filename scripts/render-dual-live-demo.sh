#!/bin/sh
set -eu

script_directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$script_directory/.." && pwd)
output_directory=${1:-"$repository_root/artifacts/videos/apta-dual-live-2026-08-28"}
narration_file=${2:-"$output_directory/narration-deepgram-jupiter.mp3"}
output_file=${3:-"$output_directory/Apta-Conventional-vs-Weilliptic-Live-HD.mp4"}

ffmpeg -y \
  -i "$output_directory/conventional-live.webm" \
  -i "$output_directory/weilliptic-live.webm" \
  -i "$narration_file" \
  -filter_complex_script "$script_directory/apta-dual-live-filter.txt" \
  -map "[vout]" \
  -map 2:a:0 \
  -filter:a "atempo=1.10,loudnorm=I=-16:LRA=11:TP=-1.5" \
  -c:v libx264 \
  -profile:v high \
  -preset medium \
  -crf 18 \
  -r 30 \
  -c:a aac \
  -b:a 192k \
  -movflags +faststart \
  -shortest \
  "$output_file"

ffprobe -v error \
  -show_entries format=duration,size \
  -show_entries stream=index,codec_name,width,height,r_frame_rate \
  -of json \
  "$output_file"
