---
date: 2026-12-23
---
- **Model Studio Projector** (new `mesh_edit` `sculpt/projector.rs` `SculptProjector`, `ToView`, `Sculpt::set_projector`; `BrushImage::turn`, `stencil_uv`, `stencil_corners`, `stencil_rgba`; `editor-model-studio` `projector.rs` `ProjectorState`, `StudioAction::ProjectorImage`; Paul 2026-12-23, ZBrush-style sculpting and painting stage 6 of 8; `docs/editor/model-studio.md` Projector): a project image over the Sculpt view, Alt-dragged into place and sized, turned and faded in the panel. Its grey shapes the stamp-taking brushes and Mask where each vertex shows on the view (black holds them back), and Vertex Paint paints its colors; Use in Paint gives it to texture paint as its stencil, which can now be turned too.
