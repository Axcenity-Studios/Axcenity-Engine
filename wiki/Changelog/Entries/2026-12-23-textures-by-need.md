---
date: 2026-12-23
history: Textures by need: a row in Memory Architecture, texture_need.rs in Rendering's module table
pages: Architecture/Memory-Architecture, Engine-Systems/Rendering
by: Claude
---
- **Textures keep only the levels a view reads** (new `render` `renderer/texture_need.rs`, `MapsUniform::levels`, `RenderStats::textures_at_need`/`texture_bytes_unneeded`; `testing` `textured` stress scene, `rock::texture`; cinematic assets CA1, Paul 2026-12-23, from the video memory pass's 2026-11-29 branch; `docs/rendering/textures.md`): whatever the budget, each surface texture on an imported mesh leaves out the largest mip levels no pixel can sample, bounded by its items' nearest distance, the pixel's width there and the mesh's texture density (the finest ten-thousandth of the surface left out, for slivers in simplified copies), with one level to spare; cut-outs' alpha is sized for the shadow maps too. The picture is the same pixel for pixel. In the 8K rock stress scene (maps cut to 2K, lavapipe, 320×180 Ultra) textures on the GPU went from 257 MB to 14 MB. Textures in RAM are still whole (next part of CA1).
