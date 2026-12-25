---
date: 2026-12-25
---
- **Scatter places one item a click or fills an outline, and trees land under the mouse** (`editor` `scatter_pane.rs` `ScatterMode`, `app/scatter_place.rs`; `terrain` `brush/scatter_place.rs` `place_one`, `fill`, `NotPlaced`; `scene` `foliage_items`; `app/trees.rs`, `Viewport::spawn_spot_under_mouse`): the Scatter pane's Paint, Single and Fill. Single places one of the palette's items where a click is, with a blue ghost of it first or a red one saying why not; Fill fills a clicked outline at the palette's density; each is one undo step. Insert ▸ Nature trees stand under the mouse when it's over the Scene view. `docs/editor/scatter.md`.
