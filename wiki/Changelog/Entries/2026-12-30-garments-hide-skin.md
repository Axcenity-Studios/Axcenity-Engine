---
date: 2026-12-30
history: Characters: the fisherman sweater, the polo, the tucked T-shirt and the wool trousers hide the skin well inside them, so it no longer shows through
pages: Architecture/Architecture-Decisions/ADR-0045-What-Is-Worn-Over-Skin-Or-Cloth-Hides-It-By-A-Cover-Map, Engine-Systems/Characters
by: Claude
---
- **The skin under four garments is hidden** (`assets/characters/human/skin_cover.py`, ADR-0045). Their MakeHuman files delete no body corners, so their cover maps hid no skin and it showed through wherever the cloth came near it. Each now hides the skin under it at least 5 cm in from the edge of its cloth along the skin, keeping small spots drawn where the fit gate's poses, or the cloth running, take the skin out from under the cloth. With the arms up, running and bent forward on four bodies, the skin seen through them fell from 2,555 pixels to 1,619, and to 650 with PR 2085's cloth change; no case shows more than before. A top or a bottom whose cover map hides no skin now fails `avatar`'s shipped library test. Fit gate records lowered: the sweater's stride corner 23.87 to 6.67 mm, the tucked T-shirt's skin seen through it in the T-pose 24.66 to 11.31 mm and at rest gone.
