---
date: 2026-12-29
history: Physics: folds and the cloth's swing never take a garment into the skin, so a sleeve no longer shows the arm through it in specks
pages: Engine-Systems/Physics
by: Claude
---
- **Cloth kept off the skin** (`anim` `garment_cloth.rs`, `SkinFloor`). A fold pushes a garment's cloth out along the garment's own normals. Where the body squeezes the cloth, as a swung arm presses a sleeve in a stride, those normals point along the skin or into it, and with the smoothing after them the tucked T-shirt's sleeve went up to 8 mm into the upper arm, so the arm showed through it in specks. Now no corner tied to the skin may come nearer its place on the skin than 4 mm (on a body 1.75 tall), or than it lay before it folded if that was nearer, before the cloth's step and after it. Drawn as the game draws it, skin through the tucked T-shirt walking fell from 59 to 144 pixels to 5 to 12 on the slim, average and heavy men, and running from 268 to 326 to 67 to 73; the blue T-shirt walking from 12 to 2. What is left in the run is behind the armpit. No measurable cost. `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
