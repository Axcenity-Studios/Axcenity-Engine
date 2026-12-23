#!/usr/bin/env bash
# Type-checks the shipped runtime (the player, and the dedicated server where
# it makes sense) for the cross-platform expansion's targets, without a
# device: Android (ARM64 and x86-64 emulator), iOS (device and Apple-silicon
# simulator), ARM64 Linux and web pages (wasm32-unknown-unknown). Windows: scripts/check-targets.ps1. See
# docs/architecture/portability.md ("Other targets").
#
#   scripts/check-targets.sh [--strict] [target...]
#
# This is `cargo check`: it proves the code compiles for the target, not that
# it runs there. A target whose toolchain is missing is SKIPPED with what to
# install (a SKIP fails the run only with --strict):
#
#   - every target: `rustup target add <target>`
#   - Android: the NDK, found through ANDROID_NDK_HOME or ANDROID_NDK_ROOT
#     (its clang for API 29, the Vulkan 1.1 floor), or CC_<target> and
#     AR_<target> set by hand
#   - iOS: Xcode (macOS only), or CC_<target> set by hand
#   - ARM64 Linux: an ARM64 Linux computer, or aarch64-linux-gnu-gcc plus
#     the ARM64 libraries the player links (Debian/Ubuntu multiarch:
#     libasound2-dev:arm64 libdbus-1-dev:arm64 libudev-dev:arm64)
#   - web: wasi-sdk (WASI_SDK_PATH, or target/wasi-sdk, which
#     scripts/web/build.sh downloads). The web check is clippy, not only
#     `cargo check`: it also refuses std calls that have no files or clock in
#     a web page (clippy.toml's disallowed-methods), which desktop builds
#     can't tell from the axcenity_platform ones.
#
# Two feature checks need no toolchain and always run: Android builds
# winit's NativeActivity, and iOS builds have no Luau code generator.
# The summary is printed at the end and saved to target/target-check.txt.

set -u
cd "$(dirname "$0")/.."
# shellcheck source=web/toolchain.sh
source scripts/web/toolchain.sh

strict=0
targets=()
for arg in "$@"; do
    case "$arg" in
        --strict) strict=1 ;;
        *) targets+=("$arg") ;;
    esac
done
if [ ${#targets[@]} -eq 0 ]; then
    targets=(aarch64-linux-android x86_64-linux-android aarch64-apple-ios aarch64-apple-ios-sim aarch64-unknown-linux-gnu wasm32-unknown-unknown)
fi

summary="target/target-check.txt"
results=()
failed=0

record() {
    results+=("$1  $2")
    case "$1" in
        FAIL) failed=1 ;;
        SKIP) [ "$strict" -eq 1 ] && failed=1 ;;
    esac
}

# The name cc-rs and cargo read per target: CC_aarch64_linux_android.
env_name() { echo "$1_${2//-/_}"; }

is_set() { [ -n "${!1:-}" ]; }

# Sets CC/CXX/AR for an Android target from the NDK, unless already set.
android_toolchain() {
    local target="$1" cc
    cc="$(env_name CC "$target")"
    is_set "$cc" && return 0
    local ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
    [ -n "$ndk" ] || return 1
    local bin
    bin="$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin 2>/dev/null | head -n 1)"
    [ -n "$bin" ] && [ -x "$bin/${target}29-clang" ] || return 1
    export "$cc=$bin/${target}29-clang"
    export "$(env_name CXX "$target")=$bin/${target}29-clang++"
    export "$(env_name AR "$target")=$bin/llvm-ar"
}

ios_toolchain() {
    is_set "$(env_name CC "$1")" && return 0
    [ "$(uname -s)" = Darwin ] && xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1
}

