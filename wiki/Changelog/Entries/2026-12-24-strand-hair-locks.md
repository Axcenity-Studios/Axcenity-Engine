---
date: 2026-12-24
by: Claude
---
- **Hair reads as thin locks at a game camera's distance** (`assets` `model/groom.rs`, `scene` `draw_list.rs` `STRAND_LEVELS`, `render` `hair.wgsl` `STRAND_SHADE_SPREAD`): a hairstyle's farther strand copies are now about 1,400 thin locks (6% of the strands, 25 times as wide) and then 700 wider ones, each with stray hairs, instead of 22,000 strands too thin to see; every strand is drawn only while the head is over about 370 pixels across, locks down to about 60, and strands vary 25% either way in shade. `docs/rendering/hair.md` "Strands".
