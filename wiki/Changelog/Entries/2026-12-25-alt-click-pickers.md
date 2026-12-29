---
date: 2026-12-25
---
- **Alt+click picks up in the scatter, surface paint and road tools** (`editor` `app/scatter_pane.rs` `pick_scatter_item`, `surface_brush.rs` `pick_at`/`look_at`, `app/road_pick.rs`): with the scatter brush, the painted item nearest the click goes into the palette; with Paint Surfaces, any paintable part's look on top (or its own Material and Color) becomes the brush's; with the Draw Road tool, the road under the mouse sets the next road's kind, options and surface look. Alt+click is now the eyedropper in every tool (building tools shared rule 17); Alt+drag still orbits. `docs/editor/scatter.md`, `docs/editor/building.md`, `docs/architecture/splines.md`.
