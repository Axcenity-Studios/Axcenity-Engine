---
date: 2026-12-24
by: Claude
---
- **Hair strands draw at playing distance** (`scene` `draw_list.rs` `STRAND_DETAIL`, `assets` `model/groom.rs` `lifted_out`, `render` `hair.wgsl` `STRAND_LIFT`): a hairstyle with strands counts 7 times its size when its level of detail is picked, so a third person camera (12 units back) draws every strand and the share out to about 40 units; strands laid under the hairstyle's mesh are moved out onto it, and drawn 2 mm toward the camera instead of 7. `player` `character_capture` gains `play` and `play-front` views and `AXCENITY_CAPTURE_TIME`. `docs/rendering/hair.md` "Strands".
