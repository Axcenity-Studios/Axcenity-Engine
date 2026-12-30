---
date: 2026-12-30
history: The photographed grass blades' edges take the blade's colour, not the photograph's black ground
pages: Engine-Systems/Terrain
by: Claude
---
- **No black outline round sedge, cattail and dune grass blades** (`assets/plants/bake.py` `blade_maps`, `eroded`, `EDGE_PIXELS`, `EDGE_DARK`). Grass Medium 02's blades are cut from a black ground, so their edge pixels were nearly black. Up close every blade was outlined, and thin far ones showed as dotted black lines. `bleed` now fills the dark pixels within 2 of a blade's edge from inside the blade as well as the see-through ones round it. The four models' colour maps (`SedgeTuft`, `Cattails`, `DuneGrass`, `DuneScrub`) were replaced in place with the new bake's. Their geometry was kept: the bake's Blender run grows a different tuft today. Projects keep their own copies.
