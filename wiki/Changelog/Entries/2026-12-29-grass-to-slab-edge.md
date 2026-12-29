---
date: 2026-12-29
---
- **Grass up to a part's very edge** (`scene` `grass.rs` `without_parts`, render `grass_field.wgsl` `grass_edge_in`, `grass.wgsl` `by_a_part`): spots about half a unit apart near an anchored, colliding part hold how far each is from its edge (`GrassGround::edge`, an `R32Float` texture of its own), read between spots and checked at corners, so the grass stops where the part does rather than up to a sample and a half short of it, where a lawn drew a strip of bare soil beside a path's slab. What's painted is left as painted, so the terrain's lawn runs on up to the part; no blade's foot is under it, and a lawn's blades reach at most 3.5 cm out over it. `docs/rendering/grass.md`.
