#!/usr/bin/env bash
# Builds the web player (crates/player-web) and a game for it into a folder
# any static web server can serve.
#
#   scripts/web/build.sh <project folder> <out folder>
#
# Needs: the wasm32-unknown-unknown Rust target, wasm-bindgen-cli at the
# version in Cargo.lock, and wasi-sdk (Luau's C++ is compiled with its
# clang and C++ library; scripts/web/toolchain.sh). WASI_SDK_PATH points at
# it; if it's unset, the SDK is downloaded into target/wasi-sdk once.
set -euo pipefail
project=${1:?usage: build.sh <project folder> <out folder>}
out=${2:?usage: build.sh <project folder> <out folder>}
root=$(cd "$(dirname "$0")/../.." && pwd)
project=$(cd "$project" && pwd)
mkdir -p "$out" && out=$(cd "$out" && pwd)
# shellcheck source=toolchain.sh
source "$root/scripts/web/toolchain.sh"
web_toolchain "$root" download || { echo "no wasi-sdk (set WASI_SDK_PATH)" >&2; exit 1; }
root=$PWD

cargo build -p axcenity-player-web --target wasm32-unknown-unknown --release
target=${CARGO_TARGET_DIR:-$root/target}
mkdir -p "$out"
wasm-bindgen --target web --out-dir "$out/pkg" "$target/wasm32-unknown-unknown/release/axcenity_player_web.wasm"
cp crates/player-web/web/index.html crates/player-web/web/wasi.js crates/player-web/web/browser.js "$out/"
# The built-in files the page fetches after the start (W4): the engine
# asks for fonts/ and surfaces/ files by their path under assets/.
mkdir -p "$out/engine"
cp -r assets/fonts assets/surfaces "$out/engine/"
cargo run -p axcenity-player-mobile --bin axcenity-pack-game --release -- "$project" "$out/game.axgame"
echo "done: serve $out (for example: python3 -m http.server -d $out) and open it in a browser with WebGPU"
