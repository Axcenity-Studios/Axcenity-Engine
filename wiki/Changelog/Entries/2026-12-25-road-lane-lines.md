---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Each road line on its own** (`procedural` `lane_lines.rs`; TerrainPath `LineMarkings`; Paul's 2026-12-25 ask to pick a lane line and make it passing or no passing): every line a road has room for (Center, LaneR1/LaneL1..., EdgeR/EdgeL) is painted stretch by stretch from its kind's look with the road's changes over it: None, Dashed, Solid, DoubleSolid, SolidDashed, DashedSolid, a colour and wear (faded towards the asphalt, scuffs out of it, own LinePaint pieces). Stretches are placed by Spline point plus share of the stretch after it, so reshaping keeps them; `point_added`, `point_removed` and `split` keep them through edits. `painted_lines` now comes from the same lines; the paint loop in `roads.rs` lays each stretch. `lane_lines::shapes` gives each line's points for picking. Editor picking comes next.
