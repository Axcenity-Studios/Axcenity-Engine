---
date: 2026-12-29
---
- **Placing lights inside a building opens it** (`editor` `app/inside_cutaway.rs`): with the Lighting tool in hand, the floor plan building under the pointer is cut away 1.2 m over the storey the pointer is on, through the view's section, so its rooms show and a light lands on their floor, walls or ceiling instead of the roof (`viewport/light_place.rs` picks through the cut). A section set by hand is left alone; the view is put back when the tool is put down or the pointer leaves the building. Tests in `app/inside_cutaway.rs`. `docs/rendering/lights.md`.
