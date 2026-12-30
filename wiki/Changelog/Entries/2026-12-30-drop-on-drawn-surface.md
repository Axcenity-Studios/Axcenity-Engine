---
date: 2026-12-30
---
- **Drops, body drags and Drop to Surface rest on what's drawn** (`scene` `surface_pick.rs` `pick_drawn`, `editor` `viewport/input.rs` `drop_target`, `placing.rs`, `app/drop_to_surface.rs`). Picking tests a MeshPart by its box, and a room's baseboard is one MeshPart swept round the room, so its box (0.6 u tall) covered the floor: in the test house's bedroom a bed and a nightstand dropped by the wall stood 0.6 u up, and End couldn't bring them down. Placing now asks `pick_drawn`, `pick_surface` without waiting: a MeshPart by its model's triangles once the model is loaded, its box until then. Selection still picks by the box. `docs/editor/assets.md`, `docs/editor/transforms.md`.
