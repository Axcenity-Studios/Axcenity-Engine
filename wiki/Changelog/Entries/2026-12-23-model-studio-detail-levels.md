---
date: 2026-12-23
---
- **Model Studio detail levels** (new `mesh_edit` `detail_levels.rs` `DetailLevels`; `modifiers::subdivide_values`; `DocObject::detail`; `editor-model-studio` `detail_levels.rs`; Paul 2026-12-23, ZBrush-style sculpting and painting stage 3 of 8; `docs/editor/model-studio.md` Detail levels): Add Level, Lower, Higher and Delete Higher in the Sculpt panel keep an object at up to six subdivision levels. A step carries the change since up (Catmull-Clark is a fixed blend, so the change is subdivided and added, keeping finer levels' detail) and down (shared vertices move alike); Vertex Paint goes with it. Level 0's mesh is in the sidecar, every level's positions in `<index>-detail-levels.bin` in the sidecar folder.
