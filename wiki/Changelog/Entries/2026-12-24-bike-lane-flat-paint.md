---
date: 2026-12-24
history: Splines and procedural: bike lanes in flat worn paint, through junctions
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Bike lane paint** (procedural `bikeways.rs`, from Paul's review of the bike lane pictures): the lane's lines, hatching and symbols are its own flat paint ("BikeLaneMarks", top faces only, `roads::PAINT_RISE` over the green or the asphalt) in worn road paint (`roads::PAINT_MATERIAL`, `road_paint.py`, written by the editor's `install_used_street_materials`; `roads::worn_paint`, shared with the roads thread for every marking); the bicycle lies along the lane facing the way riders go, 1.2 m before its arrow; buffer hatching at 45 degrees; the bicycle stretched to 2.4 m along the lane; lines dotted and the buffer bare for 15 m before a junction; TerrainPath `BikeLaneJunctions` (on) carries the lane through junctions as dotted lines with dashes of green. `painted_lines` no longer paints the bike lanes' lines. `docs/architecture/splines.md`, Bike lanes.
