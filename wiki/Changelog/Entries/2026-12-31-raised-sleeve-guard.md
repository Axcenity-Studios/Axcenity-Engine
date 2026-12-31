---
date: 2026-12-31
history: Physics: a raised sleeve is kept off the side of the chest under it, so the skin behind the armpit no longer shows through the polo in a hang or a climb
pages: Engine-Systems/Physics
by: Claude
---
- **A raised sleeve stays off the side of the chest** (`anim` `garment_cloth.rs` `Guard`, `SkinFloor::guard`). A sleeve is tied to the arm, and with the arm raised it slid over the side of the chest behind the armpit, which came through the polo's sleeve in specks on every body hanging from a ledge or climbing up. Each sleeve corner now notes the drawn skin on another side of the body near it at rest, and each update it is kept 6 mm off the nearest of it as posed. Over the polo, the tucked T-shirt, the navy shirt and the blue T-shirt on four bodies, hanging, shuffling and climbing, the skin seen through them fell from 1,747 to 877 pixels (the polo hanging 514 to 162, climbing 128 to 43). It costs up to about 0.05 ms an update a shirt. `docs/rendering/animation.md`.
