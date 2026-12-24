---
date: 2026-12-24
history: A big scene's first frame no longer freezes the editor working out the same mesh footprints over and over
pages: Engine-Systems/Rendering
by: Claude
---
- **First frame of a big scene** (`render` `texture_need.rs`): `TextureNeeds::update` worked out a mesh's `MeshFootprint` (every triangle of it and its levels of detail, then a sort) each time a run of items met the mesh, skipping only a repeat of the run just before, and the threads' parts never merged their misses. A scatter's runs take turns among a few meshes, so the first look, which covers the whole list, walked the same meshes again and again on the main thread (since textures by need, 2026-12-23): Overgrown Street (186,688 items, 232 meshes) worked out 138,473 footprints, 1.06 billion triangles in 43.6 s, and Linux offered to force quit the editor while the loading screen was up or when the Scene View was first shown. Each part now remembers the meshes it looked up and the new ones are worked out once, by key, in parallel: 130 ms on Paul's PC, the longest frame gap 45.5 s to 1.08 s. Test: `a_first_look_works_each_mesh_out_once`.
