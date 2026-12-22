#!/bin/sh
# Makes the Godot 4.8 port of Desert Homestead from the engine's dump, and
# exports its Linux release build.
#
#   godot/setup.sh prepare|import|export|all [project folder]
#
# prepare  prepare.py: the dump's `godot` folder (models, meshes, instances,
#          terrain chunks and weights)
# import   copies the project's settings and scripts in, stages the images
#          and the instances (stage.py), runs Godot's own import of the
#          images (BC7, BC5 for normal maps) and then import.gd: materials,
#          meshes, terrains, the look and the scene
# export   the release build, Build/DesertHomesteadGodot.x86_64
#
# The project (default ~/Projects/Godot Projects/Desert Homestead Godot)
# is not in the repository; the dump is HOMESTEAD_DUMP (default the Unity
# port's Dump folder) and Godot is GODOT (~/Applications/godot-4.8/godot).
# Every step runs Godot headless: no window and no GPU.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
STEP=${1:-all}
PROJECT=${2:-"$HOME/Projects/Godot Projects/Desert Homestead Godot"}
DUMP=${HOMESTEAD_DUMP:-"$HOME/Projects/Unity Projects/Desert Homestead HDRP/Dump"}
GODOT=${GODOT:-"$HOME/Applications/godot-4.8/godot"}
LOGS="$PROJECT/Logs"

prepare() {
    python3 "$HERE/prepare.py" "$DUMP"
}

import() {
    mkdir -p "$PROJECT/homestead" "$LOGS"
    cp "$HERE/project/project.godot" "$HERE/project/export_presets.cfg" "$PROJECT/"
    cp "$HERE/project/homestead/"*.gd "$HERE/project/homestead/"*.gdshader "$HERE/project/homestead/"*.gdshaderinc "$PROJECT/homestead/"
    python3 "$HERE/stage.py" "$DUMP" "$PROJECT"
    "$GODOT" --headless --path "$PROJECT" --import > "$LOGS/import-images.log" 2>&1 || {
        echo "Godot's import failed: see $LOGS/import-images.log" >&2; tail -20 "$LOGS/import-images.log" >&2; exit 1; }
    "$GODOT" --headless --path "$PROJECT" --script res://homestead/import.gd -- "$DUMP" > "$LOGS/import.log" 2>&1 || {
        echo "import.gd failed: see $LOGS/import.log" >&2; grep -E 'ERROR|HOMESTEAD' "$LOGS/import.log" | head -40 >&2; exit 1; }
    grep -E 'HOMESTEAD|ERROR' "$LOGS/import.log" | sort | uniq -c | sort -rn | head -40
    # A second pass imports what import.gd wrote (the scene's resources).
    "$GODOT" --headless --path "$PROJECT" --import >> "$LOGS/import-images.log" 2>&1
}

export_build() {
    mkdir -p "$PROJECT/Build" "$LOGS"
    "$GODOT" --headless --path "$PROJECT" --export-release Linux "$PROJECT/Build/DesertHomesteadGodot.x86_64" > "$LOGS/export.log" 2>&1 || {
        echo "export failed: see $LOGS/export.log" >&2; tail -20 "$LOGS/export.log" >&2; exit 1; }
    ls -la "$PROJECT/Build"
}

case "$STEP" in
    prepare) prepare ;;
    import) import ;;
    export) export_build ;;
    all) prepare; import; export_build ;;
    *) echo "prepare, import, export or all" >&2; exit 1 ;;
esac
