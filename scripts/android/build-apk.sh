#!/usr/bin/env bash
# Builds an Android app (.apk) of an Axcenity game, and optionally installs
# and starts it on a phone over USB (cross-platform expansion AXP2;
# docs/architecture/portability.md, "Android").
#
#   scripts/android/build-apk.sh <project folder | game.axgame> [options]
#
#   --out DIR            where the app goes (default target/android/<app id>)
#   --id ID              the app's ID (default com.axcenity.<project name>)
#   --name NAME          the name under its icon (default the project's name)
#   --abi LIST           arm64 (phones, the default), x86_64 (the emulator),
#                        or both: arm64,x86_64
#   --orientation O      landscape (default), portrait or any
#   --version-code N     Android's version number (default 1); a newer
#                        build installed over an older one needs a higher one
#   --version-name TEXT  the version people see (default 1.0)
#   --debug              a debug build of the engine (default release)
#   --install            install it on the phone (adb install -r)
#   --run                install it, start it and follow its log
#   --args "FLAGS"       with --run: the player's flags for this start
#                        (--dev, --bench, --quality low...), through the
#                        debug.axcenity.args system property
#   --env "NAME=value"   with --run: environment variables for this start
#                        (RUST_LOG=info...), through debug.axcenity.env
#
# Needs, on the computer that builds:
#   - rustup target add aarch64-linux-android (and x86_64-linux-android)
#   - the Android NDK: ANDROID_NDK_HOME, or the newest ndk/<version> in the SDK
#   - the Android SDK (ANDROID_HOME or ANDROID_SDK_ROOT) with build-tools
#     (aapt2, zipalign, apksigner) and one platforms/android-<N> (N 29 or
#     later): sdkmanager "build-tools;36.0.0" "platforms;android-36" "ndk;28.2.13676358"
#   - Java's keytool (to make the debug signing key) and zip
#   - adb (the SDK's platform-tools) for --install and --run
#
# Signing: a debug key at ~/.android/debug.keystore (Android's usual one,
# made here if missing). For a key of your own set ANDROID_KEYSTORE,
# ANDROID_KEY_ALIAS and ANDROID_KEYSTORE_PASS. Keys stay out of the
# repository.

set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"

fail() { echo "build-apk: $*" >&2; exit 1; }

input="" out="" app_id="" label="" abis="arm64" orientation="landscape"
version_code=1 version_name="1.0" profile="release" install=0 run=0 run_args="" run_env=""
while [ $# -gt 0 ]; do
    case "$1" in
        --out) out="$2"; shift 2 ;;
        --id) app_id="$2"; shift 2 ;;
        --name) label="$2"; shift 2 ;;
        --abi) abis="$2"; shift 2 ;;
        --orientation) orientation="$2"; shift 2 ;;
        --version-code) version_code="$2"; shift 2 ;;
        --version-name) version_name="$2"; shift 2 ;;
        --debug) profile="debug"; shift ;;
        --install) install=1; shift ;;
        --run) install=1; run=1; shift ;;
        --args) run_args="$2"; shift 2 ;;
        --env) run_env="$2"; shift 2 ;;
        -h|--help) sed -n '2,/^$/p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) fail "unknown option $1 (--help lists them)" ;;
        *) [ -z "$input" ] || fail "one project or game at a time"; input="$1"; shift ;;
    esac
done
[ -n "$input" ] || fail "name a project folder or a .axgame file (--help for more)"
[ -e "$input" ] || fail "$input doesn't exist"
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"

case "$orientation" in
    landscape) screen="sensorLandscape" ;;
    portrait) screen="sensorPortrait" ;;
    any) screen="fullSensor" ;;
    *) fail "--orientation is landscape, portrait or any" ;;
esac
[[ "$version_code" =~ ^[0-9]+$ ]] || fail "--version-code is a whole number"

# The project's name, from its axcenity.json (a packed game: its file name).
project_name() {
    if [ -d "$input" ] && [ -f "$input/axcenity.json" ]; then
        sed -n 's/^[[:space:]]*"name"[[:space:]]*:[[:space:]]*"\(.*\)".*/\1/p' "$input/axcenity.json" | head -n 1
    else
        basename "$input" .axgame
    fi
}
name="$(project_name)"
[ -n "$name" ] || name="Game"
[ -n "$label" ] || label="$name"
if [ -z "$app_id" ]; then
    # com.axcenity.<name>: letters and digits only, starting with a letter.
    part="$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]' | tr -cd 'a-z0-9')"
    [[ "$part" =~ ^[a-z] ]] || part="game$part"
    app_id="com.axcenity.$part"
