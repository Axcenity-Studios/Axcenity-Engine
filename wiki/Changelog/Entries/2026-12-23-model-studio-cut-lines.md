---
date: 2026-12-23
---
- **Model Studio cut lines** (new `mesh_edit` `cut_lines.rs` `trim`, `split`, `plane_through`, `CutError`; `Mesh::cut_open`; `editor-model-studio` `cut_lines.rs` `CutLineTool`, `CutAction`, `StudioDoc::put_mesh`; Paul 2026-12-23, ZBrush-style sculpting and painting stage 8 of 8; `docs/editor/model-studio.md` Cut lines): a Cut Lines section in the Sculpt panel. With Draw cut lines on, a line dragged across the view cuts the object straight through away from the eye, its shaded side (Ctrl swaps): Trim cuts it away and closes the cut, Split makes two closed parts with the shaded one a new region, Hide Side hides it. Only the faces along the cut are cut; the rest keep their quads. A 750k-face trim takes about 1 s.
