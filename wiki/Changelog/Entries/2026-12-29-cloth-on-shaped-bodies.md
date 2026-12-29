---
date: 2026-12-29
history: Physics: clothing as cloth is measured on the body as its sliders shape it, so short legs no longer open holes in trousers
pages: Engine-Systems/Physics
by: Claude
---
- **Clothing as cloth is measured on the body as its sliders shape it** (`anim` `garment_cloth.rs` `shaped_rest`). Paul, 2026-12-29: black trousers showed large holes at the hip and thigh with skin through them. The wool trousers did that on the shortest body (`BodyHeight` 0.82, `LegLength` 0.85, so the thighs and shins are 0.7 as long), standing and walking, and not with the cloth turned off. The ties to the skin and the folds measured the cloth at the garment file's own rest, which the sliders don't shape, so each leg of the trousers read as squeezed by a third; the ties' smoothing of squeezed cloth then pulled the whole leg into the hips and thighs. Now both measure it at rest on the body as its sliders shape it, and a slider moved (in Character Studio) starts the garment's cloth again. On the shortest body the trousers' corners more than a millimetre inside the skin went from 69 to 2 (as drawn, from 16 views round the hips and legs); 99 % of the corners standing at rest now stay within a micrometre of their skinning, against 2.1 cm before (`trousers_on_short_legs_stay_off_the_skin`). `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
