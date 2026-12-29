---
date: 2026-12-29
history: Physics: a garment's cloth is kept outside the garments worn under it
pages: Engine-Systems/Physics
by: Claude
---
- **A garment's cloth is kept outside the garments worn under it** (`anim` `garment_layers.rs`). Paul, 2026-12-29: the grey T-shirt showed the jeans through its back hem. Each garment's cloth moved on its own and nothing kept one out of another, so as a character walked the jeans came through the back hem of about a dozen of the 20 tops in the human wardrobe, and the suit trousers through the suit jacket. The applier now writes each item's wearing order (its layer, then its slot) on the garment as `WearingOrder`; a body's garments are stepped from the innermost out, and each corner of a garment near the cloth of one under it is bound to it and kept 2 mm outside it as both move. Drawn as the game draws them (16 tops over jeans and 7 outfits, both bodies), a garment under another seen through it fell from 17,804 to 2,497 pixels standing and 30,123 to 3,318 walking. It costs about 0.05 ms a character (1.88 to 1.94 ms a step for a T-shirt over jeans). `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
