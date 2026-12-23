# Road textures

The photographed asphalt a TerrainPath's road surface is drawn with (`crates/procedural/src/roads.rs`). The editor embeds the maps (`crates/editor/src/app/roads.rs`) and writes them, with a material file `assets/materials/Asphalt.material.json`, into a project the first time a road with an asphalt surface is drawn or inserted; the road's `SurfaceMaterialVariant` names that file. Curbs and sidewalks use the built-in Concrete.

The set is from Poly Haven, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from Poly Haven's 1K JPEG maps:

```
python3 -I assets/roads/textures/bake.py --fetch <empty download folder>
```

- `asphalt_color.jpg`: the colour (sRGB), with its broad light and dark patches taken out (they show as a grid where the map repeats).
- `asphalt_normal.jpg`: the OpenGL normal map (`nor_gl`).
- `asphalt_rough_ao.jpg`: roughness in red (`arm`'s green) and ambient occlusion in green (`arm`'s red).

The photograph covers 2.1 m (6 units); the material file's `tiling` fits it to the road's texture coordinates, 8 units a copy.

| Files | Poly Haven set | Authors |
|---|---|---|
| `asphalt_*` | Clean Asphalt (https://polyhaven.com/a/clean_asphalt) | Dimitrios Savva |
