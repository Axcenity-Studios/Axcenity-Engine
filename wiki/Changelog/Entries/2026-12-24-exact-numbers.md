---
date: 2026-12-24
---
- **Exact numbers while dragging** (`editor-tools` `gizmo.rs` `Drag::exact`; `editor` `viewport/exact.rs`, `app/exact.rs`, `app/status_bar.rs`, `history.rs` `History::reopen`): stage 3 of the Revit/SketchUp/Fusion/ZBrush plan, like SketchUp's Measurements box. A number typed over a Move, Resize or Rotate handle drag or a body drag sets the distance, the new size, the scale or the angle exactly (no snapping), shown by the cursor; the status bar's Measurements box shows the amount and changes the last drag in its own undo step. Details: `docs/editor/transforms.md` ("Exact numbers").
