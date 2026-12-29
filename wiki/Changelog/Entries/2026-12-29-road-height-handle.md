---
date: 2026-12-29
history: none
pages: none
by: Claude
---
- **Road heights by dragging** (`app/road_ground.rs` `lift_road_point`, `road_lift_handle`; `viewport/road.rs` `LiftHandle`, `height_on_upright`, `RoadAction::RaiseTo`): a handle on the selected road point lifts it on whole Steps; press and drag while drawing sets the next point's height; a raised point keeps its height over the ground while dragged. `docs/architecture/splines.md`, Heights.
