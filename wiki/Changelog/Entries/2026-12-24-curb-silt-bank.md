---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Leaves against a curb heap a real bank of silt** (`procedural` `wear_decals/bank.rs`, `wear_decals/litter.rs` `silt_bank`; `editor` `app/wear_decals.rs`; Paul 2026-12-24: the grime still looked flat): each look of the decal now writes its own mesh, `assets/decals/<Name>-<seed>_bank.glb`, placed as a `DirtBank` MeshPart in the Model under the 3D leaves. About 3 cm high against the curb, lumpy, with clods on top, thinning out over about 20 cm into the road; its edges go on under the ground, and it's textured with the decal's own pictures so it meets the painted dirt round it without a seam. Its box is the same for every look, so New Look swaps the bank in place. A road's `PlacedWear::prop_parts` brings it too. **Decision:** the bank is a height field textured with the decal, not a model of its own look, so the two never disagree. `docs/rendering/decals.md`.
