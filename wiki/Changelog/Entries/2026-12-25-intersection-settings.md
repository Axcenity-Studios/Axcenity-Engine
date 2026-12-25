---
date: 2026-12-25
history: Splines and procedural: intersection settings
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Intersection settings** (`procedural` `intersections.rs`, `crossings.rs`, `junctions.rs`, `junction_control.rs`; editor `app/intersections.rs`; from Paul's ask to choose stop lines and change a junction after it's made): a new `Intersection` class, kept under one of the junction's roads, holds Crosswalks, StopLines, Control, CornerRadius and MainRoad, each Automatic by default. It's matched to the nearest crossing of its road, so it follows the junction when the roads move. Clicking a junction with the Select tool outlines it and shows a short card (Crosswalks, Stop lines, Signs or signals, then More options, Reset, Copy, Paste) in Properties and the Roads panel; the first change makes the Intersection in one undo step. Handles on its corners size them by dragging. TerrainPath gains `StopLines`. Where Yield controls a junction, its ways in paint a dashed yield line where the stop line stood, not a solid one. `docs/architecture/splines.md`, Where roads meet and Drawing roads.
