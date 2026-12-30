---
date: 2026-12-29
---
- **Grass menu on the right click only** (`editor` `viewport/grass_menu.rs`): a plain left click on a grass layer (or the low floor cover on it) no longer opens Thin grass here / Remove grass here under the pointer, where its card covered the next click; it says in the bottom bar to right-click, and the right-click menu now also closes on a drag or a camera move (`ViewportOutput::clicked_grass`). **Decision** (coordinator, 2026-12-29): menus mustn't get in the way of clicking the ground to select. `docs/editor/selection.md`.
