# Road textures

The photographed asphalt and cobblestones a TerrainPath's road surface is drawn with (`crates/procedural/src/roads.rs`). The editor embeds the maps (`crates/editor/src/app/roads.rs`) and writes them, with a material file `assets/materials/Asphalt.material.json` (or `Cobblestone.material.json`), into a project the first time a road with that surface is drawn or inserted; the road's `SurfaceMaterialVariant` names that file. Curbs and sidewalks use the built-in Concrete, and a boardwalk's boards the built-in Wood.

A bridge's cast concrete (piers, caps, girders, deck edges, parapets, abutments) and a steel girder bridge's weathering steel girders are drawn with `bridge_concrete_*` and `weathering_steel_*` (`crates/procedural/src/structures/bridges.rs`): the editor writes them, with `assets/materials/BridgeConcrete.material.json` and `WeatheringSteel.material.json`, into a project once a road lays such a bridge. The concrete is a photo of plywood form panels with their joints and tie holes, greyed, with rain stains run down it by `bake.py` (thin streaks over a few broad faint ones, wrapping round); it covers 4.9 m a copy, so the panels come out the size of plywood sheets. The steel is a dark brown rust patina, 2.2 m a copy.

The sets are from ambientCG and Poly Haven, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from their 1K JPEG maps:

```
python3 -I assets/roads/textures/bake.py --fetch <empty download folder>
```

- `<surface>_color.jpg`: the colour (sRGB), with its broad light and dark patches taken out (they show as a grid where the map repeats), less of them for the stones. The asphalt's pale stones are toned down a fifth against their surroundings (and their glint in the roughness with them): at full contrast they read as salt-and-pepper speckle up close in a low sun.
- `<surface>_normal.jpg`: the OpenGL normal map (`nor_gl`, `NormalGL`).
- `<surface>_rough_ao.jpg`: roughness in red and ambient occlusion in green: the cobblestones' from Poly Haven's `arm` (its green and red); the asphalt's made from its stones, as its set has no occlusion and a striped roughness scan (the binder matte, the stones' tops a little smoother, darker and rougher in the gaps found from its height map).

The asphalt photograph covers about 1.2 m (3.4 units: its stones are a few millimetres across, a little over a millimetre a pixel, so they catch a low sun close up) and the cobblestones 2.4 m (6.9 units); each material file's `tiling` fits it to the road's texture coordinates, 8 units a copy. The cobblestones' file turns it a quarter turn, so the rows of stones run across the road, as they're laid.

| Files | Set | Authors |
|---|---|---|
| `asphalt_*` | Asphalt 015 (https://ambientcg.com/view?id=Asphalt015), ambientCG | Lennart Demes |
| `cobblestone_*` | Cobblestone Floor 03 (https://polyhaven.com/a/cobblestone_floor_03) | Rob Tuytel |
| `bridge_concrete_*` | Concrete Wall 008 (https://polyhaven.com/a/concrete_wall_008) | Dario Barresi, Charlotte Baglioni |
| `weathering_steel_*` | Rust Coarse 01 (https://polyhaven.com/a/rust_coarse_01) | Dimitrios Savva, Rico Cilliers |
