#!/usr/bin/env bash
# Builds an iOS app (.app) of an Axcenity game on a Mac, and optionally
# installs and starts it in the iOS Simulator or on an iPhone or iPad over
# USB or Wi-Fi (cross-platform expansion AXP6; docs/architecture/portability.md,
# "iOS").
#
#   scripts/ios/build-app.sh <project folder | game.axgame> [options]
#
#   --phone              build for a real iPhone or iPad (default: the
#                        Simulator on an Apple silicon Mac)
#   --out DIR            where the app goes (default target/ios/<app id>)
#   --id ID              the app's bundle ID (default com.axcenity.<project name>)
#   --name NAME          the name under its icon (default the project's name)
#   --orientation O      landscape (default), portrait or any
#   --version TEXT       the version people see (default 1.0)
#   --build N            the build number (default 1)
#   --debug              a debug build of the engine (default release)
#   --profile FILE       with --phone: the provisioning profile to sign with
#                        (default: the newest one Xcode downloaded that
#                        covers the app's ID)
#   --sign IDENTITY      with --phone: the signing certificate (default: the
#                        one in the keychain that the profile names)
#   --device ID          the Simulator or phone to install on (default: the
#                        booted Simulator, else an iPhone one; the only
#                        connected phone)
#   --install            install it
#   --run                install it, start it and follow its output
#   --args "FLAGS"       with --run: the player's flags for this start
#                        (--dev, --bench, --quality low...)
#
# Needs: macOS with Xcode (and its iOS platform, Xcode > Settings >
# Components), rustup target add aarch64-apple-ios aarch64-apple-ios-sim.
#
# Signing a phone build needs a provisioning profile for the app's ID and
# its certificate in the keychain. The easiest way to get both: in Xcode,
# sign in to your Apple Account (Settings > Accounts), make a new iOS App
# project with the same bundle ID and your team, and run it on the phone
# once. Xcode then registers the phone and downloads the profile, and this
# script finds it. Keys and profiles stay out of the repository.

set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"

fail() { echo "build-app: $*" >&2; exit 1; }

input="" out="" app_id="" label="" orientation="landscape" phone=0
version="1.0" build=1 profile="release" provisioning="" identity="" device=""
install=0 run=0 run_args=""
while [ $# -gt 0 ]; do
    case "$1" in
        --phone) phone=1; shift ;;
        --out) out="$2"; shift 2 ;;
        --id) app_id="$2"; shift 2 ;;
        --name) label="$2"; shift 2 ;;
        --orientation) orientation="$2"; shift 2 ;;
        --version) version="$2"; shift 2 ;;
        --build) build="$2"; shift 2 ;;
        --debug) profile="debug"; shift ;;
        --profile) provisioning="$2"; shift 2 ;;
        --sign) identity="$2"; shift 2 ;;
        --device) device="$2"; shift 2 ;;
        --install) install=1; shift ;;
        --run) install=1; run=1; shift ;;
        --args) run_args="$2"; shift 2 ;;
        -h|--help) sed -n '2,/^$/p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) fail "unknown option $1 (--help lists them)" ;;
        *) [ -z "$input" ] || fail "one project or game at a time"; input="$1"; shift ;;
    esac
done
[ -n "$input" ] || fail "name a project folder or a .axgame file (--help for more)"
[ -e "$input" ] || fail "$input doesn't exist"
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"
[ "$(uname -s)" = Darwin ] || fail "iOS apps are built on a Mac with Xcode"
command -v xcrun >/dev/null || fail "Xcode's command line tools are needed (xcode-select --install)"

case "$orientation" in
    landscape) orientations="UIInterfaceOrientationLandscapeLeft UIInterfaceOrientationLandscapeRight" ;;
    portrait) orientations="UIInterfaceOrientationPortrait" ;;
    any) orientations="UIInterfaceOrientationPortrait UIInterfaceOrientationLandscapeLeft UIInterfaceOrientationLandscapeRight UIInterfaceOrientationPortraitUpsideDown" ;;
    *) fail "--orientation is landscape, portrait or any" ;;
esac
[[ "$build" =~ ^[0-9]+(\.[0-9]+)*$ ]] || fail "--build is a number like 1 or 1.2"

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
# The program's name: letters and digits only, starting with a letter.
part="$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]' | tr -cd 'a-z0-9')"
[[ "$part" =~ ^[a-z] ]] || part="game$part"
[ -n "$app_id" ] || app_id="com.axcenity.$part"
[[ "$app_id" =~ ^[a-zA-Z0-9-]+(\.[a-zA-Z0-9-]+)+$ ]] \
    || fail "--id $app_id isn't an iOS bundle ID (like com.studio.game)"
[ -n "$out" ] || out="$repo/target/ios/$app_id"

# iOS 16 or later: every iPhone from the XS on.
minimum_ios="16.0"
if [ "$phone" -eq 1 ]; then
    triple="aarch64-apple-ios" platform="iPhoneOS" sdk="iphoneos"
