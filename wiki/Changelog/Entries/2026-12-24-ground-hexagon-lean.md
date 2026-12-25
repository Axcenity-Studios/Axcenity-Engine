---
date: 2026-12-24
history: Terrain notes why a leaning normal map draws a honeycomb
pages: Engine-Systems/Terrain
by: Claude
---
- **No more honeycomb on Gravel, Snow and Needle Litter** (`assets/terrain/textures/bake.py` `levelled`, `editor` `app/terrain/layers.rs` `OLD_GROUND_MAPS`): Poly Haven's Gravel Ground 01 normal map is stored sRGB-encoded, so read as it was every stone leaned 0.44 toward one corner. The anti-tiling turns each hexagon a quarter turn, so the hexagons were lit light and dark in turn, a honeycomb along Paul's first road and in the gravel patches in grass. The bake now decodes it and takes every map's average lean out (Snow's and Needle Litter's leaned about 0.15 and 0.1), and opening a project replaces its unchanged older copies. `docs/terrain.md`, layer colour variation.
