---
date: 2026-12-30
history: Physics: the cloth's smoothing no longer takes a sleeve into the forearm, so the fisherman sweater no longer shows the arm inside a bent elbow in a run
pages: Engine-Systems/Physics
by: Claude
---
- **Sleeves stay off the forearm inside a bent elbow** (`anim` `garment_cloth.rs`, `Tied::place`). Where a garment's own skinning squeezes its cloth, the cloth is smoothed toward its neighbours so it doesn't fold over itself. Inside a sleeve bent at the elbow that smoothing also cut in toward the skin: the fisherman sweater's sleeve went from 7 mm off the forearm to 1, and in a run the forearm showed through it in specks. Now, where the skin under it is drawn, a corner ends the smoothing no nearer its place on the skin than it lay before, or than 4 mm. Where the clothes hide the skin (under a shirt) it is smoothed as before, so the shirt's flaps behind the armpit stay flat. Drawn as the game draws it, the skin seen through the sweater running on the slim, average and heavy man and woman fell from 554 to 225 pixels over 7 frames each (the average man 219 to 41); the slim man's rose from 44 to 73, in specks behind the elbow. Walking, and the navy shirt, the polo and the sports top, are unchanged. `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
