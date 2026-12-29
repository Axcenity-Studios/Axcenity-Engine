---
date: 2026-12-25
history: Terrain page notes the Grade tool
pages: Engine-Systems/Terrain
by: Claude
---
- **Terrain Studio Grade tool: ramps and level pads, shown before the click** (`editor` `app/terrain/grading.rs` `grade_pointer`, `GradeTool::grade_to`; `terrain_studio/grade.rs`; `viewport` `TerrainGhost`, `overlays::paint_terrain_ghost`): on the Sculpt tab after Flatten. Ramp is two clicks, Level pad two corners clicked or dragged; Width, Sides (1 in 2 by default) and Earth (cut and fill, only dig, only build up) are its settings. Before the second click the footprint shows in blue with its sides' reach dashed and a label of the size and the earth dug and built up, red with the reason when it can't be made or would pass the terrain's top or bottom. One undo step per grade; the tool stays armed; Esc lets go of the first point first. `docs/terrain.md`.
