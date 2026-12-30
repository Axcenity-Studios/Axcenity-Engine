---
date: 2026-12-29
history: Terrain page notes that a coast leaves an earlier cliff's land
pages: Engine-Systems/Terrain
by: Claude
---
- **A coast shaped beside an earlier cliff leaves the land its blocks stand on** (`terrain` `coast.rs` `keep`, `Kept`, `KEPT_EASE`, `distance_beside`; `editor` `app/terrain/coast_rocks.rs` `kept_cliffs`, `coasts.rs`): a `Cliff Rocks` model keeps its cliff's line and reach (`CliffLine`, `CliffReach` attributes), and a coast shaped beside it, but not along it, leaves the samples within that reach as they are, easing into them over 6 units. It dug the land from under the earlier cliff's end blocks, which stood over it like a wall. `docs/terrain.md`.
