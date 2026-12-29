---
date: 2026-12-29
history: Roads: curbless surfaces meet the ground with a bank of soil
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Banked path edges** (`roads::banked`, `EDGE_BANK`): a paved TerrainPath with no curbs or sidewalks (Asphalt, Concrete or Cobblestone) lays a soil `Bank` piece each side of its surface (as `VergeSoil` looks), sloping 0.4 units out and 0.24 down from its edge into the ground. Its straight-down side faced away from the sun on one side and, lit by the sky alone, showed as a dark navy band along a concrete path beside a lawn; a 45° bank of concrete was nearly as dark. The banks don't collide, so grass isn't kept off them and grows up through them to the edge (sloping the surface piece itself left a bare strip: grass doesn't grow under a colliding piece's box). Test `a_concrete_paths_edges_slope_into_the_ground_and_a_curbed_streets_dont`.
