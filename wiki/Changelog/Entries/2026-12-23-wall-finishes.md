---
date: 2026-12-23
history: Floor plan wall finishes, inside and outside: Splines-and-Procedural notes
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Floor plans: a finish on each side of a wall** (new `procedural` `floor_plan/wall_sides.rs`, editor `app/wall_finishes.rs` and `app/built_in_materials.rs`, maps `assets/finishes/`; Paul 2026-12-23). `PlanWallFinish` on FloorPlan `OutsideFinish`/`InsideFinish`, PlanRoom `WallFinish` and PlanWall `OutsideFinish`/`InsideFinish`, each with a tint; the nearest wins (wall, room, plan). Sixteen finishes from Paul's reference sheets, laid as skins into the wall's faces with their textures lined up across pieces. **Decision:** built-in finishes are written into the project (maps and a material file) when used, as the prototype textures are, so projects stay self-contained and the player needs nothing new; a part keeps a built-in `Material` for sound, weathering and breaking. The plan's own Cladding draws as before, so saved projects look the same.
