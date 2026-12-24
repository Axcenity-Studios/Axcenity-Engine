---
date: 2026-12-23
history: Known limitations notes wear decals' parallax depth
pages: Roadmap/Known-Limitations
by: Claude
---
- **Projected decals get surface maps, and ten wear decals ship with the editor** (`render` `decal.wgsl` `renderer/decals.rs` `DecalSurface`; `procedural` `wear_decals.rs`; `editor` `app/wear_decals.rs`): a ProjectedDecal's `NormalMap`, `RoughnessMap`, `HeightMap`, `Roughness`, `NormalStrength` and `Depth` light it as a surface of its own (the normal map laid on the surface's normal, hollows shaded and used as cavity for rain and grime, parallax occlusion within 40 units). The built-in wear decals (cracks, a pothole patch, worn lane paint, tyre marks, an oil stain, curb gravel and leaves, a dirt trail) are baked by `assets/decals/bake.py` from CC0 Poly Haven scans masked by seeded shapes, embedded in the editor and written into a project when used; Effects ▸ Decals inserts them and makes a Road Wear scatter palette. `procedural::wear_decals` is plain data so the road tool places them the same way. **Decision:** maps are per decal (no atlas), and decals sharing all four textures are one instanced draw. `docs/rendering/decals.md`.
