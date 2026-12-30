---
date: 2026-12-30
---
- **Hands come down after climbing over a wall** (`anim` `hands.rs`): with `HandPlacement` on, a character that pulled up onto a wall, walked across its top and dropped off the far side kept both hands up over its head for good, still held "out of" the edge it had climbed. A hand is now only kept out of a wall or ledge while it is within the arm's reach of where it held. `docs/rendering/animation.md`.
