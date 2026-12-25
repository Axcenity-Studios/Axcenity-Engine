---
date: 2026-12-24
history: Splines and procedural: separators in buffered bike lanes
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Bike lane separators** (Paul's sheet, separated cycle track): TerrainPath `BikeLaneSeparator` (`Enum.TerrainPathBikeSeparator` None, FlexPosts, Armadillos, CurbBlocks; `bikeways::Separator`). `bikeways/separators.rs` `separators` stands them down the middle of a Buffered lane's buffer, laid by `roads.rs` with the lane's marks: flexible posts (the roadside kit's post, now shared as `road_props::flexible_post`, every 6 m, not colliding), rubber armadillos with reflective ends (2.4 m, colliding) or concrete curb blocks (1.8 m with 0.9 m gaps, colliding), clear of the 15 m before a junction and 3 m after one. Roads panel Separators row. `docs/architecture/splines.md`, Bike lanes.
