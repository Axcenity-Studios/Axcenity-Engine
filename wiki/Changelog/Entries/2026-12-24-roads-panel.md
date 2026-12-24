---
date: 2026-12-24
history: Splines and procedural: the Roads panel, unpaved roads
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **The Roads panel and unpaved roads** (`editor` `app/road_panel.rs`, `viewport/road.rs`; `procedural` `paths.rs` `PathPreset`): the Draw Road tool opens a Roads tab beside Properties with a picture tile for each kind of road and the next road's options (width, lanes, curbs, sidewalks, zebra crossings, following the ground). The card at the mouse shows each leg's length, turn and slope, and a leg too steep for its kind or turning more than 90° is drawn red with the reason. Two new kinds, Gravel Road and Dirt Road, are car-wide and unmarked, painted into the ground, for alleys, drives and farm tracks. `docs/architecture/splines.md`, Drawing roads.
