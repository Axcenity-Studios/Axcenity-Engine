#!/usr/bin/env bash
# XB10k on Linux, the twin of run-all.ps1: times Axcenity, Godot, Unity and
# Unreal, each run pinned to the same cores (CORES, the 9950X3D's V-cache
# cores as homestead/run.py pins them), writes every run's log to
# logs/linux/<engine>-<n>.log beside this script, and prints collect.py's
# table at the end.
#
#   run-all.sh                      # 3 runs each
#   RUNS=1 run-all.sh godot unity   # a quick check of two
#   SMOKE=1 run-all.sh              # one short run each: the checksum and
#                                   # that a result comes out, not for timing
#   MUTTER=1 run-all.sh             # each run on its own headless mutter whose
#                                   # virtual monitor makes the picture exactly
#                                   # 1920 x 1080 (as homestead/run.py --mutter)
#
# Build each engine's game first: build-linux.sh. Every window is a
# Wayland window (as the Homestead runs), 1920 x 1080, vsync off. Unreal is
# run twice, its defaults (Lumen, virtual shadow maps, TSR) and "simple"
# (unreal/README.md). Nothing else should be building or benchmarking
# while it runs, and keep the window in front: a covered Wayland window is
# not given frames.
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
RUN_DIR="${RUN_DIR:-$HOME/Projects/XB10k Linux}"
RUNS="${RUNS:-3}"
CORES="${CORES:-0-7,16-23}"
SMOKE="${SMOKE:-}"
LOGS="$HERE/logs/linux${SMOKE:+-smoke}"
ENGINES=("$@")
[ ${#ENGINES[@]} -gt 0 ] || ENGINES=(axcenity godot unity unreal unreal-simple)
[ -z "$SMOKE" ] || RUNS=1
mkdir -p "$LOGS"
UNREAL_GAME="$RUN_DIR/unreal/Packaged/Linux"
UNREAL_SIMPLE="r.DynamicGlobalIlluminationMethod=0,r.ReflectionMethod=2,r.Shadow.Virtual.Enable=0,r.AntiAliasingMethod=2"

MUTTER="${MUTTER:-}"
MUTTER_CORES="${MUTTER_CORES:-8-15,24-31}"
# Axcenity's and Unity's windows have a 35-pixel title bar; Godot's and
# Unreal's none (a window as large as its monitor is made the monitor's size).
BAR=35

pinned() {
	if [ -z "$MUTTER" ]; then
		taskset -c "$CORES" "$@"
		return
	fi
	local socket="axc-xb10k-$$-$RANDOM"
	dbus-run-session -- sh -c '
		S=$1; B=$2; C=$3; MC=$4; shift 4
		taskset -c "$MC" mutter --headless --wayland --no-x11 --wayland-display "$S" --virtual-monitor 1920x$((1080 + B)) >/dev/null 2>&1 & M=$!
		for i in $(seq 150); do [ -S "$XDG_RUNTIME_DIR/$S" ] && break; sleep 0.1; done
		WAYLAND_DISPLAY="$S" DISPLAY= taskset -c "$C" "$@"; RC=$?
		kill $M; wait $M 2>/dev/null; exit $RC' sh "$socket" "$BAR" "$CORES" "$MUTTER_CORES" "$@"
}

check() {
	local log="$1"
	local sum result
	sum=$(grep -q "XB10K_CHECK count=10000 sum=98894.50" "$log" && echo ok || echo MISSING)
	result=$( (grep -q "XB10K_RESULT {" "$log" || grep -q '^{"host"' "$log") && echo ok || echo MISSING)
	echo "  $(basename "$log"): checksum $sum, result $result"
}

run_axcenity() {
	local log="$LOGS/axcenity-$1.log" frames=600
	[ -z "$SMOKE" ] || frames=60
	[ -x "$REPO/target/release/axcenity-player" ] && [ -d "$REPO/target/xb10k" ] || { echo "build-linux.sh axcenity first" >&2; return 1; }
	(cd "$REPO" && AXCENITY_VSYNC=off AXCENITY_WINDOW_SIZE=1920x1080 AXCENITY_SAVE_DIR="$REPO/target/xb10k/save" \
		pinned target/release/axcenity-player target/xb10k --bench "$frames") > "$log" 2>&1
	# The checksum is printed by the game's test (check.server.lua) and by the player's log.
	check "$log"
}

run_godot() {
	local exe="$RUN_DIR/godot/export-linux/XB10k.x86_64" log="$LOGS/godot-$1.log"
	[ -x "$exe" ] || { echo "build-linux.sh godot first" >&2; return 1; }
	(cd "$(dirname "$exe")" && BAR=0 pinned "$exe" --display-driver wayland --fixed-fps 60 --resolution 1920x1080) > "$log" 2>&1
	check "$log"
}

run_unity() {
	local exe="$RUN_DIR/unity/Builds/XB10k.x86_64" log="$LOGS/unity-$1.log"
	[ -x "$exe" ] || { echo "build-linux.sh unity first" >&2; return 1; }
	(cd "$(dirname "$exe")" && SDL_VIDEODRIVER=wayland pinned "$exe" -logFile "$log") > "$LOGS/unity-$1.stdout.txt" 2>&1
	rm -f "$LOGS/unity-$1.stdout.txt"
	check "$log"
}

run_unreal() {
	local profile="$1" n="$2"
	local log="$LOGS/unreal${profile:+-$profile}-$n.log"
	local exe
	exe=$(find "$UNREAL_GAME" -name 'XB10k-Linux-Shipping' -type f 2>/dev/null | head -1)
	[ -n "$exe" ] || { echo "build-linux.sh unreal first" >&2; return 1; }
	local project_dir="$UNREAL_GAME/XB10k"
	rm -f "$project_dir/xb10k-result.json" "$project_dir/xb10k-check.txt"
	local extra=()
	# -dpcvars for a Development build; a Shipping build ignores it and the
	# game reads -xb10k-cvars itself.
	[ "$profile" = simple ] && extra=(-dpcvars="$UNREAL_SIMPLE" -xb10k-cvars="$UNREAL_SIMPLE")
	SDL_VIDEODRIVER=wayland BAR=0 pinned "$exe" -windowed -ResX=1920 -ResY=1080 -benchmark -fps=60 -nosound -nosplash -unattended \
		"${extra[@]}" > "$log" 2>&1
	# A Shipping build keeps no log of its own: its two files go in.
	[ -f "$project_dir/xb10k-check.txt" ] && cat "$project_dir/xb10k-check.txt" >> "$log"
	[ -f "$project_dir/xb10k-result.json" ] && echo "XB10K_RESULT $(cat "$project_dir/xb10k-result.json")" >> "$log"
	check "$log"
}

for engine in "${ENGINES[@]}"; do
	for n in $(seq 1 "$RUNS"); do
		echo "$engine run $n of $RUNS"
		case "$engine" in
		axcenity) run_axcenity "$n" ;;
		godot) run_godot "$n" ;;
		unity) run_unity "$n" ;;
		unreal) run_unreal "" "$n" ;;
		unreal-simple) run_unreal simple "$n" ;;
		*) echo "unknown engine $engine" >&2; exit 2 ;;
		esac
		sleep 3
	done
done

python3 "$HERE/collect.py" "$LOGS"/*.log
