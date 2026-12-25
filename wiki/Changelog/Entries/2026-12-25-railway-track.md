---
date: 2026-12-25
---
- **Railway track on terrain paths** (`procedural` `rail.rs`, `paths.rs`, `roads.rs`; `editor` `road_panel.rs`, `roads.rs`, `road_pictures.rs`): a new TerrainPath surface, Track, lays a crushed stone ballast bed with standard gauge rails (1.435 m) on concrete or wooden ties, one to four tracks 4.1 m apart, from four new kinds (Railway, Branch Line, Siding, Double Track). The ballast is ambientCG Rocks 006 (CC0), baked by `assets/rail/textures/bake.py`. First stage (R1) of Paul's 2026-12-25 ask to expand trains and subways and add ferries and planes. **Decision:** railways stay one TerrainPath like roads, so Apply, bridges, tunnels and embankments keep working for them; they are not paved (no lanes, paint, junctions or wear). `docs/architecture/splines.md`.
