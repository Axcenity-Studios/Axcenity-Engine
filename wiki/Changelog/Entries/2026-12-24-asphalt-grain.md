---
date: 2026-12-24
history: Splines and procedural: grittier road asphalt with fine stones
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Grittier asphalt** (`assets/roads/textures/`, `bake.py`; editor `app/roads.rs`; from Paul's curb review): the road's asphalt photo is now ambientCG's CC0 Asphalt 015, even stones a few millimetres across with no cracks baked in (the wear decals lay those), 1.2 m a copy, so it catches a low sun close up. Its roughness is made from the stones (binder matte, stones' tops a little smoother, gaps rougher) and its occlusion from its height map. A project opened with the old smoother asphalt, unchanged, gets the new one (`refresh_old_asphalt`). `docs/architecture/splines.md`, The road it lays.
