---
date: 2026-12-30
history: Characters: the sweater's and the polo's unjoined slits are closed, and the fit gate counts skin seen through a hole in a garment
pages: Engine-Systems/Characters
by: Claude
---
- **Two garments' slits closed** (`assets/characters/human/garment_holes.py`). The fisherman sweater's left and right halves were never joined over 34 mm down the breastbone, and the polo's placket over 13 mm under the collar, so on every body a pale diamond of skin showed on the sweater's chest (the polo's lay nearly shut). The sliver of skin between the polo's buttons is its placket's open edge, part of the neck opening, and stays. Triangles now span them, and three holes in the overalls (on the bib, where the skin showed standing, and at each hip); no corner moves, so shapes, weights and texture stay as they were.
- **The fit gate counts skin through a hole** (`player` `see_through.rs`). Its drawn check only counted skin in front of a garment's outside, so skin seen through a hole, with no cloth in front of it, scored nothing. It now also counts skin inside a small hole of a garment's mesh (a closed loop of at most 8 open edges, at least 12 mm across: a button's or a buckle's hole is the garment's own) that lies deeper than the cloth round it. Openings (necks, cuffs, the keyhole neckline) are longer loops and don't count. The two slits lay shut in the gate's poses and opened only as the chest bent, so a new test, `no_garment_of_the_human_wardrobe_has_a_slit`, fails on any garment whose mesh has a hole 12 mm across or more.
