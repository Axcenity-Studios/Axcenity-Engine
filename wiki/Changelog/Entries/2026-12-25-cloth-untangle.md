---
date: 2026-12-25
history: Physics: cloth the body's skinning turns inside out is smoothed flat, so no jagged flap under the arm or at the crotch in a landing
pages: Engine-Systems/Physics
by: Claude
---
- **Cloth turned inside out is smoothed flat** (`anim` `garment_cloth.rs`, `Sim::untangle`). Where the body squeezes cloth, under a lowered arm or between the legs, the garment's skinning and its folds crossed triangles over each other. In the landing the default shirt's side stood off under the right arm in a jagged flap, and the jeans' fly stood off in a flap at the crotch (Paul, 2026-12-25). After the ties and folds, each corner of a triangle that faces against its corners' skinned normals is moved halfway to the average of its neighbours, four times over. Triangles that face that way at rest by design, such as a folded-back hem, are left alone. Sides folded over 15 hundredths of a second into the landing: shirt 86 to 25, jeans 118 to 30 (`cloth_turned_inside_out_is_smoothed_flat`). The cost is too small to measure. `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
