# Railway textures

The photographed ballast a TerrainPath's railway bed is drawn with, when its `Surface` is Track (`crates/procedural/src/rail.rs`). The editor embeds the maps (`crates/editor/src/app/roads.rs`) and writes them, with a material file `assets/materials/TrackBallast.material.json`, into a project the first time a railway is drawn or inserted; the railway's `SurfaceMaterialVariant` names that file. Without it, the bed is the built-in Granite in the ballast's grey. The rails, ties, pads, clips and tie plates use the built-in Metal, Concrete, Wood and Rubber.

The set is from ambientCG, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from its 1K JPEG maps:

```
python3 -I assets/rail/textures/bake.py --fetch <empty download folder>
```

- `ballast_color.jpg`: the colour (sRGB). The photo's brown and tan stones are drawn 55% of the way to grey, with some of each stone's own warmth or coolness kept, so the bed reads the grey-brown of weathered granite ballast; its broad light and dark patches are taken out (they show as a grid where the map repeats); it's brought to an average of 0.47 (sRGB), lighter than the asphalt beside a level crossing, and warmed (green ×0.955, blue ×0.89) with the soil dust and the brown off the wheels and brakes a line's stones wear after their first years. The editor replaces an unchanged copy of the older, greyer map in a project when it opens.

The rust stain along each rail is drawn in the engine (`crates/procedural/src/rail/rust_stain.rs`), not from a photograph.
- `ballast_normal.jpg`: the OpenGL normal map (`NormalGL`).
- `ballast_rough_ao.jpg`: roughness in red and ambient occlusion in green, from the set's own maps.

The photograph covers 4 m (11.4 units) each way: its stones are about 10 to 12 pixels across in the 1K map (measured by how far its colour stays alike), so at 4 m a copy they are 40 to 50 mm, as real track ballast is 30 to 60 mm stone. Before 2026-12-30 it covered 2 m, and its stones read as 2 cm pea gravel.

| Files | Set | Authors |
|---|---|---|
| `ballast_*` | Rocks 006 (https://ambientcg.com/view?id=Rocks006), ambientCG | Lennart Demes |
