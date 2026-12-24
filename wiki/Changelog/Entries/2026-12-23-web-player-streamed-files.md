---
date: 2026-12-23
history: Web player fetches the built-in fonts and material photos after the start; engine 60 MB to 49 MB, 24 MB to 15.5 MB compressed (browser plan W4)
pages: Roadmap/Known-Limitations
by: Claude
---
- **A smaller web engine** (`platform` `streamed.rs`, `render` `fonts.rs`, `scene` `surfaces.rs` and `retained.rs`, `player-web`, Build Game > Web): stage W4 of the browser plan. `axcenity_platform::embedded!` is `include_bytes!` on desktop and phones and only a path in a page, which fetches the file from `engine/` beside it once the engine is loaded. The fonts but the default and the photographed materials' maps (13 MB) come that way; until they arrive text uses the default font and those materials draw plain, and the draw cache redraws when they come. Threads stay off (they need cross-origin isolation and a nightly Rust); the browser's own shader cache does the warm-up. Details: `docs/architecture/portability.md` (Web).