fi
[[ "$app_id" =~ ^[a-zA-Z][a-zA-Z0-9_]*(\.[a-zA-Z][a-zA-Z0-9_]*)+$ ]] \
    || fail "--id $app_id isn't an Android app ID (like com.studio.game)"
[ -n "$out" ] || out="$repo/target/android/$app_id"

# --- Tools -----------------------------------------------------------------

sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
[ -n "$sdk" ] && [ -d "$sdk" ] || fail "set ANDROID_HOME to the Android SDK (see --help)"
build_tools="$(ls -d "$sdk"/build-tools/*/ 2>/dev/null | sort -V | tail -n 1)"
[ -n "$build_tools" ] && [ -x "$build_tools/aapt2" ] \
    || fail "no build-tools in $sdk: sdkmanager \"build-tools;36.0.0\""
platform="$(ls -d "$sdk"/platforms/android-*/ 2>/dev/null | sort -V | tail -n 1)"
[ -n "$platform" ] && [ -f "$platform/android.jar" ] \
    || fail "no platforms/android-<N> in $sdk: sdkmanager \"platforms;android-36\""
target_sdk="$(basename "$platform" | sed 's/^android-//; s/[^0-9].*//')"
[ "${target_sdk:-0}" -ge 29 ] || fail "$platform is older than Android 10 (API 29)"

ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
[ -n "$ndk" ] || ndk="$(ls -d "$sdk"/ndk/*/ 2>/dev/null | sort -V | tail -n 1)"
ndk="${ndk%/}"
[ -n "$ndk" ] && [ -d "$ndk" ] || fail "no Android NDK: set ANDROID_NDK_HOME or sdkmanager \"ndk;28.2.13676358\""
ndk_bin="$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin 2>/dev/null | head -n 1)"
[ -n "$ndk_bin" ] || fail "$ndk has no toolchains/llvm/prebuilt/*/bin"
sysroot="$(dirname "$ndk_bin")/sysroot"

command -v zip >/dev/null || fail "zip is needed (dnf install zip, apt install zip)"
if [ "$install" -eq 1 ]; then
    adb="$(command -v adb || true)"
    [ -n "$adb" ] || adb="$sdk/platform-tools/adb"
    [ -x "$adb" ] || fail "adb not found: sdkmanager platform-tools"
fi

# --- The game --------------------------------------------------------------

stage="$out/stage"
rm -rf "$stage"
mkdir -p "$stage/assets" "$stage/apk"
if [ -f "$input" ]; then
    cp "$input" "$stage/assets/game.axgame"
else
    echo "== packing $name"
    cargo run --quiet --release --manifest-path "$repo/Cargo.toml" \
        -p axcenity-player-mobile --bin axcenity-pack-game -- "$input" "$stage/assets/game.axgame"
fi

# --- The engine, per ABI ---------------------------------------------------

IFS=',' read -r -a abi_list <<< "$abis"
for abi in "${abi_list[@]}"; do
    case "$abi" in
        arm64) triple="aarch64-linux-android"; android_abi="arm64-v8a" ;;
        x86_64) triple="x86_64-linux-android"; android_abi="x86_64" ;;
        *) fail "--abi is arm64, x86_64 or both (arm64,x86_64)" ;;
    esac
    clang="$ndk_bin/${triple}29-clang"
    [ -x "$clang" ] || fail "$ndk has no ${triple}29-clang"
    upper="$(echo "$triple" | tr '[:lower:]-' '[:upper:]_')"
    lower="${triple//-/_}"
    echo "== building the engine for $android_abi ($profile)"
    flags=()
    [ "$profile" = release ] && flags+=(--release)
    # 16 KB pages: Android 15 phones may use them, and an app whose library
    # is aligned to 4 KB doesn't start there.
    env "CC_$lower=$clang" "CXX_$lower=$clang++" "AR_$lower=$ndk_bin/llvm-ar" \
        "CARGO_TARGET_${upper}_LINKER=$clang" \
        "CARGO_TARGET_${upper}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384" \
        cargo rustc --manifest-path "$repo/Cargo.toml" -p axcenity-player-mobile --lib \
        --target "$triple" "${flags[@]}" --crate-type cdylib
    target_dir="${CARGO_TARGET_DIR:-$repo/target}"
    library="$target_dir/$triple/$profile/libaxcenity_player_mobile.so"
    [ -f "$library" ] || fail "the build made no $library"
    mkdir -p "$stage/apk/lib/$android_abi"
    # Luau is C++: the NDK's C++ library goes with it when it's linked
    # as a shared library.
    libraries=("$library")
    needed="$("$ndk_bin/llvm-readelf" -d "$library")"
    if grep -q 'libc++_shared.so' <<< "$needed"; then
        libraries+=("$sysroot/usr/lib/$triple/libc++_shared.so")
    fi
    for each in "${libraries[@]}"; do
        if [ "$profile" = release ]; then
            # Debug info and local symbols out (the engine's library goes
            # from about 84 to 64 MB, the C++ one from 9 to 1.4 MB); the
            # symbols other libraries call stay.
            "$ndk_bin/llvm-strip" --strip-unneeded -o "$stage/apk/lib/$android_abi/$(basename "$each")" "$each"
        else
            cp "$each" "$stage/apk/lib/$android_abi/"
        fi
    done
