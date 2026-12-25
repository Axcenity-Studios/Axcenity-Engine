---
date: 2026-12-25
history: Terrain page notes rivers and the River tool
pages: Engine-Systems/Terrain
by: Claude
---
- **Rivers: a channel dug along a smooth curve, with water that runs downhill** (`terrain` `river.rs` `River`, `curve`, `plan`, `apply`, `write`, `grade::plan_with`; `editor` `app/terrain/rivers.rs`, `terrain_studio/river.rs`): it runs along a curve through the clicked points, its width wandering a little; the water's surface follows the ground a little below its banks but never rises downstream, eased so it slopes instead of stepping; the bed is deep and steep on the outside of a bend and shelves gently on the inside, the banks slope back at about 1 in 3 and are rounded so they blend in; it fades in narrow and shallow at its source and spreads into a lake or the sea (painted water or the terrain's flood) at its mouth; a sand, gravel or mud layer is painted along its waterline. The Terrain Studio's River tool (Sculpt tab) takes clicks along the river, shows its banks, where they meet the land, its length, width and fall in blue before it's dug (the earth in the panel), and digs it on a double-click or Enter as one undo step. **Decision:** painted water keeps one level a cell; the mesh's corner averaging already draws a small fall from cell to cell as one sloping surface, so no per-corner water levels are needed. `docs/terrain.md`.
