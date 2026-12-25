#!/bin/bash
# Installs or updates Axcenity Editor on a Mac from the Terminal:
#
#   curl -fsSL https://raw.githubusercontent.com/Axcenity-Studios/Axcenity-Engine/main/packaging/macos/install.sh | bash
#
# The editor isn't signed by Apple (no Developer ID, no notarization), so a
# disk image a browser downloads opens with "Apple could not verify..." and
# has to be allowed by hand. Gatekeeper only checks files that carry the
# quarantine mark, which browsers, Mail and AirDrop add and curl doesn't, so
# the copy this script installs opens like any other app. The app is still
# signed ad hoc, which Apple Silicon needs to run it at all.
#
# What it does: finds the newest release on GitHub (or the one given with
# --version), downloads its macOS disk image with curl, checks it against the
# release's SHA256SUMS.txt, copies Axcenity Editor.app into /Applications
# (or ~/Applications when /Applications isn't writable), and opens it.
# Run it again to update. Nothing else on the computer is changed.
#
# Options: --version 0.4.0-alpha.1   install that release instead of the newest
#          --dest FOLDER              install into FOLDER instead
#          --no-open                  don't open the editor when it's done
set -euo pipefail

REPO="Axcenity-Studios/Axcenity-Engine"
APP_NAME="Axcenity Editor.app"
VERSION=""
DEST=""
OPEN=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version) VERSION="${2:?--version needs a version, like 0.4.0-alpha.1}"; shift 2 ;;
    --version=*) VERSION="${1#--version=}"; shift ;;
    --dest) DEST="${2:?--dest needs a folder}"; shift 2 ;;
    --dest=*) DEST="${1#--dest=}"; shift ;;
    --no-open) OPEN=0; shift ;;
    -h|--help) echo "Installs or updates Axcenity Editor. Options: --version 0.4.0-alpha.1, --dest FOLDER, --no-open"; exit 0 ;;
    *) echo "Unknown option: $1 (try --help)" >&2; exit 2 ;;
  esac
done

say() { printf '\033[1m==>\033[0m %s\n' "$*"; }
fail() { printf 'Axcenity install: %s\n' "$*" >&2; exit 1; }

[[ "$(uname -s)" == "Darwin" ]] || fail "this script is for macOS. Other systems: https://github.com/$REPO/blob/main/docs/project/install.md"
major="$(sw_vers -productVersion | cut -d. -f1)"
[[ "$major" -ge 11 ]] || fail "Axcenity needs macOS 11 Big Sur or newer (this Mac has $(sw_vers -productVersion))."

# The newest release first: GitHub lists releases newest first, and every
# Axcenity release so far is a pre-release, which /releases/latest skips.
VERSION="${VERSION#v}"
if [[ -n "$VERSION" ]]; then
  api="https://api.github.com/repos/$REPO/releases/tags/v$VERSION"
else
  api="https://api.github.com/repos/$REPO/releases?per_page=10"
fi
say "Looking for ${VERSION:-the newest} Axcenity release"
listing="$(curl -fsSL -H "Accept: application/vnd.github+json" "$api")" \
  || fail "couldn't reach GitHub ($api). Check the internet connection, or the version number."
urls="$(printf '%s\n' "$listing" | tr ',' '\n' | sed -n 's/.*"browser_download_url": *"\([^"]*\)".*/\1/p')"
dmg_url="$(printf '%s\n' "$urls" | grep -m1 -- '-macos-universal\.dmg$' || true)"
[[ -n "$dmg_url" ]] || fail "no macOS disk image found on ${VERSION:+v$VERSION}${VERSION:-the newest releases}."
sums_url="${dmg_url%/*}/SHA256SUMS.txt"
dmg_name="${dmg_url##*/}"
found="${dmg_name#AxcenityEditor-}"; found="${found%-macos-universal.dmg}"

work="$(mktemp -d -t axcenity-install)"
mount="$work/mount"
cleanup() {
  if [[ -d "$mount" ]] && mount | grep -q " on $mount "; then
    hdiutil detach -quiet "$mount" || hdiutil detach -quiet -force "$mount" || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT

say "Downloading Axcenity Editor $found"
# A progress bar in a terminal; quiet in a log, where it would print a line per update.
if [[ -t 2 ]]; then progress=(--progress-bar); else progress=(-sS); fi
curl -fL "${progress[@]}" -o "$work/$dmg_name" "$dmg_url" || fail "the download failed ($dmg_url)."
curl -fsSL -o "$work/SHA256SUMS.txt" "$sums_url" || fail "couldn't download the release's SHA256SUMS.txt."

say "Checking the download"
want="$(awk -v name="$dmg_name" '$2 == name || $2 == "*" name { print $1; exit }' "$work/SHA256SUMS.txt")"
[[ -n "$want" ]] || fail "SHA256SUMS.txt doesn't list $dmg_name."
have="$(shasum -a 256 "$work/$dmg_name" | awk '{ print $1 }')"
[[ "$have" == "$want" ]] || fail "the disk image doesn't match SHA256SUMS.txt (got $have, expected $want). Nothing was installed."

# The disk image asks to accept the Apache License 2.0 (the same one the
# window shows); hdiutil pages it and waits for an answer, "Y" accepts.
say "Opening the disk image (Axcenity is free and open source under the Apache License 2.0)"
mkdir -p "$mount"
printf 'Y\n' | PAGER=cat hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$mount" "$work/$dmg_name" >/dev/null \
  || fail "couldn't open the disk image."
[[ -d "$mount/$APP_NAME" ]] || fail "the disk image has no $APP_NAME."

if [[ -n "$DEST" ]]; then
  dest="$DEST"
  mkdir -p "$dest"
elif [[ -w /Applications ]]; then
  dest="/Applications"
else
  dest="$HOME/Applications"
  mkdir -p "$dest"
fi
target="$dest/$APP_NAME"

if pgrep -x axcenity-editor >/dev/null; then
  fail "Axcenity Editor is open. Save your work, quit it, then run this again."
fi

say "Installing into $dest"
if [[ -e "$target" ]]; then
  rm -rf "$target" || fail "couldn't replace the old $target."
fi
ditto "$mount/$APP_NAME" "$target" || fail "couldn't copy the app into $dest."
# curl leaves no quarantine mark; clear one in case the copy picked it up
# (a disk image a browser downloaded earlier, an old copy, a synced folder).
xattr -dr com.apple.quarantine "$target" 2>/dev/null || true
codesign --verify --deep "$target" 2>/dev/null \
  || fail "the installed app's signature doesn't check out; reinstall or report it at https://github.com/$REPO/issues."

hdiutil detach -quiet "$mount" || true
say "Axcenity Editor $found is installed: $target"
echo "    Run this command again to update. To remove it, drag it from $dest to the Bin."
echo "    Updating or removing the app never touches your projects or settings."

if [[ "$OPEN" -eq 1 ]]; then
  open "$target"
fi
