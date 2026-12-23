---
date: 2026-12-23
history: Powered ragdolls; the ragdoll limitation narrowed to balance and partial ragdolls
pages: Engine-Systems/Animation
by: Claude
---
- **Powered ragdolls** (`anim` `ragdoll::drive`, `Undriven`, `STRENGTH_RATE`; Ragdoll `Strength`; BallSocketConstraint `TargetOrientation`, `physics` `joints.rs` `targets_of`; vendored rapier `motor_angular` reads its angle as the limits do; character realism plan stage 3b, Paul 2026-12-23). While a ragdoll is on with `Strength` above 0, each joint springs toward the turn the animation under it has between its two bodies, as stiff as `(30 √Strength)²` times the heavier side's inertia about the joint, so a knocked character's knees stay within 11° of the idle's where limp they fold 85°. The sample's knock test no longer checks which way the Dummy falls: a limp body's fold is chaotic, and the motor change alone turned a fall back into a slump forward. `docs/rendering/animation.md`, `docs/architecture/physics.md`.
