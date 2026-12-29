---
date: 2026-12-29
history: Characters: the fit gate counts skin and underwear seen through a garment from outside
pages: Engine-Systems/Characters
by: Claude
---
- **The fit gate looks at each garment from outside** (`crates/player/src/see_through.rs`). Paul, 2026-12-29, after pictures of clothes showing the skin through them: the gate measured corners only, so skin between corners, or a corner no check followed, could show without failing it. Now every pose of the human gates also draws the body and its garments with a depth buffer from 12 sides, only the triangles the game draws, and counts the pixels where the skin or the underwear is in front of a garment's outside with the cloth all round it (6 pixels of 4 mm or more fail). Drawn, its first readings are specks of skin in the cloth: the fisherman sweater's sides and sleeves, the tucked T-shirt's shoulders, the harem trousers' waistband, the sports set's lower band, the women's casual jeans by the waistband. They are its records (67 in the wardrobe, 5 in the cast; the wool trousers, eased off the skin the same day, show none), so a garment fails when it shows more. The human gates take about 105 seconds instead of 71. [Characters](../../Engine-Systems/Characters.md)
