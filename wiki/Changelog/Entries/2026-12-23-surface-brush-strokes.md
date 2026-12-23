---
date: 2026-12-23
---
- **Paint Surfaces shares Model Studio's strokes** (`editor` `surface_brush.rs` `stroke_dabs`, `spot_at`, `STROKE_KINDS`; `editor-tools` `brush_stroke.rs`; scene paint stage 4's last part). The scene brush's own world-space spacing (`stroke_points`) is gone: its dabs come from the shared `BrushStroke` on the view, each found on the selected parts under it, so it gains Freehand, Spray, Line and Steady with the same words as Model Studio. **Decision:** keep the hold-still repeat (every 0.08 s for Freehand and Spray) on the scene brush's side, since `BrushStroke` has none, and leave Drag a stamp out (the brush is round). `docs/editor/building.md`.