done

# --- The app ---------------------------------------------------------------

echo "== making $app_id.apk (Android $target_sdk)"
# XML-escaped, then escaped again for sed's replacement text.
escape() { printf '%s' "$1" | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g; s/"/\&quot;/g' | sed 's/[\\&|]/\\&/g'; }
sed -e "s|@ID@|$app_id|" \
    -e "s|@VERSION_CODE@|$version_code|" \
    -e "s|@VERSION_NAME@|$(escape "$version_name")|" \
    -e "s|@TARGET_SDK@|$target_sdk|" \
    -e "s|@LABEL@|$(escape "$label")|" \
    -e "s|@ORIENTATION@|$screen|" \
    "$repo/crates/player-mobile/android/AndroidManifest.xml" > "$stage/AndroidManifest.xml"

# The game is stored, not compressed: it's zstd inside already, and the
# engine reads it straight from the package.
"$build_tools/aapt2" link -o "$stage/unaligned.apk" \
    --manifest "$stage/AndroidManifest.xml" -I "$platform/android.jar" \
    -A "$stage/assets" -0 axgame
# Native libraries are stored too (extractNativeLibs="false"): Android maps
# them from the package, so they must be uncompressed and page aligned.
(cd "$stage/apk" && zip -q -0 -r "$stage/unaligned.apk" lib)
zipalign_usage="$("$build_tools/zipalign" 2>&1 || true)"
if grep -q -- ' -P ' <<< "$zipalign_usage"; then
    "$build_tools/zipalign" -f -P 16 4 "$stage/unaligned.apk" "$stage/aligned.apk"
else
    "$build_tools/zipalign" -f -p 4 "$stage/unaligned.apk" "$stage/aligned.apk"
fi

keystore="${ANDROID_KEYSTORE:-$HOME/.android/debug.keystore}"
alias="${ANDROID_KEY_ALIAS:-androiddebugkey}"
password="${ANDROID_KEYSTORE_PASS:-android}"
if [ ! -f "$keystore" ]; then
    [ -z "${ANDROID_KEYSTORE:-}" ] || fail "$keystore doesn't exist"
    command -v keytool >/dev/null || fail "keytool (Java) is needed to make a debug signing key"
    echo "== making a debug signing key at $keystore"
    mkdir -p "$(dirname "$keystore")"
    keytool -genkeypair -keystore "$keystore" -storepass android -keypass android \
        -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
        -dname "CN=Android Debug,O=Android,C=US" >/dev/null
fi
apk="$out/$app_id.apk"
"$build_tools/apksigner" sign --ks "$keystore" --ks-key-alias "$alias" \
    --ks-pass "pass:$password" --key-pass "pass:$password" \
    --out "$apk" "$stage/aligned.apk"
echo "== made $apk ($(du -h "$apk" | cut -f1))"

# --- The phone -------------------------------------------------------------

[ "$install" -eq 1 ] || exit 0
echo "== installing on $("$adb" get-serialno 2>/dev/null || echo 'the phone')"
"$adb" install -r "$apk"
[ "$run" -eq 1 ] || exit 0
"$adb" shell setprop debug.axcenity.args "'${run_args//\'/}'"
"$adb" shell setprop debug.axcenity.env "'${run_env//\'/}'"
"$adb" shell am force-stop "$app_id"
"$adb" logcat -c
"$adb" shell am start -n "$app_id/android.app.NativeActivity" >/dev/null
pid=""
for _ in $(seq 1 50); do
    pid="$("$adb" shell pidof "$app_id" 2>/dev/null | tr -d '\r' || true)"
    [ -n "$pid" ] && break
    sleep 0.2
done
[ -n "$pid" ] || fail "$app_id didn't start: adb logcat shows why"
echo "== $app_id is running (process $pid); its log follows, Ctrl+C stops following"
exec "$adb" logcat --pid="$pid" -v brief
