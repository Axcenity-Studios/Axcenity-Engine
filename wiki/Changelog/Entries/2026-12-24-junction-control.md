---
date: 2026-12-24
history: Junction signs and signals: a road puts up YIELD or STOP signs, all-way stops or working traffic signals where it meets a bigger road
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **TerrainPath** gains `JunctionControl` (`Enum.TerrainPathJunctionControl`: None, Yield, Stop, AllWayStop, Signals), and the Roads panel an "At junctions" row. `procedural/src/junction_control.rs` (called from `roads.rs` `make_road`) puts a RoadSign at the near right corner of each way in where the road gives way, matched to `junctions::stop_lines`, or with AllWayStop on every way in with an ALL WAY plaque, or with Signals a mast arm TrafficSignal at every way in's far right corner, the two roads' signals taking turns on a 60 s cycle. A junction gets the more of its two roads' settings. Details: `docs/editor/traffic-control.md`. Signal poles stand at the back of each corner behind the sidewalk (clear of the crosswalks and the curb ramp); TrafficSignal gains `StreetName`, a D3-1 sign hung under the mast arm by the pole with the heads moved past it, and TerrainPath `StreetName` names the street on the signals that cross it.
