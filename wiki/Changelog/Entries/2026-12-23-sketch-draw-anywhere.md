---
date: 2026-12-23
---
- **Sketch drawing: on any surface, with snapping hints, typed sizes and Arc** (editor `viewport/sketch/draw.rs` (inference: endpoint, midpoint, on edge, along X/Z; typed lengths; arc as Free Bezier stretches), `viewport/sketch/surface.rs` (the plane under the mouse, through the Pull tool's `face_under`), `SketchAction::DrawOn`, `EditorApp::draw_on_surface` (one `record_world` step), `Command::Draw(tool)`, `SketchTool::Arc`; stage 2 of the SketchUp tools plan). The Sketch group's Line, Rectangle, Circle and Arc draw flat sketches straight onto the face under the mouse; Pull then makes them solids or holes. Flat sketches are drawn in the Scene view while editing.
