#!/bin/bash
# Rebuilds the hit takes in this folder from their CC0 source and writes
# sources.json (each file's source and licence). Needs git, ffmpeg with
# libvorbis, and python3. Run from this folder: ./build.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# The mirror pinned to the commit the takes were made from.
git clone -q --filter=blob:none --no-checkout https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds "$work/lav"
git -C "$work/lav" sparse-checkout set --no-cone /kenney_impactsounds/
git -C "$work/lav" checkout -q f2b6264f9ab89fabc266914c3654685d68c5a39b

# prep SRC NAME CUTOFF: trims leading and trailing silence, mixes to mono
# 44.1 kHz, rolls off the top above CUTOFF Hz (a blow on a body is dull,
# not a film's crack), matches loudness (-20 dB mean, peaks capped at
# -1 dBFS), fades out the last 15 ms and encodes Ogg Vorbis q5 as NAME.ogg.
prep() {
  local src="$1" dst="$here/$2.ogg" cutoff="$3" tmp="$work/take.wav"
  ffmpeg -v error -y -i "$src" -ac 1 -ar 44100 -af "silenceremove=start_periods=1:start_threshold=-48dB:start_silence=0.004,areverse,silenceremove=start_periods=1:start_threshold=-60dB:start_silence=0.02,areverse,lowpass=f=${cutoff}:p=2" "$tmp"
  local stats peak mean gain dur fade
  stats=$(ffmpeg -v info -i "$tmp" -af volumedetect -f null - 2>&1)
  peak=$(sed -n 's/.*max_volume: \(-\?[0-9.]*\) dB.*/\1/p' <<<"$stats")
  mean=$(sed -n 's/.*mean_volume: \(-\?[0-9.]*\) dB.*/\1/p' <<<"$stats")
  gain=$(python3 -c "print(min(-1.0 - $peak, -20.0 - $mean))")
  dur=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$tmp")
  fade=$(python3 -c "print(max(0.0, $dur - 0.015))")
  ffmpeg -v error -y -i "$tmp" -af "volume=${gain}dB,afade=t=out:st=${fade}:d=0.015" -c:a libvorbis -q:a 5 "$dst"
  echo "$2|$1|$cutoff" >> "$work/map.txt"
}
K="$work/lav/kenney_impactsounds/Audio"
for i in 0 1 2 3 4; do
  n=$(printf %02d $((i + 1)))
  prep "$K/impactSoft_medium_00$i.ogg" "light_$n" 4000
  prep "$K/impactPunch_medium_00$i.ogg" "body_$n" 3000
  prep "$K/impactPunch_heavy_00$i.ogg" "heavy_$n" 2500
  prep "$K/impactSoft_heavy_00$i.ogg" "fall_$n" 3000
done
python3 -I "$here/sources.py" "$work/map.txt" "$here/sources.json"
