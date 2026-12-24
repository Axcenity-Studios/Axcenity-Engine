---
date: 2026-12-24
by: Claude
---
- **Hair locks follow the groom's clumps, with strand lines, frayed tips and loose hairs** (`assets` `model/groom.rs` `clump_locks`, `strays`, `LOOSE_SHARE`; `render` `hair.wgsl` `lock_fibres`, `lock_frayed`): the two farther strand copies draw one lock per clump, along its lead strand and as wide as the clump, instead of a random 6% of the strands widened 25 times. A lock is split into strand lines about 1.5 pixels wide and its tip frays into five strands of their own lengths. The stray hairs are the 1% of strands whose tips stand furthest out of the mesh, with 2% more as loose hairs. `docs/rendering/hair.md` "Strands".
