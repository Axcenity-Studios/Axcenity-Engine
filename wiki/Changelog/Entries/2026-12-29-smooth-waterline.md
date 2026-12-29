---
date: 2026-12-29
history: Water: a smooth waterline and no white rim on flat shores
pages: Engine-Systems/Terrain
by: Claude
---
- **Smooth waterline** (`water.wgsl`, `water_ground_smooth`, `SHORE_MARGIN`, `SURF_ACROSS`): the shore's feather reads the water's ground map through a Catmull-Rom curve, so a lake's or river's edge follows a smooth line instead of the terrain's straight triangle edges, with no finer terrain. The same read gives the ground's slope, which caps the surf's reach on gentle ground: a nearly flat shore gets a thin line of surf, not a wide white rim over a film of water. Checked with the 21 GPU water tests and engine pictures of a lake and a river mouth.
