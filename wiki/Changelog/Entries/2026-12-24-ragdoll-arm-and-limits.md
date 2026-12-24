---
date: 2026-12-24
history: Ragdoll arms stay out of the chest (ball socket CollideBeyond, narrower shoulder cone) and joint limits push back at 30 radians a second
pages: Engine-Systems/Animation, Engine-Systems/Physics
by: Claude
---
- **Ragdoll arms stay out of the torso, and joints no longer stick past their limits** (BallSocketConstraint `CollideBeyond` in `physics/src/joints.rs` `Apart`; `anim` `ragdoll/humanoid.rs`; vendored rapier `joint_constraint_helper.rs`, `vendor/README.md`; Paul's headset test 2026-12-24). An upper arm and the chest it hangs from are joined, and joined parts didn't collide, so a body lying on its arm pressed it into its chest. They now collide farther from the shoulder than a hanging arm overlaps the chest's capsule, and the shoulder's cone is 110° a little ahead of out (was IK's 130°): over 36 hard falls the deepest resting arm went from 0.22 into the chest's capsule to 0.14 (a hanging arm is 0.12). rapier pushed a joint back past its limit at 3 radians a second (its length-unit cap), slower than a fallen body pushed it on: 15 of those falls ended with a hip, wrist or elbow up to 74° past its limit. It's 30 now, and none does. Tests: `physics` `a_ball_socket_with_collide_beyond_keeps_its_arm_out_of_the_body_it_hangs_from`, `player` `hard_falls_end_with_the_arms_out_of_the_chest_and_every_joint_within_its_limits`.
