#!/usr/bin/env bash
# XB10k on Linux: builds each engine's game once, for run-all.sh.
#
#   build-linux.sh [axcenity] [godot] [unity] [unreal]   (all four by default)
#
# Everything but Axcenity's project is built outside the repository, in
# RUN_DIR (~/Projects/XB10k Linux):
#   axcenity  target/xb10k (generate.py) and target/release/axcenity-player
#   godot     RUN_DIR/godot/export-linux/XB10k.x86_64 (Godot 4.8, release template)
#   unity     RUN_DIR/unity/Builds/XB10k.x86_64 (URP, Vulkan; IL2CPP if its
#             Linux module is installed, else Mono: the build log says which)
#   unreal    RUN_DIR/unreal/Packaged/Linux/... (Shipping, the engine's bundled clang)
# Unity's editor runs headless with -nographics; Unreal's cook compiles every
# shader (all cores, a long while the first time).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
RUN_DIR="${RUN_DIR:-$HOME/Projects/XB10k Linux}"
GODOT="${GODOT:-$HOME/Applications/godot-4.8/godot}"
UNITY="${UNITY:-$HOME/Unity/Hub/Editor/6000.6.10f1/Editor/Unity}"
UNREAL_ENGINE="${UNREAL_ENGINE:-$HOME/Downloads/Linux_Unreal_Engine_5.9.0_preview-2}"
ENGINES=("$@")
[ ${#ENGINES[@]} -gt 0 ] || ENGINES=(axcenity godot unity unreal)
mkdir -p "$RUN_DIR"

for engine in "${ENGINES[@]}"; do
	echo "== $engine"
	case "$engine" in
	axcenity)
		(cd "$REPO" && python3 benchmarks/cross-engine/generate.py axcenity target/xb10k &&
			cargo build --release -j "${JOBS:-8}" -p axcenity-player)
		;;
	godot)
		mkdir -p "$RUN_DIR/godot"
		cp -r "$HERE/godot/." "$RUN_DIR/godot/"
		mkdir -p "$RUN_DIR/godot/export-linux"
		"$GODOT" --headless --path "$RUN_DIR/godot" --import > "$RUN_DIR/godot/import.log" 2>&1
		"$GODOT" --headless --path "$RUN_DIR/godot" --export-release Linux "$RUN_DIR/godot/export-linux/XB10k.x86_64" \
			> "$RUN_DIR/godot/export.log" 2>&1
		ls -la "$RUN_DIR/godot/export-linux"
		;;
	unity)
		mkdir -p "$RUN_DIR/unity"
		cp -r "$HERE/unity/Assets" "$HERE/unity/Packages" "$RUN_DIR/unity/"
		# The editor runs inside Unity Hub's flatpak, where its license is.
		flatpak run --command="$UNITY" com.unity.UnityHub -batchmode -nographics -quit -projectPath "$RUN_DIR/unity" \
			-executeMethod BuildXB10k.BuildLinux -logFile "$RUN_DIR/unity/build.log" || {
			grep -E 'error CS|Exception|XB10K' "$RUN_DIR/unity/build.log" | sort -u | head -40 >&2; exit 1; }
		grep XB10K_BUILD "$RUN_DIR/unity/build.log"
		;;
	unreal)
		mkdir -p "$RUN_DIR/unreal"
		cp -r "$HERE/unreal/XB10k.uproject" "$HERE/unreal/Source" "$HERE/unreal/Config" "$RUN_DIR/unreal/"
		"$UNREAL_ENGINE/Engine/Build/BatchFiles/RunUAT.sh" BuildCookRun -project="$RUN_DIR/unreal/XB10k.uproject" -noP4 \
			-platform=Linux -clientconfig=Shipping -build -cook -stage -pak -archive \
			-archivedirectory="$RUN_DIR/unreal/Packaged" -unattended -utf8output
		;;
	*) echo "unknown engine $engine" >&2; exit 2 ;;
	esac
done
