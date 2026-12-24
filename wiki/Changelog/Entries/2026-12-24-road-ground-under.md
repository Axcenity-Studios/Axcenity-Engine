---
date: 2026-12-24
history: Splines and procedural: ground stays under roads
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Ground no longer stands up through roads** (from Paul's first road): far off, the terrain was drawn with fewer samples that cut across a road's edges (up to a few units over it on hills, in streaks, breaking the edge lines), so the ground under a road is drawn in full detail at any distance (`scene/src/terrain.rs`). Up close, Apply keeps the ground level 3 units past a road (`LEVEL_MARGIN`) and low under its curbs and sidewalks, so no wedges of ground stand in front of the curbs (the sawtooth on a cobbled street). `docs/architecture/splines.md`, Terrain paths.
