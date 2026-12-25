---
date: 2026-12-25
---
- **Alt+click picks up in the terrain brushes** (`editor` `viewport/input.rs` `TerrainPointer::picked`, `app/terrain/strokes.rs`): Flatten's height, Paint's layer, Grass's type and Water's level are picked with Alt+click instead of Ctrl+click, so Alt+click is the eyedropper in every tool (building tools shared rule 17). A click, not a drag: Alt+drag still orbits the camera, and the click no longer starts a stroke. `docs/terrain.md`.
