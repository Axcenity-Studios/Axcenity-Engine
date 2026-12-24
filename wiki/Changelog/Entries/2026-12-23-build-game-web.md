---
date: 2026-12-23
history: Build Game makes a web version (browser plan W2)
pages: Roadmap/Known-Limitations
by: Claude
---
- **Build Game > Web** (`editor/src/build_game/web.rs`): stage W2 of the browser plan. `<Game>/Web/` is the page titled with the game's name, `wasi.js`, wasm-bindgen's `pkg/`, `game.axgame`, the notices and a `README.txt` on hosting; `<Game>/<Game>-web.zip` has `index.html` at its top for itch.io. From the source tree the web player is compiled with the `game` profile through `scripts/web/toolchain.sh` (wasi-sdk downloaded once) and wasm-bindgen with `--remove-name-section` (73 to 60 MB; about 24 MB compressed, 23 MB of it built-in surfaces and sounds). The page has a loading screen with a progress bar, a Play button and messages for no WebGPU or a page opened as a file. `--target all` stays the three desktop systems; a web page has no dedicated server. Details: `docs/project/export.md`.
