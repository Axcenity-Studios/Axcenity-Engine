---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Each road line on its own** (`procedural` `lane_lines.rs`; TerrainPath `LineMarkings`; Paul's 2026-12-25 ask to pick a lane line and make it passing or no passing): every line a road has room for (Center, LaneR1/LaneL1..., EdgeR/EdgeL) is painted stretch by stretch from its kind's look with the road's changes over it: None, Dashed, Solid, DoubleSolid, SolidDashed, DashedSolid, a colour and wear (faded towards the asphalt in its own LinePaint piece, chipped by PaintWear decals from PR 1648's `paint_wear` on that stretch). Stretches are placed by Spline point plus share of the stretch after it, so reshaping keeps them; `point_added`, `point_removed` and `split` keep them through edits. `painted_lines` now comes from the same lines; the paint loop in `roads.rs` lays each stretch, placed by `placed_strokes` so a line that carries on keeps its place, with whole dashes only. `lane_lines::shapes` gives each line's points for picking. Editor: `viewport/lane_lines.rs` (`LaneState` hover, click, Shift/Ctrl, drag dots; the bar with four plain choices first and More options, after Paul's RoadRunner note that full control can lose people) and `app/lane_lines.rs` (`LanePicker`, picks kept as Spline places, one Change Lane Line undo step, Delete/Backspace and Esc). A LineMarkings stretch may end at `end`.
