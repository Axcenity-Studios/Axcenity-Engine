---
date: 2026-12-24
---
- **Model Studio curve brush** (new `mesh_edit` `curve_brush.rs` `PathPoint`, `even_path`, `tube`, `copies`; `editor-model-studio` `curve_brush.rs` `CurveTool`, `CurveShape`, `CopySource`, `StudioDoc::add_object_after_active`; Paul 2026-12-24, tool comparison stage 8; `docs/editor/model-studio.md` Curves): a Curves section in the Sculpt panel. With Draw curves on, a curve dragged over the model lays a Tube along it, or Copies end to end of a built-in shape or another object, bent to follow it, as a new object after the sculpted one and one undo step.
