---
date: 2026-12-25
history: Terrain page notes rivers and the River tool
pages: Engine-Systems/Terrain
by: Claude
---
- **Rivers: a channel dug along a line, with water that runs downhill** (`terrain` `river.rs` `River`, `plan`, `apply`, `write`; `editor` `app/terrain/rivers.rs`, `terrain_studio/river.rs`): the water's surface follows the ground a little below its banks but never rises downstream, eased so it slopes instead of stepping; the bed is a smooth hollow and the banks slope back at 1 in 3, cut into high ground and built up where the land beside is lower than the water. The Terrain Studio's River tool (Sculpt tab) takes clicks along the river, shows its banks, reach, length, fall and earth in blue before it's dug, and digs it on a double-click or Enter as one undo step. **Decision:** painted water keeps one level a cell; the mesh's corner averaging already draws a small fall from cell to cell as one sloping surface, so no per-corner water levels are needed. `docs/terrain.md`.
