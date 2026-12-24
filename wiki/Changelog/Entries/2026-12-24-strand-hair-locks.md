---
date: 2026-12-24
by: Claude
---
- **Hair reads as thin locks at a game camera's distance** (`assets` `model/groom.rs`, `scene` `draw_list.rs` `STRAND_LEVELS`, `render` `hair.wgsl` `STRAND_SHADE_SPREAD`): a hairstyle's farther strand copies are now thin locks (by default 6% of the strands, 25 times as wide, narrowing to a point, lighter in the middle and darker at the edges, over the hairstyle's mesh drawn 12% darker) and then half as many wider ones, each with stray hairs, instead of 22,000 strands too thin to see; long hair picks them by distance as short hair does; every strand is drawn only while the head is over about 370 pixels across, locks down to about 60, and strands vary 25% either way in shade. `docs/rendering/hair.md` "Strands".
