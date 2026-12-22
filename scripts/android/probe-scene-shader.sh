#!/usr/bin/env bash
# Finds which part of the scene shader a phone's graphics driver fails on:
# starts the installed game once per cut-down copy of the shader and says
# which copies get through graphics setup (docs/architecture/portability.md,
# "Starting the renderer").
#
#   scripts/android/probe-scene-shader.sh [--id APP_ID] [--out DIR]
#       [--variants FILE] [VARIANT...]
#
# The game must already be on the phone (scripts/android/build-apk.sh
# <project> --install), built from a commit that reads AXCENITY_SCENE_SHADER.
# Each copy has some functions stubbed to a zero return
# (scripts/shader-probe/stub.py); with no VARIANT named, every one in the
# list below runs, or in FILE (one `name:function,function` per line). Set ANDROID_SERIAL to choose a phone. The phone must stay
# unlocked.

set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
fail() { echo "probe-scene-shader: $*" >&2; exit 1; }

app_id="com.axcenity.hellopart" out="$repo/target/android/shader-probe" only=() list=""
while [ $# -gt 0 ]; do
    case "$1" in
        --id) app_id="$2"; shift 2 ;;
        --out) out="$2"; shift 2 ;;
        --variants) list="$2"; shift 2 ;;
        -h|--help) sed -n '2,/^$/p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) fail "unknown option $1" ;;
        *) only+=("$1"); shift ;;
    esac
done
adb="$(command -v adb || true)"
[ -n "$adb" ] || adb="${ANDROID_HOME:-$HOME/Android/Sdk}/platform-tools/adb"
[ -x "$adb" ] || fail "adb not found"
"$adb" shell pm path "$app_id" >/dev/null 2>&1 || fail "$app_id isn't installed"

# The variants: a short name, then the functions stubbed in it.
variants=(
    "v0:"
    "v1:vs_main,main_pixel"
    "v2:main_pixel"
    "v3:lit_pixel"
    "v4:shade_surface"
    "v5:toon_surface,skin_surface,hair_surface,cloth_surface,lit_thin_cloth,lit_leaf"
    "v6:weathered_lying,snow_glow"
    "v7:fogged"
    "v8:pixel_surface,with_parallax"
    "v9:screen_occlusion,see_through_specular"
    "v10:tile_lamps,lamp_slots,lamp_arrival,lightning_arrival,lightning_fill"
    "v11:sun_arrival_parts,micro_shadow"
    "v12:surroundings,ambient_specular_whole,coated_ambient,screen_bent_normal,screen_bounce,traced_reflected"
)

if [ -n "$list" ]; then
    [ -f "$list" ] || fail "$list doesn't exist"
    variants=()
    while IFS= read -r line; do
        [ -z "$line" ] || [[ "$line" == \#* ]] || variants+=("$line")
    done < "$list"
fi

# The scene shader is these files, in the order `SCENE_SHADER` in
# crates/render/src/renderer/gpu.rs puts them together.
mkdir -p "$out"
files="$(sed -n '/^pub(super) const SCENE_SHADER/,/^);/p' "$repo/crates/render/src/renderer/gpu.rs" \
    | sed -n 's/.*include_str!("\.\.\/\([a-z_]*\.wgsl\)").*/\1/p')"
[ -n "$files" ] || fail "couldn't find SCENE_SHADER's files in gpu.rs"
: > "$out/scene.wgsl"
for file in $files; do cat "$repo/crates/render/src/$file" >> "$out/scene.wgsl"; done

# Where the app can read a file: /data/local/tmp if Android lets it,
# else its own folder on shared storage.
folders=("/data/local/tmp/axp" "/sdcard/Android/data/$app_id/files")
summary="$out/summary.txt"
: > "$summary"
for entry in "${variants[@]}"; do
    name="${entry%%:*}" functions="${entry#*:}"
    if [ "${#only[@]}" -gt 0 ] && [[ " ${only[*]} " != *" $name "* ]]; then continue; fi
    stubbed=()
    [ -z "$functions" ] || IFS=',' read -r -a stubbed <<< "$functions"
    python3 "$repo/scripts/shader-probe/stub.py" "$out/scene.wgsl" "$out/$name.wgsl" ${stubbed[@]+"${stubbed[@]}"}
    result=""
    for folder in "${folders[@]}"; do
        "$adb" shell mkdir -p "$folder" >/dev/null 2>&1 || true
        "$adb" push -q "$out/$name.wgsl" "$folder/$name.wgsl" >/dev/null
        "$adb" shell chmod 755 "$folder" >/dev/null 2>&1 || true
        "$adb" shell chmod 644 "$folder/$name.wgsl" >/dev/null 2>&1 || true
        # Two properties: one holds at most 91 bytes.
        "$adb" shell setprop debug.axcenity.env "'AXCENITY_SCENE_SHADER=$folder/$name.wgsl'"
        "$adb" shell setprop debug.axcenity.env.1 "'RUST_LOG=info,wgpu_hal::vulkan=debug'"
        "$adb" shell am force-stop "$app_id"
        "$adb" logcat -c
        "$adb" shell am start -n "$app_id/android.app.NativeActivity" >/dev/null
        started=$(date +%s)
        result="no answer in 90 s"
        while [ $(( $(date +%s) - started )) -lt 90 ]; do
            sleep 2
            log="$("$adb" logcat -d 2>/dev/null | grep -E 'Axcenity|wgpu' || true)"
            if grep -q "could not read" <<< "$log"; then result="unreadable"; break; fi
            if grep -q "device was lost" <<< "$log"; then
                last="$(grep -o 'building [a-z]* pipeline Some("[^"]*")' <<< "$log" | tail -n 1)"
                result="LOST after $(( $(date +%s) - started )) s, last ${last:-pipeline unknown}"
                break
            fi
            if grep -q "graphics pipelines ready" <<< "$log"; then
                result="ok: $(grep -o 'graphics pipelines ready in [0-9]* ms' <<< "$log" | head -n 1)"
                break
            fi
            if ! "$adb" shell pidof "$app_id" >/dev/null 2>&1; then result="ended (see log)"; break; fi
        done
        printf '%s\n' "$log" > "$out/$name.log"
        [ "$result" = unreadable ] || break
    done
    line="$name ${functions:-(nothing stubbed)}: $result"
    echo "$line" | tee -a "$summary"
done
"$adb" shell am force-stop "$app_id"
"$adb" shell setprop debug.axcenity.env "''"
"$adb" shell setprop debug.axcenity.env.1 "''"
echo "== summary in $summary"
