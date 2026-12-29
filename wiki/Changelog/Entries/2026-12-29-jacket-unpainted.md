---
date: 2026-12-29
history: Characters: the jacket over the striped shirt no longer shows black patches like holes down its lapels
pages: Engine-Systems/Characters
by: Claude
---
- **The jacket over the striped shirt no longer shows black patches like holes** (`assets/characters/human/unpainted.py`). Paul, 2026-12-29: some clothing looked wrong; on `male-casualsuit05-jacket` the lapels' edges showed black, like holes in the cloth, and the back of the neck and under the arms too. The jacket's colour map was painted with a soft edge that stops short of its UVs there, so the map's black background was drawn on the cloth. `unpainted.py` (plain Python) fills the black texels the UVs use, and the soft dark edge round them, with the cloth beside them reflected across the painting's edge, kept within 12 % of the cloth's local colour so its seams and stitches aren't copied: 31,696 texels of 2048 × 2048. `unpainted.py --check` reports every garment: the jacket was the one with unpainted black (2 % of its used texels); the suit trousers' dark waistband and the black shoes are painted that way. [Characters](../../Engine-Systems/Characters.md)