else
    [ "$(uname -m)" = arm64 ] || fail "the Simulator build is for Apple silicon Macs"
    triple="aarch64-apple-ios-sim" platform="iPhoneSimulator" sdk="iphonesimulator"
fi
xcrun --sdk "$sdk" --show-sdk-path >/dev/null 2>&1 \
    || fail "Xcode has no $platform platform: install it in Xcode > Settings > Components"

# --- The engine ------------------------------------------------------------

echo "== building the engine for $platform ($profile)"
flags=()
[ "$profile" = release ] && flags+=(--release)
IPHONEOS_DEPLOYMENT_TARGET="$minimum_ios" \
    cargo build --manifest-path "$repo/Cargo.toml" -p axcenity-player-mobile \
    --bin axcenity-ios --target "$triple" "${flags[@]}"
target_dir="${CARGO_TARGET_DIR:-$repo/target}"
program="$target_dir/$triple/$profile/axcenity-ios"
[ -f "$program" ] || fail "the build made no $program"

# --- The app ---------------------------------------------------------------

app="$out/$part.app"
rm -rf "$app"
mkdir -p "$app"
if [ -f "$input" ]; then
    cp "$input" "$app/game.axgame"
else
    echo "== packing $name"
    cargo run --quiet --release --manifest-path "$repo/Cargo.toml" \
        -p axcenity-player-mobile --bin axcenity-pack-game -- "$input" "$app/game.axgame"
fi
if [ "$profile" = release ]; then
    # Local symbols and debug info out; Rust's panic messages keep the
    # function names.
    xcrun strip -x -o "$app/$part" "$program"
else
    cp "$program" "$app/$part"
fi

