---
date: 2026-12-31
---
- **Detail levels switch at a camera cut** (`render/src/renderer/lod.rs`, `scene.rs`): `LodStates::cut` drops every item's fade when `forget_history` is called or the camera jumps more than 30 units or turns past 90 degrees in a frame (`scene::camera_cut`), so the frames after a cut aren't dotted with cross-fades from the last view's levels.
