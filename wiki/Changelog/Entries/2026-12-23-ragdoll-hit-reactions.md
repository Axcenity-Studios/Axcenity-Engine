---
date: 2026-12-23
history: Hit reactions and face-down get-up on ragdolls; ragdoll limitation narrowed
pages: Engine-Systems/Animation
by: Claude
---
- **Hit reactions and a face-down get-up** (new `anim` `hit_reaction.rs` `Flinch`, `HitBody`; `core` `RagdollState`, `RagdollHit`, `World::ragdoll_mut`; Ragdoll `Hit`, `HitReaction`, `GetUpFaceDownState`; character realism plan stage 3a, Paul 2026-12-23). `ragdoll:Hit(bone, impulse, point)` on a standing character turns each joint from the hit body up to the waist by the angular impulse about it over the inertia beyond it (weighed from the ragdoll's bodies), then springs it back over about half a second; on a ragdolling one it's a push. **Decision:** the flinch is procedural, over the animation, not a powered ragdoll: it's cheap, can't knock a character over by accident, and runs where physics doesn't (the player's own device); a powered ragdoll is the next stage. `docs/rendering/animation.md`, `docs/scripting/api-animation.md`.
