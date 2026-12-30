# Terrain ground textures

The maps the Terrain Studio's built-in layers are drawn with (Grass, Dirt, Rock, Sand, Snow, Mud, Gravel, the footpath grounds Path Gravel, Packed Earth and Bark Mulch, the Deciduous Forest biome's Leaf Litter, and the biome and world preset layers made from them: `crates/editor/src/terrain_studio/presets.rs`). The editor embeds them and writes a set into a project's `assets/terrain/textures/` when a layer that uses it is added (`crates/editor/src/app/terrain/built_in.rs`). A project's own copy is never overwritten, so a project can repaint one; the one exception is a copy still byte for byte as an older engine wrote it, which opening the project in the editor brings up to date (`refresh_old_ground_textures` in `crates/editor/src/app/terrain/layers.rs`).

Every set is from Poly Haven, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from Poly Haven's 1K JPEG maps:

```
python3 assets/terrain/textures/bake.py --fetch <empty download folder> [name ...]
```

Each set has three 1024 × 1024 JPEG maps:

- `<name>_color.jpg`: the colour (sRGB), Poly Haven's `diff` map with its broad light and dark patches (wider than about a sixteenth of the map) mostly taken out, since they show as stripes or a grid where the ground repeats. Dune Sand's light and dark broader than its grain are toned down (`EVEN`), so a dune's repeats don't line up; its wind ripples are drawn by the engine (a layer's `RippleStrength`), not baked in, and its relief is made from its colour's grain (`GRAIN_ONLY`).
- `<name>_normal.jpg`: the OpenGL normal map (`nor_gl`), so a layer's `NormalMapDirectX` is off, with its average lean taken out: the anti-tiling turns each hexagon a quarter turn, so a map that leans as a whole is lit light and dark hexagon by hexagon. Gravel Ground 01's map is stored sRGB-encoded, and is decoded first (`SRGB_NORMALS`).
- Rock, Dirt, Mud, Swamp Mud, Gravel, Sand and Snow have their striking features evened out across the map, in all three maps alike, so a tiled field doesn't show one once a copy (`BREAK_UP`, all but Snow: broad light and dark and the detail's contrast evened round 32 texels; `MARKS`: Snow's tracks filled from elsewhere in the map, then its grain and soft swells drawn back out, `GRAIN_UP`, so it isn't a plain sheet; `PATCHES`: Dirt's clay lump, a blurred seam streak across Rock's photo, Sand's pale scuff and dark hollow and Gravel's ring and arc of stones painted over).
- `<name>_height_rough_ao.jpg`: one packed map, height (`disp`) in red, roughness (`rough`) in green, ambient occlusion (`ao`) in blue. A layer reads it as its `HeightMap` (red), `RoughnessMap` (`RoughnessChannel` Green) and `AmbientOcclusionMap` (`AmbientOcclusionChannel` Blue).

| Files | Poly Haven set | Authors |
|---|---|---|
| `grass_*` | Leafy Grass (https://polyhaven.com/a/leafy_grass) | Charlotte Baglioni |
| `dirt_*` | Forest Ground 04 (https://polyhaven.com/a/forest_ground_04) | Rob Tuytel, Rico Cilliers |
| `rock_*` | Rock Boulder Dry (https://polyhaven.com/a/rock_boulder_dry) | Dimitrios Savva, Rico Cilliers |
| `sand_*` | Coast Sand 01 (https://polyhaven.com/a/coast_sand_01) | Rob Tuytel |
| `snow_*` | Snow 02 (https://polyhaven.com/a/snow_02) | Rob Tuytel |
| `mud_*` | Brown Mud 02 (https://polyhaven.com/a/brown_mud_02) | Rob Tuytel |
| `gravel_*` | Gravel Ground 01 (https://polyhaven.com/a/gravel_ground_01) | Rob Tuytel |
| `leaf_litter_*` | Dry Decay Leaves (https://polyhaven.com/a/dry_decay_leaves) | Amal Kumar |
| `needle_litter_*` | Forest Ground 03 (https://polyhaven.com/a/forrest_ground_03): pine needles over soil | Rob Tuytel |
| `swamp_mud_*` | Mud Forest (https://polyhaven.com/a/mud_forest): dark wet mud with sprouts | eye-candy.xyz |
| `dune_sand_*` | Sand 02 (https://polyhaven.com/a/sand_02): plain sand, its colour graded to a desert tan and its relief made from the colour's grain (its own relief maps are pressed with footprints); the Desert Dunes biome draws its wind ripples over it | Charlotte Baglioni |
| `beach_sand_*` | Sand 02 (https://polyhaven.com/a/sand_02), made as `dune_sand_*` but graded to a sea beach's pale quartz sand, for the Coast tool's Beach Sand layer | Charlotte Baglioni |
| `forest_moss_*` | Forest Ground 01 (https://polyhaven.com/a/forrest_ground_01): grass and needles, graded to a muted moss olive for the moss patches through the Taiga Forest's ground | Rob Tuytel |
| `path_gravel_*` | Gravel Floor 02 (https://polyhaven.com/a/gravel_floor_02): grey-buff angular gravel, its stones 5 to 20 mm, graded a little darker (as photographed it reads near white in the sun), for a footpath's Path Gravel layer | Jenelle van Heerden, Dimitrios Savva |
| `packed_earth_*` | Dirt Floor (https://polyhaven.com/a/dirt_floor): trodden earth, its orange graded to a mid brown, for a footpath's Packed Earth layer | eye-candy.xyz |
| `bark_mulch_*` | Wood Chip Path (https://polyhaven.com/a/wood_chip_path): wood chips, graded to a mulch's dark brown, for a footpath's Bark Mulch layer | Dimitrios Savva |
