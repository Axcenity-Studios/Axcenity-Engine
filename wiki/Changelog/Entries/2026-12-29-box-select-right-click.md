---
date: 2026-12-29
---
- **A right-drag no longer starts a selection box after a project opens** (`editor` `viewport/box_select.rs` `box_left_press`): Paul's first right-click after loading a project drew a box that stayed until a left click. egui still thought the left button was down, since it was let go in another window, and a right-drag that starts then counts as a left drag. Only a left press the Scene View saw starts a box now, as for grabbing parts, and a right or middle press or losing the focus ends one. `docs/editor/selection.md`.
