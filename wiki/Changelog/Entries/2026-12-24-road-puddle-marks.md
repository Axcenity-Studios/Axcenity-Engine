---
date: 2026-12-24
history: Splines and procedural: roads mark where rain gathers, for puddles
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Where rain gathers on a road** (procedural `roads.rs` `lowness`; mesh_edit `glb.rs` writes `axcenity_lowness`): a road's Surface and Curbs carry per-corner marks in `COLOR_0` (red how low, green wheel wear) for the puddles renderer: lowest at the curb's foot, a little low in the wheel paths, dry on the crown and curb tops. The surface gets corners every 0.8 units across for them. Also fixes long road pieces' collision cut at several stretch ends. `docs/architecture/splines.md`, Pieces.
