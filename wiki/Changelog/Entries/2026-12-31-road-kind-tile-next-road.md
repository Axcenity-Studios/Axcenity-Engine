---
date: 2026-12-31
---
- **A kind picked in the road tool is for the next road, not the one just drawn** (`editor` `app/road_panel.rs`, `EditorApp::drawn_selected`): in the second town block walk, picking Footpath for a side path turned the Road just drawn, which the drawing had selected by itself, into a 4 m path. A road the drawing selected now keeps its kind and a toast says the kind is for the next road and to click that one first to change it; a road selected on purpose (a click in the Scene View or the Explorer) still takes the kind, one undo step. `docs/architecture/splines.md`.
