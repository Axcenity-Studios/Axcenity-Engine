---
date: 2026-12-30
history: The photographed grass blades' edges take the blade's colour, not the photograph's black ground
pages: Engine-Systems/Terrain
by: Claude
---
- **No black outline round sedge, cattail and dune grass blades** (`assets/plants/bake.py` `blade_maps`, `eroded`, `EDGE_PIXELS`, `EDGE_DARK`, `pointed`). Grass Medium 02's blades are cut from a black ground, so their edge pixels were nearly black. Up close every blade was outlined, and thin far ones showed as dotted black lines. An edge pixel within 3 of the blade's edge that is darker than the blade a little further in now takes that colour (the first pass, which kept the half-black ones, left a row of dark ticks along the wider blades), and `bleed` fills the see-through ones round it from there, so the smaller mips stay clean too. The two blades photographed with their tips cut off square (`BLUNT_BLADES`) narrow to a point over their top quarter (`pointed`). The four models' colour maps (`SedgeTuft`, `Cattails`, `DuneGrass`, `DuneScrub`) were replaced in place with the new bake's. Their geometry was kept: the bake's Blender run grows a different tuft today. Projects keep their own copies.
