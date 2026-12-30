---
date: 2026-12-30
---
- **A walk stops cleanly at any point in its stride** (`anim` `feet.rs` `plant`, `STEP_WAIT_SPEED`, `STEP_MOST_WAIT`, `STEP_WAIT_SLOWING`, `STEP_WAIT_STILL`): with FootPlacement on, a foot's step at a stop is lifted for as far as it really goes, and past half way it waits in the air while the walk blending into standing still glides the animation's foot along the ground (at most 0.3 s, and only while the body is slowing or still). It used to land on the gliding foot and slide with it. Stopping at nine points in the stride, the worst slide fell from 50 to 11 cm, and from 55 to 21 cm after a walk back; turning back at a jog fell from 43 to 27 cm, the jog stop from 9 to 5 and the slope from 86 to 80 (the ladder 14 to 16). `docs/rendering/animation.md`.
