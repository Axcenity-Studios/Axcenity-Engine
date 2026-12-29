---
date: 2026-12-29
---
- **Planted feet roll onto their toes and never jump** (`anim` `feet.rs` `plant`, `Hold::on_ball`, `Hold::stepped`, `ROLL_SHARE`, `DRIFT_SHARE` 0.3 to 0.5): measured over starts, stops, 90° and 180° turns, stairs, slopes and the ladder, a foot on the ground jumped 22 to 33 cm in one frame in every move, because a hold let go by drift was taken again at once where the animation had gone on to. A foot let go while down now waits until the animation lifts it, and is put down where it is drawn; a held foot turns on its ball once the animation has the heel up. Largest one-frame move of a planted foot now 3 to 11 cm; total sliding about 40% less away from slopes (walking downhill is the worst left: the back foot drags on its toes). `docs/rendering/animation.md`.
