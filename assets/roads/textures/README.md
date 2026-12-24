# Road textures

The photographed asphalt and cobblestones a TerrainPath's road surface is drawn with (`crates/procedural/src/roads.rs`). The editor embeds the maps (`crates/editor/src/app/roads.rs`) and writes them, with a material file `assets/materials/Asphalt.material.json` (or `Cobblestone.material.json`), into a project the first time a road with that surface is drawn or inserted; the road's `SurfaceMaterialVariant` names that file. Curbs and sidewalks use the built-in Concrete, and a boardwalk's boards the built-in Wood.

The sets are from Poly Haven, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from Poly Haven's 1K JPEG maps:

```
python3 -I assets/roads/textures/bake.py --fetch <empty download folder>
```

- `<surface>_color.jpg`: the colour (sRGB), with its broad light and dark patches taken out (they show as a grid where the map repeats), less of them for the stones.
- `<surface>_normal.jpg`: the OpenGL normal map (`nor_gl`).
- `<surface>_rough_ao.jpg`: roughness in red (`arm`'s green) and ambient occlusion in green (`arm`'s red).

The asphalt photograph covers 2.1 m (6 units) and the cobblestones 2.4 m (6.9 units); each material file's `tiling` fits it to the road's texture coordinates, 8 units a copy. The cobblestones' file turns it a quarter turn, so the rows of stones run across the road, as they're laid.

| Files | Poly Haven set | Authors |
|---|---|---|
| `asphalt_*` | Clean Asphalt (https://polyhaven.com/a/clean_asphalt) | Dimitrios Savva |
| `cobblestone_*` | Cobblestone Floor 03 (https://polyhaven.com/a/cobblestone_floor_03) | Rob Tuytel |
