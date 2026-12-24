---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Prefabs that fit the face they're dropped on** (`editor` `app/fit_to_face.rs`; tool comparison stage 7b, Paul's 2026-12-24 "match Revit, SketchUp, Fusion and ZBrush"): a prefab tile's **Fits the face it's dropped on** tick writes `FitToFace` onto the prefab. Dropped on a part's face, it turns flat against it and takes the face's size, through its `Width`, `Height` and `Depth` parameters when it has them (a sketch-made prefab is made again at that size) or by stretching its parts, then sits centred on the face, in the drop's one undo step. `docs/editor/assets.md`.
