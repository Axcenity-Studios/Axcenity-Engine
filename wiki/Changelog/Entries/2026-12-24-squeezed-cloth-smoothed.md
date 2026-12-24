---
date: 2026-12-24
history: Physics: clothing squeezed by its own skinning is smoothed so it doesn't fold over on itself
pages: Engine-Systems/Physics
by: Claude
---
- **Clothing squeezed by its own skinning is smoothed so it doesn't fold over on itself** (`anim` `garment_cloth.rs` `Tied::unsqueeze`, `SQUEEZE`). Paul, 2026-12-24, reviewing the run posture's close-ups: "the left rear shoulder seam still pinches slightly when the arm swings back". The body under it is smooth there: the default shirt's own skinning squeezes the cloth behind the armpit and it folds over into sharp flaps, and the ties to the skin (#1439) made it worse (142 sides of the shirt folded over in the jog at 1/6 s, 107 skinned alone). Now, after the ties, each corner whose sides are shorter than when tied is moved toward its neighbours by 4 × the squeeze, four times over: 60 sides folded over, and the crease in front of the armpit is softer. A small flap is left at the jog's furthest back swing, from the shirt's own skin weights there (a garment re-weighting is a separate change). It reuses the stretch the ties measure and costs at most about 0.1 ms an update for each garment near the viewer (within the noise of the cloud container). `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
