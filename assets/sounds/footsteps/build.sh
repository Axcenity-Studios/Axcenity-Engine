#!/bin/bash
# Rebuilds the footstep takes in this folder from their CC0 sources and
# writes sources.json (each file's source and licence). Needs git, ffmpeg
# with libvorbis, and python3. Run from this folder: ./build.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Both mirrors pinned to the commits the takes were made from.
git clone -q --filter=blob:none --no-checkout https://github.com/lavenderdotpet/CC0-Public-Domain-Sounds "$work/lav"
git -C "$work/lav" sparse-checkout set --no-cone /kenney_impactsounds/ /kenney_rpgaudio/ /100-cc0-sfx-2/ /25-CC0-mud-sfx/ /40-cc0-water-splash-slime-sfx/
git -C "$work/lav" checkout -q f2b6264f9ab89fabc266914c3654685d68c5a39b
git clone -q --filter=blob:none --no-checkout https://github.com/luanti-org/minetest_game "$work/luanti"
git -C "$work/luanti" sparse-checkout set mods/default/sounds
git -C "$work/luanti" checkout -q 9e895af6e9feb98332fa1a778001442f5669bc20

# prep SRC NAME: trims leading and trailing silence, mixes to mono 44.1 kHz,
# matches loudness (-20 dB mean, peaks capped at -1 dBFS), fades out the
# last 15 ms and encodes Ogg Vorbis q5 as NAME.ogg.
prep() {
  local src="$1" dst="$here/$2.ogg" tmp="$work/take.wav"
  ffmpeg -v error -y -i "$src" -ac 1 -ar 44100 -af "silenceremove=start_periods=1:start_threshold=-48dB:start_silence=0.004,areverse,silenceremove=start_periods=1:start_threshold=-60dB:start_silence=0.02,areverse" "$tmp"
  local stats peak mean gain dur fade
  stats=$(ffmpeg -v info -i "$tmp" -af volumedetect -f null - 2>&1)
  peak=$(sed -n 's/.*max_volume: \(-\?[0-9.]*\) dB.*/\1/p' <<<"$stats")
  mean=$(sed -n 's/.*mean_volume: \(-\?[0-9.]*\) dB.*/\1/p' <<<"$stats")
  gain=$(python3 -c "print(min(-1.0 - $peak, -20.0 - $mean))")
  dur=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$tmp")
  fade=$(python3 -c "print(max(0.0, $dur - 0.015))")
  ffmpeg -v error -y -i "$tmp" -af "volume=${gain}dB,afade=t=out:st=${fade}:d=0.015" -c:a libvorbis -q:a 5 "$dst"
  echo "$2|$1" >> "$work/map.txt"
}
nn() { printf %02d "$1"; }
L="$work/lav"; M="$work/luanti/mods/default/sounds"; K="$L/kenney_impactsounds/Audio"
for i in 0 1 2 3 4; do
  n=$(nn $((i + 1)))
  prep "$K/footstep_concrete_00$i.ogg" "concrete_$n"
  prep "$K/footstep_wood_00$i.ogg" "wood_$n"
  prep "$K/footstep_grass_00$i.ogg" "grass_$n"
  prep "$K/footstep_carpet_00$i.ogg" "fabric_$n"
  prep "$K/footstep_snow_00$i.ogg" "snow_$n"
done
for i in 1 2 3 4; do prep "$L/100-cc0-sfx-2/sfx100v2_footstep_wood_0$i.ogg" "wood_$(nn $((i + 5)))"; done
for i in 1 2 3 4 5; do prep "$M/default_snow_footstep.$i.ogg" "snow_$(nn $((i + 5)))"; done
for i in 1 2 3; do
  prep "$M/default_sand_footstep.$i.ogg" "sand_0$i"
  prep "$M/default_metal_footstep.$i.ogg" "metal_0$i"
  prep "$M/default_gravel_dug.$i.ogg" "gravel_0$i"
  prep "$L/100-cc0-sfx-2/sfx100v2_footstep_wet_0$i.ogg" "wet_0$i"
done
for i in 1 2; do prep "$M/default_gravel_dig.$i.ogg" "gravel_0$((i + 3))"; done
for i in 0 1 2 3 4 5 6 7 8 9; do prep "$L/kenney_rpgaudio/Audio/footstep0$i.ogg" "dirt_$(nn $((i + 1)))"; done
n=1; for s in 06 09 10 14 15; do prep "$L/40-cc0-water-splash-slime-sfx/splash_$s.ogg" "splash_0$n"; n=$((n + 1)); done
n=1; for s in 01 05 06 08 09; do prep "$L/25-CC0-mud-sfx/mud_$s.ogg" "mud_0$n"; n=$((n + 1)); done
python3 -I "$here/sources.py" "$work/map.txt" "$here/sources.json"
