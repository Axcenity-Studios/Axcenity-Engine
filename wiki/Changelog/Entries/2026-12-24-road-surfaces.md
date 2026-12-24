---
date: 2026-12-24
history: Splines and procedural: highway, cobblestone street, alley and boardwalk roads
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Road surfaces** (`procedural` `roads.rs`, `paths.rs`; editor `app/roads.rs`, Roads panel; stage 7 of the road tool plan): four new kinds of road. Highway is a divided road, two lanes each way either side of a concrete median barrier, with the centre line painted each side of it. Cobblestone Street lays stone setts from a Poly Haven CC0 photograph (Cobblestone Floor 03), turned so the rows run across the road, with curbs and sidewalks. Alley is a one-car concrete lane with no markings. Boardwalk lays separate boards across a deck that's walked on, their ends and grain not lined up. `Enum.TerrainPathSurface` gains Cobblestone and Planks. `docs/architecture/splines.md`, The road it lays.
