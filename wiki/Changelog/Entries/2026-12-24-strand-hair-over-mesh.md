---
date: 2026-12-24
by: Claude
---
- **Strands drawn over the hairstyle's mesh** (`render` `hair.wgsl` `strand_lifted`, `assets` `model/groom.rs`): the mesh under the strands stays where it is (sinking it below them opened the scalp where they're sparse) and strands are drawn 7 mm nearer the camera along the line of sight in every pass that writes depth, so they show over it on the same pixels. `docs/rendering/hair.md` "Strands".
