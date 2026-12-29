---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Roads have a crown** (`procedural` `roads.rs` `Crown`, `surface_breaks`; TerrainPath `Camber`; Paul's 2026-12-24 road brief, configurable camber): a road's surface now rises `Camber` percent (2 by default, 0 to 8) from each edge to its crown on the line, or to a flat top each side of a median, so rain runs off. The edges stay where they were, so curbs, gutters, sidewalks and the ground Apply lays beside the road don't move. Paint is cut where the surface bends and rises with it, as do manhole covers and a median barrier; up-facing normals lean with the slope and the collision follows. A side road flattens over its last 10 units to the bigger road's surface edge, so they still meet flush. A boardwalk has none. Notes in the `roads.rs` module docs.
