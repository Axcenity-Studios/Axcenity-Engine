# Debris stone and moss photographs

The photographed stone and moss the rocks and wood generator bakes each piece's own textures from (`crates/procedural/src/debris/bake.rs`, `MapSet` in `looks.rs`). The editor embeds them (`crates/editor/src/app/debris.rs`); the generator never writes them into a project, only the maps baked from them (`assets/debris/<Name>_color.jpg`, `_normal.jpg`, `_orm.jpg`). The granite is also a causeway's riprap stones' material: the editor copies its three maps into a project as `assets/roads/textures/riprap_granite_*.jpg` once a road lays riprap (`crates/editor/src/app/roads.rs`). Sand and snow come from the terrain's own maps (`assets/terrain/textures`), so a sandy rock matches the sand it lies on, and bark from the trees' (`assets/trees/textures`).

Every set is from Poly Haven, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from Poly Haven's 1K JPEG maps:

```
python3 -I assets/debris/textures/bake.py --fetch <empty download folder>
```

Each set has three 1024 × 1024 JPEG maps, packed like the terrain's:

- `<name>_color.jpg`: the colour (sRGB), with part of its broad light and dark patches taken out (less than the ground's: a rock shows a tile or two).
- `<name>_normal.jpg`: the OpenGL normal map (`nor_gl`).
- `<name>_height_rough_ao.jpg`: height (`disp`) in red, roughness (`rough`) in green, ambient occlusion (`ao`) in blue.

| Files | Poly Haven set | Authors | Real size | Used for |
|---|---|---|---|---|
| `granite_*` | Rock 3 (https://polyhaven.com/a/rock_3) | Rob Tuytel | 1.5 m | Forest and Snow stone |
| `lichen_*` | Mossy Rock (https://polyhaven.com/a/mossy_rock) | Rob Tuytel | 3 m | Mountain stone |
| `sandstone_*` | Sandstone Cracks (https://polyhaven.com/a/sandstone_cracks) | Rob Tuytel | 2 m | Desert stone |
| `basalt_*` | Dark Rock 02 (https://polyhaven.com/a/dark_rock_02) | Amal Kumar | 2 m | Volcanic stone |
| `riverstone_*` | Rock Surface (https://polyhaven.com/a/rock_surface) | Amal Kumar | 2 m | Riverbed stone |
| `moss_*` | Moss Wood (https://polyhaven.com/a/moss_wood) | Rob Tuytel | 1 m | Moss on Forest and Riverbed pieces; the planks' gaps are filled in all three maps |
