---
date: 2026-12-25
by: Claude
---
- **No tile grid on the afro** (`assets/characters/human/hair_tiles.py`): MakeHuman's afro is a cap with 338 flat curl tiles standing steeply off it (a median 65° off the head's normal), each lit by its own normal. In the face view that drew a grid of dark seams a tile apart over the forehead (rows 46 to 50 px apart, columns 57 px, 3 to 5 levels deep). The tiles' corners now take the cap's smooth normal under them: the forehead's bands are gone and the vertical seams went from 3 to 2 (PC, 2026-12-25). `docs/rendering/hair.md` "What a card should look like".
