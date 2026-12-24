#!/bin/bash
# Rebuilds the rain beds in this folder from their CC0 recordings on
# Freesound (each file's source and licence are in sources.json). Needs
# curl and ffmpeg with libvorbis. Run from this folder: ./build.sh
#
# Each bed is a stretch of its recording, high-passed (the weather's own
# roar carries the lows), made to loop by crossfading its last two seconds
# into its first, matched in loudness (-28 dB mean, peaks capped at
# -1 dBFS) and encoded as stereo Ogg Vorbis q3 at 44.1 kHz.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
X=2

# bed NAME PREVIEW START LENGTH HIGHPASS
bed() {
  local name="$1" url="$2" start="$3" length="$4" hp="$5"
  local src="$work/$name.mp3" tmp="$work/$name.wav"
  if [ -n "${RAIN_CACHE:-}" ] && [ -f "$RAIN_CACHE/${url##*/}" ]; then
    cp "$RAIN_CACHE/${url##*/}" "$src"
  else
    curl -sSfL -o "$src" "$url"
  fi
  # The loop: the stretch from X seconds in, its last X seconds crossfaded
  # into the stretch's first X, so it ends where it begins. A second of
  # recording before each part lets the high-pass settle.
  local one pre two
  one=$(python3 -c "print($start + $X - 1)")
  pre=$(python3 -c "print(min(1.0, $start))")
  two=$(python3 -c "print($start - min(1.0, $start))")
  local prep="aresample=44100,aformat=sample_fmts=fltp:channel_layouts=stereo,highpass=f=$hp,highpass=f=$hp"
  ffmpeg -v error -y -ss "$one" -t "$(python3 -c "print($length + 1)")" -i "$src" \
    -ss "$two" -t "$(python3 -c "print($pre + $X)")" -i "$src" -filter_complex "\
[0:a]$prep,atrim=start=1,asetpts=N/SR/TB[one];\
[1:a]$prep,atrim=start=$pre,asetpts=N/SR/TB[two];\
[one][two]acrossfade=d=$X:c1=qsin:c2=qsin[out]" -map "[out]" "$tmp"
  local stats peak mean gain
  stats=$(ffmpeg -v info -i "$tmp" -af volumedetect -f null - 2>&1)
  peak=$(sed -n 's/.*max_volume: \(-\?[0-9.]*\) dB.*/\1/p' <<<"$stats")
  mean=$(sed -n 's/.*mean_volume: \(-\?[0-9.]*\) dB.*/\1/p' <<<"$stats")
  gain=$(python3 -c "print(min(-1.0 - $peak, -28.0 - $mean))")
  ffmpeg -v error -y -i "$tmp" -af "volume=${gain}dB" -c:a libvorbis -q:a 3 "$here/$name.ogg"
}

P=https://cdn.freesound.org/previews
# Each recording's Freesound page is in sources.json.
# Encoding again gives different bytes for the same sound: rebuild only
# the beds you change, and commit only those.
bed hard "$P/527/527498_288104-hq.mp3" 0 25 120
bed metal "$P/521/521773_129727-hq.mp3" 60 30 120
bed glass "$P/523/523405_8448725-hq.mp3" 100 30 200
bed glass_inside "$P/243/243781_997601-hq.mp3" 0 30 200
bed wood "$P/870/870825_18412227-hq.mp3" 76 30 120
bed water "$P/572/572429_97550-hq.mp3" 190 30 120
