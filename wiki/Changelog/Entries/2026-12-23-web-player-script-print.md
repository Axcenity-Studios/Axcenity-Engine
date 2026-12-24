---
date: 2026-12-23
history: Web player shows scripts' print, warn and errors in the browser console (found in the browser plan's real-GPU check)
pages: Roadmap/Known-Limitations
by: Claude
---
- **Script output in a web page** (`player` `logs.rs`, `player-web`): `println!` writes nowhere on `wasm32-unknown-unknown`, so a web game's `print` was lost. There `logs::line` goes to the `log` crate under `axcenity_player::GAME_OUTPUT`, which the page's console logger always shows; the engine's own info lines still need `?verbose`. Details: `docs/architecture/portability.md` (Web).
