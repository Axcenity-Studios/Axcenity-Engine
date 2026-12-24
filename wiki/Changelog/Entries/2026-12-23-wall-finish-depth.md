---
date: 2026-12-23
history: Floor plan wall finishes get real depth: Splines-and-Procedural notes
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Floor plans: wall finishes with real depth** (new `procedural` `floor_plan/wall_sides/relief.rs`; Paul 2026-12-23). Lap siding and wood shingles get overlapping courses, board and batten battens over its joints, ribbed metal trapezoid ribs and wainscoting a chair rail, as one mesh per face over the finish's skin. Each mesh is drawn with the skin's material file and texture coordinates, so the shapes line up with the texture, and it is cut round openings. Outside corners of those finishes get corner boards in the plan's trim colour.
