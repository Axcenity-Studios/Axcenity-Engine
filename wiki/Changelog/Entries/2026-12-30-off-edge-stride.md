---
date: 2026-12-30
---
- **Off an edge, the stride holds before the fall** (`gameplay` `humanoid.rs`, `anim` `animators.rs`, `feet.rs`, `core` `AnimatorState::stride_hold`): a character that walks or runs off an edge (not a jump) keeps its walk or run for 0.45 s in the air, the stride slowed right down with a foot out ahead and the arms lifting a little, then blends into `Fall`. A 1.4 m drop at a run lands in the stride and runs on, where it used to straighten into the upright fall. With `FootPlacement` on, no foot stays held on the edge as the body drops. `docs/scripting/api-character.md`, `docs/rendering/animation.md`.
