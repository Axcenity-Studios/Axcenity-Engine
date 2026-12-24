---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Road repairs stand proud of the road** (`procedural` `wear_decals/bank.rs`, `wear_decals/repairs.rs`, `wear_decals/cracks.rs`; `editor` `app/wear_decals.rs`; Paul 2026-12-24 06:09Z road list, section 3, and his dislike of flat-looking decals): Insert's sealed, cold and trench patches and tar-sealed cracks come with a `RaisedPatch`, a real height-field mesh textured with the decal's own maps. A sealed patch stands 3 to 6 mm proud, a trench patch 3 to 8 mm with a sharp sawn edge, a cold patch's lumps up to about 2 cm, and crack sealer 1 to 3 mm, its tar smeared over each step. The bank's mesh builder now takes a `Field` (reach, box, sink, peak, steps), so the curb bank and the repairs share it; a repair's mesh keeps only the corners its triangles use. A trench patch is now filled with darker hot mix three times in four (always tar-sealed; the rest concrete, as before), and the road cracks out from its corners, as on Paul's sheet. Roads' own wear decals stay flat for now. `docs/rendering/decals.md`.
