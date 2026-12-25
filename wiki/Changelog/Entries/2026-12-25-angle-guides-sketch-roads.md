---
date: 2026-12-25
by: Claude
---
- **Sketch lines and roads share the floor plan's angle and turn guides** (`editor` `viewport/sketch/draw.rs` `infer`, `viewport/road.rs` `paint`, `floor_plan/guides.rs` `follow`): a sketch line runs square to the edge before it, square or parallel to slanted edges and in line with other corners (Square to edge, Parallel to edge, In line), through the same `guides::follow` the plan's walls use; sketch lines and road legs draw their angle as an arc at the corner (`angle_arc.rs`), and the road card keeps the length. Floor plan points are kept to a ten-thousandth so a slanted wall snapped to 6 is 6, not 6.001. `docs/editor/sketches.md`, `docs/architecture/splines.md`.
