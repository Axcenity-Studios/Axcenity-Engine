---
date: 2026-12-24
history: Splines and procedural: sidewalk slabs, planting strips, tree grates and curb ramps
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Sidewalks, planting strips and curb ramps** (procedural `streetscape.rs`, laid by `roads.rs`; from Paul's pedestrian paths sheet): sidewalks are poured slabs scored every 1.5 m with rounded tooled edges, shared among three different shades (pieces Sidewalks, SidewalksPale, SidewalksDeep), drawn in the engine's own broom-finished concrete (`assets/roads/textures/sidewalk.py`, written into a project as `SidewalkConcrete.material.json` by the editor's `install_used_sidewalk_concrete`); TerrainPath `Verge`, `VergeSurface` (Grass with wandering soil edges, Mulch, Pavers), `TreeGrateSpacing` and `TreeGrateShape` (Square, Round) lay a planting strip between curb and sidewalk with cast iron tree grates in a steel angle frame in a paver strip, their ribs under their rings; `CurbRamps` (on) drops each curbed corner's curb flush at the arc's middle with a 1:12 ramp, flat flared sides creased where they meet it, and a yellow truncated dome pad; Apply keeps the ground under a mulch strip. Crosswalks are continental bars 600 mm wide and stop lines stand 1.4 m behind them. Roads panel: Planting strip, Strip, Tree grates and Curb ramps rows. `docs/architecture/splines.md`, Sidewalks.
