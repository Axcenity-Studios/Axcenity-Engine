---
date: 2026-12-23
---
- **Body capsules fitted to a character's skin** (new `anim` `body_capsules.rs` `BodyCapsules`, `Capsule`, `BodyPart`; `Animators::body_capsules`; character realism plan stage 2, for the cloth thread's character clothing). 16 capsules per humanoid, worked out once per model from its rest-pose skin and placed each frame from bone positions alone. **Decision:** a capsule's ends are fixed mixes of joint positions rather than offsets in a bone's frame, so the posed model's bone positions (`Posed::bones`) are enough and nothing needs bone rotations; the trunk is three capsules across it (hips, waist, chest) because one capsule along the spine is as wide as it is deep. The ragdoll rebuild uses the same capsules.
