---
date: 2026-12-24
by: Claude
---
- **Offset and Sweep Around work on floor plan faces before Bake** (editor `app/face_tools.rs`, `viewport/pull.rs` `plan_host`, `viewport/sketch/surface.rs`; `procedural` `plan_sketches.rs` `carry_paths`): an offset's new flat sketch on a wall or floor goes in that item; Sweep Around round a wall's face moves the swept sketch into the wall with its path Spline inside it, and `Follow` carries the path's points with the sketch when the wall moves. Drawing on a wall's face now centres the sketch on the face. `docs/editor/sketches.md` (On floor plans). A closed Sweep path flat in a standing plane now takes the plane's normal as its up (`sketch::path_up`), so a trim swept round a wall's side stands out of it instead of lying flat.