xml() { printf '%s' "$1" | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g'; }
orientation_list=""
for each in $orientations; do
    orientation_list+="    <string>$each</string>"$'\n'
done
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>$(xml "$label")</string>
  <key>CFBundleExecutable</key><string>$part</string>
  <key>CFBundleIdentifier</key><string>$app_id</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>$(xml "$label")</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$(xml "$version")</string>
  <key>CFBundleSupportedPlatforms</key>
  <array><string>$platform</string></array>
  <key>CFBundleVersion</key><string>$build</string>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>MinimumOSVersion</key><string>$minimum_ios</string>
  <key>UIDeviceFamily</key>
  <array><integer>1</integer><integer>2</integer></array>
  <key>UILaunchScreen</key><dict/>
  <key>UIRequiredDeviceCapabilities</key>
  <array><string>arm64</string><string>metal</string></array>
  <key>UIRequiresFullScreen</key><true/>
  <key>UIStatusBarHidden</key><true/>
  <key>UIApplicationSupportsIndirectInputEvents</key><true/>
  <!-- UIKit's scene life cycle, which the iOS 27 SDK requires (player/src/ios_scene.rs). -->
  <key>UIApplicationSceneManifest</key>
  <dict>
    <key>UIApplicationSupportsMultipleScenes</key><false/>
    <key>UISceneConfigurations</key>
    <dict>
      <key>UIWindowSceneSessionRoleApplication</key>
      <array><dict><key>UISceneConfigurationName</key><string>Default</string></dict></array>
    </dict>
  </dict>
  <key>UISupportedInterfaceOrientations</key>
  <array>
$orientation_list  </array>
  <key>UISupportedInterfaceOrientations~ipad</key>
  <array>
$orientation_list  </array>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Info.plist" || fail "the app's Info.plist didn't come out right"
printf 'APPL????' > "$app/PkgInfo"

# --- Signing ---------------------------------------------------------------

# Prints the decoded provisioning profile $1 to the file $2.
decode_profile() { security cms -D -i "$1" > "$2" 2>/dev/null; }
read_plist() { /usr/libexec/PlistBuddy -c "Print :$2" "$1" 2>/dev/null; }

# Whether the profile's application identifier ($1, TEAM.id or TEAM.prefix.*)
# covers this app.
covers() {
    local pattern="${1#*.}"
    [ "$pattern" = "$app_id" ] && return 0
    [[ "$pattern" == *'*' ]] && [[ "$app_id" == "${pattern%\*}"* ]]
}

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
if [ "$phone" -eq 0 ]; then
    # The Simulator runs apps signed by anyone ("ad hoc").
    codesign --force --sign - --timestamp=none "$app"
else
    if [ -z "$provisioning" ]; then
        echo "== looking for a provisioning profile for $app_id"
        best="" best_exact=0
        for folder in "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles" \
                      "$HOME/Library/MobileDevice/Provisioning Profiles"; do
            [ -d "$folder" ] || continue
            # Newest first, so the first match of each kind wins.
            while IFS= read -r each; do
                decode_profile "$each" "$scratch/each.plist" || continue
                identifier="$(read_plist "$scratch/each.plist" Entitlements:application-identifier || true)"
                covers "$identifier" || continue
                if [ "${identifier#*.}" = "$app_id" ] && [ "$best_exact" -eq 0 ]; then
                    best="$each" best_exact=1
                elif [ -z "$best" ]; then
                    best="$each"
                fi
            done < <(ls -t "$folder"/*.mobileprovision "$folder"/*.provisionprofile 2>/dev/null || true)
        done
        [ -n "$best" ] || fail "no provisioning profile covers $app_id: see the signing note in --help"
        provisioning="$best"
    fi
    [ -f "$provisioning" ] || fail "$provisioning doesn't exist"
    decode_profile "$provisioning" "$scratch/profile.plist" || fail "$provisioning isn't a provisioning profile"
    identifier="$(read_plist "$scratch/profile.plist" Entitlements:application-identifier)"
    covers "$identifier" || fail "$provisioning is for $identifier, not $app_id"
    echo "== signing with $(read_plist "$scratch/profile.plist" Name) ($identifier)"
    if [ -z "$identity" ]; then
        # The first of the profile's certificates whose key is in the keychain.
        identities="$(security find-identity -v -p codesigning)"
        index=0
        while plutil -extract "DeveloperCertificates.$index" raw -o - "$scratch/profile.plist" \
            2>/dev/null | base64 -D > "$scratch/certificate.der" 2>/dev/null && [ -s "$scratch/certificate.der" ]; do
            fingerprint="$(openssl x509 -inform DER -in "$scratch/certificate.der" -noout -fingerprint -sha1 2>/dev/null \
                | sed 's/.*=//; s/://g' || true)"
            if [ -n "$fingerprint" ] && grep -qi "$fingerprint" <<< "$identities"; then
                identity="$fingerprint"
                break
            fi
            index=$((index + 1))
        done
        [ -n "$identity" ] || fail "no certificate of $provisioning is in the keychain: sign in to your Apple Account in Xcode"
    fi
    cp "$provisioning" "$app/embedded.mobileprovision"
    /usr/libexec/PlistBuddy -x -c "Print :Entitlements" "$scratch/profile.plist" > "$scratch/entitlements.plist"
    # The application identifier becomes this app's own, not the profile's
    # wildcard.
    team="${identifier%%.*}"
    /usr/libexec/PlistBuddy -c "Set :application-identifier $team.$app_id" "$scratch/entitlements.plist"
    codesign --force --sign "$identity" --entitlements "$scratch/entitlements.plist" \
        --timestamp=none "$app"
fi
codesign --verify --strict "$app" || fail "the app's signature didn't verify"
echo "== made $app ($(du -sh "$app" | cut -f1))"

# --- The Simulator or the phone --------------------------------------------

[ "$install" -eq 1 ] || exit 0
read -r -a game_args <<< "$run_args"

if [ "$phone" -eq 0 ]; then
    if [ -z "$device" ]; then
        if xcrun simctl list devices booted | grep -q Booted; then
            device="booted"
        else
            device="$(xcrun simctl list devices available | grep -m 1 -E '^ +iPhone' \
                | sed -E 's/.*\(([0-9A-F-]{36})\).*/\1/')"
            [ -n "$device" ] || fail "no iPhone Simulator: add one in Xcode > Window > Devices and Simulators"
            echo "== starting the Simulator ($device)"
            xcrun simctl boot "$device"
        fi
    fi
    # Its window, where there's a Simulator app to show it (Xcode 27 has
    # none of its own); the game runs in the booted device either way.
    open -a Simulator 2>/dev/null || echo "== (no Simulator app to open; the game runs without its window)"
    echo "== installing in the Simulator"
    xcrun simctl install "$device" "$app"
    [ "$run" -eq 1 ] || exit 0
    xcrun simctl terminate "$device" "$app_id" 2>/dev/null || true
    echo "== starting $app_id; its output follows, Ctrl+C stops it"
    exec xcrun simctl launch --console-pty "$device" "$app_id" ${game_args[@]+"${game_args[@]}"}
fi

if [ -z "$device" ]; then
    xcrun devicectl list devices --json-output "$scratch/devices.json" >/dev/null
    device="$(plutil -extract result.devices.0.identifier raw -o - "$scratch/devices.json" 2>/dev/null || true)"
    [ -n "$device" ] || fail "no phone found: connect it with a cable, unlock it and trust this Mac"
    second="$(plutil -extract result.devices.1.identifier raw -o - "$scratch/devices.json" 2>/dev/null || true)"
    [ -z "$second" ] || fail "more than one phone or iPad: choose one with --device (xcrun devicectl list devices)"
fi
echo "== installing on $device"
xcrun devicectl device install app --device "$device" "$app"
[ "$run" -eq 1 ] || exit 0
echo "== starting $app_id; its output follows, Ctrl+C stops following"
exec xcrun devicectl device process launch --console --terminate-existing \
    --device "$device" "$app_id" ${game_args[@]+"${game_args[@]}"}
