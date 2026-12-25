---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Deleting roads with Backspace or Delete** (`editor` `app/chrome/windows.rs`, `app/splines.rs`, `app/tree_ops.rs`): Backspace deletes the selection on every OS (it did only on macOS) unless a tool takes it back first: a typed number, a road still being drawn, the Measure tool or a floor plan run. Deleting a road (its TerrainPath, or one of its last two points) takes its Spline and points with it, so no orange line is left. A road point that was dragged hands the selection back to the road (`SplineAction::Moved`): Paul's "Delete moves it back" was Delete removing the point he had just dragged, so the road went back to its old shape. Clicking a road shows its points.
