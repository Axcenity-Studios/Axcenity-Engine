---
date: 2026-12-31
history: On a new grassy terrain, rock needs a really steep slope, so a small hill raised with the brush stays green
pages: Engine-Systems/Terrain
by: Claude
---
- **Rock only on the really steep** (`editor/src/terrain_studio/presets.rs` `GRASSY_EARTH_SLOPE`, `GRASSY_ROCK_SLOPE`). On the beginner's walk, a 10-unit (3.5 m) hill raised with the brush on a new terrain had grey rock sides. It was 41.5 degrees at its steepest, and the grassy landscapes' (Rolling Hills, Flatlands, Custom) Rock started at 34 degrees and their bare earth at 24. Rock now starts at 48. Earth starts at 43 (grass holds to about 45 degrees) and mixes with the grass over 8 degrees in noise patches about 1.4 m across (`Rule::WornSlope`, `WORN_FADE`, `WORN_PATCH`), so it breaks through in tufts and scraped spots instead of along an even line. A small hill is green with a few scraped spots at its steepest, and a tall or cut slope still goes to stone. Only new terrains change: a terrain keeps the `MinSlope` its layers were saved with, and the mountain landscapes' Rock stays at 34. Test `a_new_terrains_rock_needs_a_really_steep_slope`. `docs/terrain.md`.
