#!/usr/bin/env bash
# Builds Desert Homestead's Unreal Engine 5 port from the engine's dump.
#
#   unreal/setup.sh prepare   the dump's unreal/ folder (prepare.py)
#   unreal/setup.sh import    copies the sources in, builds the editor and
#                             imports the dump (an editor window opens, imports,
#                             saves and quits: the landscapes need a rendering editor)
#   unreal/setup.sh package   the packaged Shipping build in Build/ (cooks every shader)
#   unreal/setup.sh all       the three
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
UPROJECT="$PROJECT/HomesteadUE.uproject"

prepare() {
	python3 -I "$HERE/prepare.py" "$DUMP"
}

import() {
	mkdir -p "$PROJECT"
	cp -r "$HERE/HomesteadUE.uproject" "$HERE/Source" "$HERE/Config" "$PROJECT/"
	"$ENGINE/Engine/Build/BatchFiles/Linux/Build.sh" HomesteadUEEditor Linux Development -Project="$UPROJECT" -WaitMutex
	# What an earlier import made goes, so nothing of it is kept by name.
	rm -rf "$PROJECT/Content/Homestead"
	"$ENGINE/Engine/Binaries/Linux/UnrealEditor" "$UPROJECT" -HomesteadImport="$DUMP" \
		-unattended -nosplash -nopause -stdout -FullStdOutLogOutput | tee "$PROJECT/Saved/import.log" | grep HOMESTEAD_IMPORT
}

package() {
	cp -r "$HERE/Source" "$HERE/Config" "$PROJECT/"
	"$ENGINE/Engine/Build/BatchFiles/RunUAT.sh" BuildCookRun -project="$UPROJECT" -noP4 -platform=Linux \
		-clientconfig=Shipping -build -cook -stage -pak -archive -archivedirectory="$PROJECT/Build" -unattended -utf8output
}

case "${1:-all}" in
	prepare) prepare ;;
	import) import ;;
	package) package ;;
	all) prepare; import; package ;;
	*) echo "unreal/setup.sh prepare|import|package|all" >&2; exit 2 ;;
esac
