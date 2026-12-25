---
date: 2026-12-24
history: Splines and procedural: painted and buffered bike lanes
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Bike lanes** (procedural `bikeways.rs`, laid by `roads.rs`; from Paul's pedestrian paths sheet): TerrainPath `BikeLanes` (None, Painted, Buffered) lays a 1.5 m lane along each edge behind a solid line, or a hatched 600 mm buffer between two lines; `BikeLaneGreen` paints it green ("BikeLanePaint"); a bicycle symbol and arrow 4 m past each stretch's start and every 50 m. Travel lanes share out the rest, each at least 3 m (`roads::painted_lines`); the Roads panel's Bike lanes and Green lanes rows widen the road to `bikeways::width_for`. `docs/architecture/splines.md`, Bike lanes.
