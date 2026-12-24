---
date: 2026-12-24
history: Strand hair: ADR-0037 amended (ribbons through the item pipelines, anchors), strand lines in Characters, Rendering and Known limitations
pages: Architecture/Architecture-Decisions/ADR-0037-One-Groom-Asset-With-Card-Strand-And-Mesh-Tiers, Engine-Systems/Characters, Engine-Systems/Rendering, Roadmap/Known-Limitations
by: Claude
---
- **Hairstyles draw real strands up close** (`assets` `model/groom.rs`, `render` `hair.wgsl` `strand_spread`, `posing.wgsl`, `scene` `draw_list.rs` `ModelMesh`, `assets/characters/human/hair_strands.py`): each of the ten hairstyles has a `.groom` file of 22,000 to 26,000 strands grown over its shell. Strands are ribbons spread to at least a pixel with their real width as coverage (hashed under TAA), follow face and body sliders by borrowing the shell's blend shapes on the GPU, and draw in levels (all strands, 30% drawn wider, then the hairstyle's mesh). Picking and Character Studio's CPU work read only the mesh. **Decision:** [ADR-0037](../../Architecture/Architecture-Decisions/ADR-0037-One-Groom-Asset-With-Card-Strand-And-Mesh-Tiers.md) amended; `docs/rendering/hair.md`.
