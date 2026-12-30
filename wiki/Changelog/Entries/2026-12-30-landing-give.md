---
date: 2026-12-30
---
- **Knees give on landing** (`anim` `landing_give.rs`, `feet.rs`): with `FootPlacement` on, a character coming down from a fall or a jump now bends its knees after its feet touch and comes back up, more the faster it came down. A 1.4 m drop gives about 10 cm (before, the body stopped dead), a hop barely shows it, and a running landing gives less while the feet step on. A hard landing no longer stalls for two frames as its clip blends in. Control and speed are unchanged. `docs/rendering/animation.md`.
