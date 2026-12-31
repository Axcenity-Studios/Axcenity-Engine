---
date: 2026-12-30
history: Rivers are 8 units wide by default, leave a lake through a short mouth, run out narrower on dry land, and always dig a bed; one that would change nothing says why
pages: Engine-Systems/Terrain
by: Claude
---
- **Rivers out of lakes and on flat ground** (`terrain/src/river.rs`, `editor/src/app/terrain/rivers.rs`). In a beginner's walk a river drawn out of a small lake read as the lake growing an arm, ended in a round pool as wide as the river, and a short one (12 units) dug nothing but still added a "Dig River" step. Now the default width is 8 units (was 14); out of a lake a river starts only 1.25 times as wide at the shore and narrows to its own width over one width (it spread 1.8 times over three, as at its lower end); ending on dry land it narrows to 0.4 and shallows to 0.3 over its last 1.5 widths; on a short river the spring's fade and dry groove take at most 0.3 and 0.1 of its length, so it has a bed and water; and one that would dig nothing and add no water shows red with why (all in water already, or too short) and adds no undo step. Existing terrains are unchanged. Tests in `river_tests.rs` and `app/terrain/rivers_tests.rs`. `docs/terrain.md`.
