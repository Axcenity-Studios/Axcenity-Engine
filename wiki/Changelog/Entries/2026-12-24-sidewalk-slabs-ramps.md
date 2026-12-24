---
date: 2026-12-24
history: Splines and procedural: sidewalk slabs, planting strips, tree grates and curb ramps
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Sidewalks, planting strips and curb ramps** (procedural `streetscape.rs`, laid by `roads.rs`; from Paul's pedestrian paths sheet): sidewalks are poured slabs scored every 1.5 m; TerrainPath `Verge`, `VergeSurface` (Grass, Mulch, Pavers) and `TreeGrateSpacing` lay a planting strip between curb and sidewalk with cast iron tree grates in a paver strip; `CurbRamps` (on) drops each curbed corner's curb flush at the arc's middle with a 1:12 ramp, flared sides and a yellow truncated dome pad. Crosswalks are continental bars 600 mm wide and stop lines stand 1.4 m behind them. Roads panel: Planting strip, Strip, Tree grates and Curb ramps rows. `docs/architecture/splines.md`, Sidewalks.
