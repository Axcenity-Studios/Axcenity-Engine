# Sourced by scripts/web/build.sh and scripts/check-targets.sh: sets the C
# and C++ compilers and the Rust flags that wasm32-unknown-unknown builds of
# the player need, and cds to the repository.
#
#   web_toolchain <repository> [download]
#
# Luau and meshoptimizer are C++: they're compiled with wasi-sdk's clang
# and linked with its C and C++ libraries. WASI_SDK_PATH points at the SDK;
# if it's unset, target/wasi-sdk is used, and with `download` the SDK is
# fetched there once. Returns 1 when there is no SDK.

web_sdk_version=34

web_toolchain() {
    local root="$1" download="${2:-}"
    # The flags below carry paths and are split at spaces, so a checkout
    # whose path has one is used through a link without spaces.
    if [[ "$root" == *" "* ]]; then
        local link="${TMPDIR:-/tmp}/axcenity-web-$(id -u)"
        ln -sfn "$root" "$link"
        root="$link"
    fi
    if [[ -z "${WASI_SDK_PATH:-}" ]]; then
        local host
        case "$(uname -s)-$(uname -m)" in
            Linux-x86_64) host=x86_64-linux ;;
            Linux-aarch64) host=arm64-linux ;;
            Darwin-arm64) host=arm64-macos ;;
            Darwin-x86_64) host=x86_64-macos ;;
            *) echo "no wasi-sdk download for $(uname -s)-$(uname -m): set WASI_SDK_PATH" >&2; return 1 ;;
        esac
        WASI_SDK_PATH="$root/target/wasi-sdk/wasi-sdk-$web_sdk_version.0-$host"
        if [[ ! -d "$WASI_SDK_PATH" ]]; then
            [[ "$download" == download ]] || return 1
            mkdir -p "$root/target/wasi-sdk"
            curl -fsSL "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-$web_sdk_version/wasi-sdk-$web_sdk_version.0-$host.tar.gz" \
                | tar xz -C "$root/target/wasi-sdk" || return 1
        fi
    fi
    [[ -x "$WASI_SDK_PATH/bin/clang" ]] || return 1
    export WASI_SDK_PATH
    local lib="$WASI_SDK_PATH/share/wasi-sysroot/lib/wasm32-wasip1"
    # meshoptimizer's stripped-down wasm32 math.h lacks a few functions
    # wasi-libc has.
    local math_header="$root/scripts/web/wasm-math.h"
    export CC_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/clang"
    export CXX_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/clang++"
    export AR_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/llvm-ar"
    export CXXSTDLIB_wasm32_unknown_unknown=c++
    export CFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1 -include $math_header"
    # Luau raises errors as C++ exceptions: WebAssembly's own exception
    # handling.
    export CXXFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1 -include $math_header -fexceptions -fwasm-exceptions -mllvm -wasm-use-legacy-eh=false"
    # wasi-libc and libc++ are linked in; their static constructors run
    # once, from the page (`__wasm_call_ctors`), and the stack is 16 MB,
    # first in memory, so running past it traps instead of overwriting data.
    export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Lnative=$lib/eh -Lnative=$lib -lstatic=c++abi -lstatic=unwind -lstatic=wasi-emulated-process-clocks -lstatic=c -Clink-arg=--export=__wasm_call_ctors -Clink-arg=--stack-first -Clink-arg=-zstack-size=16777216 --cfg getrandom_backend=\"wasm_js\""
    cd "$root" || return 1
}
