---
date: 2026-12-30
history: Roads: a painted path can be edged with a steel strip, a timber board or concrete edgings
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Path edging** (`procedural/src/path_edging.rs`, `TerrainPath.PathEdging`). A painted path (gravel or earth, no curbs) can lay edging along both edges: a 5 mm weathering steel strip, a 25 by 150 mm treated board on edge, or 50 by 150 mm bullnosed precast concrete edgings in 915 mm lengths, each a little proud of the ground and reaching into it. It's left out where the path meets another and up a flight of hill steps. With edging the path's paint isn't ragged and stops just past the edging instead of fading over the falloff, so the grass comes up to it. Off on the class, so saved paths keep their soft edge; new footpaths start with timber. `docs/architecture/splines.md`, Path edging. [Splines and procedural](../../Engine-Systems/Splines-and-Procedural.md)
