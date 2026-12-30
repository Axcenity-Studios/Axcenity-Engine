---
date: 2026-12-30
history: The Coast tool offers the sea look over a lake's Pond look, and the water tools the other way
pages: Engine-Systems/Terrain
by: Claude
---
- **A coast after a lake says why its sea is green-brown, and offers the sea look** (`editor/src/terrain_studio/water.rs` `water_look_hint`, `app/terrain/water_looks.rs` `water_look`, `core` `WaterPreset::look_matches` and `look`). A terrain's flood, lakes and rivers share one look, set by whichever came first. While the water has the Pond look, the Coast tool's options say so with **Use the sea look**; while it has the Coastal Sea look, the Lake brush's and River tool's say so with **Use the pond look**. One undo step. `docs/terrain.md`.