linux_arm64_toolchain() {
    local cc
    cc="$(env_name CC aarch64-unknown-linux-gnu)"
    is_set "$cc" && return 0
    [ "$(uname -s)-$(uname -m)" = Linux-aarch64 ] && return 0
    command -v aarch64-linux-gnu-gcc >/dev/null 2>&1 || return 1
    export "$cc=aarch64-linux-gnu-gcc"
    # pkg-config finds the ARM64 libraries in the multiarch folder.
    local pc_path
    pc_path="$(env_name PKG_CONFIG_PATH aarch64-unknown-linux-gnu)"
    if ! is_set "$pc_path" && [ -d /usr/lib/aarch64-linux-gnu/pkgconfig ]; then
        export "$pc_path=/usr/lib/aarch64-linux-gnu/pkgconfig"
        export PKG_CONFIG_ALLOW_CROSS=1
    fi
    export "$(env_name CXX aarch64-unknown-linux-gnu)=aarch64-linux-gnu-g++"
    export "$(env_name AR aarch64-unknown-linux-gnu)=aarch64-linux-gnu-ar"
}

# Which packages ship on the target: no dedicated server on iOS; phone
# apps also have the phone host (crates/player-mobile).
packages_for() {
    case "$1" in
        *-apple-ios*) echo "-p axcenity-player -p axcenity-player-mobile" ;;
        *-linux-android) echo "-p axcenity-player -p axcenity-server -p axcenity-player-mobile" ;;
        # A web page runs the player only, through its web host.
        wasm32-*) echo "-p axcenity-player-web" ;;
        *) echo "-p axcenity-player -p axcenity-server" ;;
    esac
}

features_of() {
    cargo tree -p axcenity-player --locked --target "$1" -e features --prefix none 2>/dev/null
}

echo "==> features: Android builds winit's NativeActivity"
if features_of aarch64-linux-android | grep -q '^android-activity feature "native-activity"'; then
    record PASS "features: Android NativeActivity"
else
    record FAIL "features: Android NativeActivity (winit's android-native-activity is off)"
fi

for phone in aarch64-apple-ios aarch64-linux-android; do
    case "$phone" in *-ios) os="iOS" ;; *) os="Android" ;; esac
    echo "==> features: $os builds have no Luau code generator"
    tree="$(features_of "$phone")"
    if [ -z "$tree" ]; then
        record FAIL "features: $os without luau-jit (cargo tree failed)"
    elif echo "$tree" | grep -q '^mlua feature "luau-jit"\|^mlua-sys feature "luau-codegen"'; then
        record FAIL "features: $os without luau-jit (the code generator is built)"
    else
        record PASS "features: $os without luau-jit"
    fi
done

installed="$(rustup target list --installed 2>/dev/null)"
for target in "${targets[@]}"; do
    name="check $target"
    if ! grep -qx "$target" <<<"$installed"; then
        record SKIP "$name (run: rustup target add $target)"
        continue
    fi
    case "$target" in
        *-linux-android) android_toolchain "$target" ||
            { record SKIP "$name (install the Android NDK and set ANDROID_NDK_HOME)"; continue; } ;;
        *-apple-ios*) ios_toolchain "$target" ||
            { record SKIP "$name (needs Xcode on a Mac)"; continue; } ;;
        aarch64-unknown-linux-gnu) linux_arm64_toolchain ||
            { record SKIP "$name (install gcc-aarch64-linux-gnu / g++-aarch64-linux-gnu)"; continue; } ;;
        wasm32-unknown-unknown) (web_toolchain "$PWD") ||
            { record SKIP "$name (set WASI_SDK_PATH to wasi-sdk $web_sdk_version, or run scripts/web/build.sh once)"; continue; } ;;
    esac
    echo
    echo "==> $name"
    if [ "$target" = wasm32-unknown-unknown ]; then
        if (web_toolchain "$PWD" &&
            cargo clippy --locked --target "$target" $(packages_for "$target") -- \
                -D warnings -D clippy::disallowed_methods); then
            record PASS "$name"
        else
            record FAIL "$name"
        fi
        continue
    fi
    # shellcheck disable=SC2046
    if cargo check --locked --target "$target" $(packages_for "$target"); then
        record PASS "$name"
    else
        record FAIL "$name"
    fi
done

mkdir -p target
{
    echo "Target check on $(uname -s)-$(uname -m), $(git rev-parse --short HEAD 2>/dev/null), $(date -u +%Y-%m-%dT%H:%MZ)"
    printf '%s\n' "${results[@]}"
} | tee "$summary"
exit "$failed"
