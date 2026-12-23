---
date: 2026-12-23
---
- **A new sketch faces the camera, on a visible grid** (editor `viewport/sketch/facing.rs` (`facing`, `reach_of`, `paint_grid`), `Viewport::swing_to` / `fly_camera` (a swing started on the next frame, as the view cube's), `SketchInput::camera_before`, `SketchAction::Place` carries the face's reach, `EditorApp::finish_sketch`; `FlyCamera` is now `PartialEq`). Second step of making sketch modeling learnable (Paul 2026-12-23: Fusion turns the camera to face the surface you sketch on): placing a sketch swings the camera to look straight at it and Finish swings back; the face is outlined while choosing; a grid lies on the sketch's plane while editing. `docs/editor/sketches.md`.
