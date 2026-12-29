---
date: 2026-12-29
---
- **Place panel: pictures of every street piece, click to place with a ghost** (`editor` `app/place_browser.rs` `PlaceBrowser`, `viewport/piece_place.rs`, `asset_browser/look.rs` `STREET_PIECE`): the Street kit drop-down (46 rows, the same icon on each, longer than the screen) is now a dock tab of picture tiles with a search box, groups down the side (chips when narrow) and Recent; a tile turns live on hover, a click arms it with its blue ghost under the mouse (red with what it overlaps), a click in the Scene places it and stays armed, a drag drops it. Pictures are drawn once by the Assets panel's picture thread and cached in `.axcenity/previews/`. **Decision:** one panel for everything placeable; the other placing menus join it as groups. `docs/editor/place.md`.
