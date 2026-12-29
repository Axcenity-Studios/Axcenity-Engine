---
date: 2026-12-29
history: Characters: the wool trousers ease off the skin, so heavy builds no longer show skin through them
pages: Engine-Systems/Characters
by: Claude
---
- **The wool trousers no longer let the skin through on heavy builds** (`assets/characters/human/garment_room.py`). Paul, 2026-12-29: the black trousers showed holes with skin through them. Besides the short legs (fixed in the cloth), the wool trousers did that on the heavy builds, at the front of the thighs and the seat, standing and most in a stride, with the cloth off as well: the trousers lay on the skin, and the thigh swung forward swells into them. `garment_room.py` now takes each garment with the frames it is worn on and the builds to keep room in, and eases the trousers out until the skin lies 8 mm under them on every build of both frames and the thigh and calf sliders (at most 12 mm a corner; 1,066 corners move, at most 9 mm). Drawn as the game draws them from 16 views round the body on the 14 benchmark builds of each frame, the skin seen through fell from 1,014 to 497 pixels standing and from 4,952 to 276 walking. [Characters](../../Engine-Systems/Characters.md)
