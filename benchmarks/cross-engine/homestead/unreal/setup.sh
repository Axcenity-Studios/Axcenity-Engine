#!/usr/bin/env bash
# Builds Desert Homestead's Unreal Engine 5 port from the engine's dump.
#
#   unreal/setup.sh prepare   the dump's unreal/ folder (prepare.py)
#   unreal/setup.sh import    copies the sources in, builds the editor and
#                             imports the dump (an editor window opens, imports,
#                             saves and quits: the landscapes need a rendering editor)
#   unreal/setup.sh package   the packaged Shipping build in Build/ (cooks every shader)
#   unreal/setup.sh all       the three
#   unreal/setup.sh rt        the ray traced build: its own project
#                             (HOMESTEAD_UNREAL_RT, ~/Projects/Unreal Projects/
#                             Desert Homestead UE RT) with Config/RayTracing.ini
#                             merged into its DefaultEngine.ini, imported with
#                             distance fields (-HomesteadRayTracing) and packaged
#                             into its Build/. The raster project is not touched.
#
# The project lives outside the repository, beside the Unity port:
# HOMESTEAD_UNREAL (~/Projects/Unreal Projects/Desert Homestead UE), with the
# engine at UNREAL_ENGINE (~/Downloads/Linux_Unreal_Engine_5.9.0_preview-2)
# and the dump at HOMESTEAD_DUMP (the Unity port's Dump folder).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
PROJECT="${HOMESTEAD_UNREAL:-$HOME/Projects/Unreal Projects/Desert Homestead UE}"
ENGINE="${UNREAL_ENGINE:-$HOME/Downloads/Linux_Unreal_Engine_5.9.0_preview-2}"
DUMP="${HOMESTEAD_DUMP:-$HOME/Projects/Unity Projects/Desert Homestead HDRP/Dump}"
if [ "${1:-all}" = rt ]; then
	PROJECT="${HOMESTEAD_UNREAL_RT:-$HOME/Projects/Unreal Projects/Desert Homestead UE RT}"
	IMPORT_FLAGS=(-HomesteadRayTracing)
else
	IMPORT_FLAGS=()
fi
UPROJECT="$PROJECT/HomesteadUE.uproject"

# Copies the port's sources and config into the project; for the ray traced
# build, RayTracing.ini's keys replace (or join) DefaultEngine.ini's.
copy_in() {
	mkdir -p "$PROJECT"
	cp -r "$HERE/HomesteadUE.uproject" "$HERE/Source" "$HERE/Config" "$PROJECT/"
	rm -f "$PROJECT/Config/RayTracing.ini"
	if [ ${#IMPORT_FLAGS[@]} -gt 0 ]; then
		python3 -I "$HERE/merge_ini.py" "$PROJECT/Config/DefaultEngine.ini" "$HERE/Config/RayTracing.ini"
	fi
}

prepare() {
	python3 -I "$HERE/prepare.py" "$DUMP"
}

import() {
	copy_in
	"$ENGINE/Engine/Build/BatchFiles/Linux/Build.sh" HomesteadUEEditor Linux Development -Project="$UPROJECT" -WaitMutex
	# What an earlier import made goes, so nothing of it is kept by name.
	rm -rf "$PROJECT/Content/Homestead"
	mkdir -p "$PROJECT/Saved"
	"$ENGINE/Engine/Binaries/Linux/UnrealEditor" "$UPROJECT" -HomesteadImport="$DUMP" "${IMPORT_FLAGS[@]}" \
		-unattended -nosplash -nopause -stdout -FullStdOutLogOutput | tee "$PROJECT/Saved/import.log" | grep HOMESTEAD_IMPORT
}

package() {
	copy_in
	"$ENGINE/Engine/Build/BatchFiles/RunUAT.sh" BuildCookRun -project="$UPROJECT" -noP4 -platform=Linux \
		-clientconfig=Shipping -build -cook -stage -pak -archive -archivedirectory="$PROJECT/Build" -unattended -utf8output
}

case "${1:-all}" in
	prepare) prepare ;;
	import) import ;;
	package) package ;;
	all) prepare; import; package ;;
	rt) import; package ;;
	*) echo "unreal/setup.sh prepare|import|package|all|rt" >&2; exit 2 ;;
esac
