---
date: 2026-12-30
---
- **Feet stay on a slope** (`anim` `feet.rs` `plant` and `goals`): with FootPlacement on, a held foot looks for the ground where it's held, not where the animation has it, and from as high as it is, and its ground is eased only for what's new about it, not for the box going on down the slope. Walking down a 15° slope, a held foot sank up to 9 cm into it (12 cm walking back down) and slid 42 cm; now at most 3 to 4 cm and 9 cm. Up the slope and back down, sliding fell from 80 to 50 cm, about half of it in the turn at the top. Starts, stops, turns, stairs and the ladder are unchanged. `docs/rendering/animation.md`.
