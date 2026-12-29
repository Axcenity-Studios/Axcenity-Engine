---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Road segments: Curve, Straight, Break segment** (`core` `SplinePoint.Straight`, `spline::handle`; `editor` `splines::hit_stretch`, `viewport/segment_bar.rs`, `app/road_segments.rs`): Paul asked to adjust segments without breaking them, with Break segment as a separate option, and Shift or Ctrl to select several. Clicking the edited Spline's curve selects a stretch, and a bar makes the selected stretches straight or curved (refused with a toast when the road couldn't be built) or breaks them out, splitting the road into two copies with their own points.
