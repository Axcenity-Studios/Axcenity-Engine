---
date: 2026-12-25
---
- **Leaf cut-outs keep their coverage at every mip level** (`render` `renderer/cut_out_levels.rs`, shader.wgsl `leaf_cutoff`; `TextureSource::bc7_level_rgba`, `assets::decode_bc7_level`): each leaf alpha texture's levels are read once on a thread of their own, and each level gets the opacity scale that keeps the share its largest level covers (Castaño 2010, from the level's histogram; `MapsUniform::coverage`, 12 levels). A pine's needles no longer turn into sprays at 10 m. Fixed thresholds, so crowns stay still; textures unchanged, so fences' hashed cutoff is as before. Tests: `cut_out_levels::tests`, `renderer/tests/cut_out_coverage.rs` needle tests. `docs/rendering/textures.md`.
