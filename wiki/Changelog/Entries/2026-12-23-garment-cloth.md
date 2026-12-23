---
date: 2026-12-23
history: Physics: clothing worn on a character simulated as cloth (ClothSimulation)
pages: Engine-Systems/Physics
by: Claude
---
- **Clothing that swings: skirts, coats and baggy trousers move as cloth on a character** (new class ClothSimulation; new `anim` `garment_cloth.rs` (`Garments`, `Sim`: Verlet particles welded from the garment's corners, edge constraints to the lengths the body gives them, a swing radius per corner from how far it hangs off `Animators::body_capsules`, pushed out of the capsules), `Animators::simulate_garments` after posing; `scene` `garment_cloth.rs` draws a simulated garment from `World::soft_shape` in place of the GPU skin). **Decision:** not rapier soft bodies: a garment has thousands of corners skinned every frame, and most of them must stay on the body, so a small solver around the skinned targets is cheaper and can't drift off the character. Harem pants (5,527 corners, 1,359 free) cost 0.56 ms an update on the cloud container. Not replicated. `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
