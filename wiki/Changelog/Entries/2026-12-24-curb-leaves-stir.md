---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Some curb leaves stir in the wind** (`procedural` `wear_decals/leaf_cards.rs`, `wear_decals/bank.rs`; Paul 2026-12-24 05:45Z: "some leaves still need to be moving"): about one curled leaf in four on a curb's bank of silt is loose (more out in the road than against the curb). Its tip and sides shiver in the wind while its stalk stays put; the rest lie still. The leaves' material flutters 0.12 units and carries each corner's share in its plant data (`axcenity_foliage`), evergreen and with no translucency, so it's lit as before. No cost on the CPU: the vertex shader bends them as it does a tree's leaves. `docs/rendering/decals.md`, `docs/rendering/wind.md`.
