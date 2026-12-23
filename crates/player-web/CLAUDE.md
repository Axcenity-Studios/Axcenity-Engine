# `player-web`

- The player hosted in a web page (`wasm32-unknown-unknown`, WebGPU): `start(bytes, verbose)` sets the console log, the clock and the folders and calls `axcenity_player::run` with `Game::Bytes`. The page and its WASI answers are `web/index.html` and `web/wasi.js`. Topic: `docs/architecture/portability.md` ("Web"); decision ADR-0068.
- Everything is `cfg(target_arch = "wasm32")`; desktop builds compile an empty crate. It also turns on the web features of crates deeper down (getrandom, ring, uuid, sqlite-wasm-rs, wgpu's `webgpu`).
- Build with `scripts/web/build.sh`; check with `scripts/check-targets.sh wasm32-unknown-unknown` (clippy, std calls a page can't make refused).
