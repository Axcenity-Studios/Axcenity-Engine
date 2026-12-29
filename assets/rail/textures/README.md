# Railway textures

The photographed ballast a TerrainPath's railway bed is drawn with, when its `Surface` is Track (`crates/procedural/src/rail.rs`). The editor embeds the maps (`crates/editor/src/app/roads.rs`) and writes them, with a material file `assets/materials/TrackBallast.material.json`, into a project the first time a railway is drawn or inserted; the railway's `SurfaceMaterialVariant` names that file. Without it, the bed is the built-in Granite in the ballast's grey. The rails, ties, pads, clips and tie plates use the built-in Metal, Concrete, Wood and Rubber.

The set is from ambientCG, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from its 1K JPEG maps:

```
python3 -I assets/rail/textures/bake.py --fetch <empty download folder>
```

- `ballast_color.jpg`: the colour (sRGB). The photo's brown and tan stones are drawn 70% of the way to grey, as crushed granite ballast is, with a little of each stone's own warmth or coolness kept; its broad light and dark patches are taken out (they show as a grid where the map repeats); it's brought to an average of 0.47 (sRGB), weathered grey granite, lighter than the asphalt beside a level crossing, and warmed a touch (green ×0.985, blue ×0.96) with dust and the brown off the rails.
- `ballast_normal.jpg`: the OpenGL normal map (`NormalGL`).
- `ballast_rough_ao.jpg`: roughness in red and ambient occlusion in green, from the set's own maps.

The photograph covers about 2 m (5.7 units) each way: its stones are about 21 pixels across in the 1K map, and real track ballast is 30 to 60 mm stone.

| Files | Set | Authors |
|---|---|---|
| `ballast_*` | Rocks 006 (https://ambientcg.com/view?id=Rocks006), ambientCG | Lennart Demes |
