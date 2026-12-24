---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Leaves against a curb stand up off the road** (`procedural` `wear_decals.rs` `WearDecal::props`; `editor` `app/wear_decals.rs`; Paul 2026-12-24: the leaves and grime looked flat): Insert ▸ Decals ▸ Leaves against a curb makes a Model with the decal and real 3D fallen leaves over it, drifts of the ground plants' leaf litter (`assets/plants/LeafLitter.glb`, at their own size) overlapping along the curb and a twig or two. The decal's box is moved down to reach only 2 cm above the ground, so it paints the dirt and the leaves' feet, not the leaves. The decal's dirt is lumpier, with darker wet silt at the curb. **Decision:** height from models, not the decal: a projected decal can only sink (parallax), never stand up. `docs/rendering/decals.md`.
