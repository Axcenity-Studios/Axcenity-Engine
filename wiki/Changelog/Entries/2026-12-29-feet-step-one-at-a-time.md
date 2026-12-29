---
date: 2026-12-29
---
- **Feet step one at a time, and a step can be asked for** (`anim` `feet.rs` `plant`, `Run::step_foot`, `SKIM_RISE`, `SKIM_LIFT_SHARE`; `Animators::step_foot`; `ragdoll::Side` is public): with FootPlacement on, a foot let go while both are down now waits while the other foot steps, the one leading the way the body moves going first. `Animators::step_foot(part, side)` starts a held foot's step now, skimming the floor (at most about 2.5 cm up), for hand combat's step-ins, which lifted 9 to 19 cm and slid while the body lunged. `player` `feet_asked_to_step_skim_the_floor_one_at_a_time`. `docs/rendering/animation.md`.
