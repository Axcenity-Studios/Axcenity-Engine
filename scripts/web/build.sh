#!/usr/bin/env bash
# Builds the web player (crates/player-web) and a game for it into a folder
# any static web server can serve (proof of concept).
#
#   scripts/web/build.sh <project folder> <out folder>
#
# Needs: the wasm32-unknown-unknown Rust target, wasm-bindgen-cli at the
# version in Cargo.lock, and wasi-sdk (Luau's C++ is compiled with its
# clang and C++ library). WASI_SDK_PATH points at it; if it's unset, the
# SDK is downloaded into target/wasi-sdk once.
set -euo pipefail
project=${1:?usage: build.sh <project folder> <out folder>}
out=${2:?usage: build.sh <project folder> <out folder>}
root=$(cd "$(dirname "$0")/../.." && pwd)
project=$(cd "$project" && pwd)
mkdir -p "$out" && out=$(cd "$out" && pwd)
# The compiler flags below carry paths and are split at spaces, so a
# checkout whose path has one is built through a link without spaces.
if [[ "$root" == *" "* ]]; then
    link="${TMPDIR:-/tmp}/axcenity-web-$(id -u)"
    ln -sfn "$root" "$link"
    root=$link
fi
sdk_version=34

if [[ -z "${WASI_SDK_PATH:-}" ]]; then
    WASI_SDK_PATH="$root/target/wasi-sdk/wasi-sdk-$sdk_version.0-x86_64-linux"
    if [[ ! -d "$WASI_SDK_PATH" ]]; then
        mkdir -p "$root/target/wasi-sdk"
        curl -fsSL "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-$sdk_version/wasi-sdk-$sdk_version.0-x86_64-linux.tar.gz" \
            | tar xz -C "$root/target/wasi-sdk"
    fi
fi
lib="$WASI_SDK_PATH/share/wasi-sysroot/lib/wasm32-wasip1"
# meshopt's stripped-down wasm32 math.h lacks a few functions wasi-libc has.
math_header="$root/scripts/web/wasm-math.h"

export CC_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/clang"
export CXX_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/clang++"
export AR_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/llvm-ar"
export CXXSTDLIB_wasm32_unknown_unknown=c++
export CFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1 -include $math_header"
# Luau raises errors as C++ exceptions: WebAssembly's own exception handling.
export CXXFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1 -include $math_header -fexceptions -fwasm-exceptions -mllvm -wasm-use-legacy-eh=false"
# wasi-libc and libc++ are linked in; their static constructors run once,
# from the page (`__wasm_call_ctors`), and the stack is 16 MB, first in
# memory, so running past it traps instead of overwriting data.
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Lnative=$lib/eh -Lnative=$lib -lstatic=c++abi -lstatic=unwind -lstatic=wasi-emulated-process-clocks -lstatic=c -Clink-arg=--export=__wasm_call_ctors -Clink-arg=--stack-first -Clink-arg=-zstack-size=16777216 --cfg getrandom_backend=\"wasm_js\""

cd "$root"
cargo build -p axcenity-player-web --target wasm32-unknown-unknown --release
target=${CARGO_TARGET_DIR:-$root/target}
mkdir -p "$out"
wasm-bindgen --target web --out-dir "$out/pkg" "$target/wasm32-unknown-unknown/release/axcenity_player_web.wasm"
cp crates/player-web/web/index.html crates/player-web/web/wasi.js "$out/"
cargo run -p axcenity-player-mobile --bin axcenity-pack-game --release -- "$project" "$out/game.axgame"
echo "done: serve $out (for example: python3 -m http.server -d $out) and open it in a browser with WebGPU"
